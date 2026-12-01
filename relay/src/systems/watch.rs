//! view watch: the live board, as a terminal UI (ratatui). It reads what
//! `view status` reads, for this project or every project on the machine, and
//! draws its panes to fit the window: the jobs, any decisions waiting, the
//! selected job, and the accounts. Each pane scrolls on its own; `?` lists the
//! keys. `u` swaps the board for the quota chart of `view usage`. It reads again every `--every`
//! seconds, not on each event: with many jobs running an event is always pending, and a read folds
//! every project. Under the accounts, the API-equivalent cost of today and this week (`view cost`), from a thread of its own
//! that refreshes the cost index at most once a minute. It writes no state but that index. A reinstalled relay takes over the window on its
//! own, so nothing needs to restart the board after an upgrade.

mod board;
mod chart;
mod draw;
mod pane;
mod ui;

use std::io::{Write as _, stdout};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result};
use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, DisableMouseCapture, EnableMouseCapture, Event};
use ratatui::crossterm::terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode};
use ratatui::crossterm::{cursor, execute};

use crate::bus::now_micros;
use crate::systems::view::machine::Scope;
use board::Board;
use chart::Chart;
pub use chart::Spec as ChartSpec;
use ui::{Action, Ui, View};

/// How often the board reads when nobody says: an idle look at it, not a hot loop.
pub const EVERY: Duration = Duration::from_secs(10);

/// How often the selected job's own files are read between two reads of the board.
const FOLLOW: Duration = Duration::from_secs(2);

/// Why the board closed.
enum Close {
    Quit,
    /// The binary was replaced: the new one should take over.
    Upgraded,
}

/// Mouse reporting for as long as it lives; a panic or an early return still gives it back.
struct Mouse;

impl Mouse {
    fn capture() -> std::io::Result<Self> {
        execute!(stdout(), EnableMouseCapture)?;
        Ok(Self)
    }
}

impl Drop for Mouse {
    fn drop(&mut self) {
        let _ = execute!(stdout(), DisableMouseCapture);
    }
}

/// Runs the board until a quit key, or SIGTERM, SIGHUP or SIGINT, each of which gives the terminal
/// back as `q` does (and exits with 128 plus its number). Reads every project (the accounts are shared) once per `every`,
/// and redraws on any key, click or resize, and each second for the clock. With `chart`, it opens on the quota chart of those readings.
pub fn run(scope: Scope<'_>, all: bool, everywhere: bool, every: Duration, chart: Option<ChartSpec>) -> Result<()> {
    let handoff = restore_on_signals()?;
    let cost = cost_feed();
    let close = ratatui::run(|terminal| {
        let _mouse = Mouse::capture()?;
        let mut ui = Ui::new(all, everywhere, scope.home.is_some());
        // Opened on the chart, the board is not read until `u` asks for it: only it starts readings.
        if let Some(spec) = chart {
            (ui.usage, ui.view) = (spec, View::Usage);
        }
        board_loop(terminal, scope, &mut ui, every, &cost, &handoff)
    })?;
    match close {
        Close::Quit => Ok(()),
        // The terminal is restored by now; the new binary takes it over with the same arguments.
        Close::Upgraded => {
            use std::os::unix::process::CommandExt;
            Err(Command::new(crate::os::own_binary()?).args(std::env::args_os().skip(1)).exec().into())
        }
    }
}

/// SIGTERM, SIGHUP and SIGINT end the board as `q` does, from a thread of their own: the main
/// thread may be inside crossterm's read of a terminal that has hung up, which never returns.
/// While the pager has the terminal, SIGINT is the pager's: Ctrl-C there reaches it too.
fn restore_on_signals() -> Result<Handoff> {
    use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM, SIGUSR1};
    let mut signals =
        signal_hook::iterator::Signals::new([SIGTERM, SIGHUP, SIGINT, SIGUSR1]).context("handling signals")?;
    let paging = Arc::new(AtomicBool::new(false));
    let (settled, heard) = mpsc::channel();
    let flag = Arc::clone(&paging);
    std::thread::spawn(move || {
        loop {
            // Every signal taken in at once is judged by who had the terminal then.
            let batch: Vec<i32> = signals.wait().collect();
            if let Some(signal) = ending(&batch, flag.load(Ordering::SeqCst)) {
                // A terminal that has gone away takes none of this; the exit is what matters then.
                let _ = execute!(stdout(), DisableMouseCapture, LeaveAlternateScreen, cursor::Show);
                let _ = disable_raw_mode();
                std::process::exit(128 + signal);
            }
            if batch.contains(&SIGUSR1) && settled.send(()).is_err() {
                return;
            }
        }
    });
    Ok(Handoff { paging, heard })
}

/// The signal of `batch` that ends the board: SIGTERM or SIGHUP, or SIGINT unless the pager has
/// the terminal. SIGUSR1 is the board's own (see [`Handoff::take_back`]).
fn ending(batch: &[i32], paging: bool) -> Option<i32> {
    use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
    batch.iter().copied().find(|&s| s == SIGTERM || s == SIGHUP || (s == SIGINT && !paging))
}

/// Who has the terminal, the board or the pager, as the signal thread judges an interrupt by.
struct Handoff {
    paging: Arc<AtomicBool>,
    /// A word from the signal thread each time it has taken in the board's SIGUSR1.
    heard: mpsc::Receiver<()>,
}

impl Handoff {
    fn give(&self) {
        self.paging.store(true, Ordering::SeqCst);
    }

    /// Takes the terminal back from the pager. A Ctrl-C that ended the pager was delivered to the
    /// board too, but the signal thread may not have taken it in yet: so the board first raises
    /// SIGUSR1 and waits for the thread to take that in. Both handlers have run by the time the
    /// raise returns (pending signals are handled before a thread returns to its code), so the
    /// thread meets the interrupt no later than the SIGUSR1, while the pager still has the terminal.
    fn take_back(&self) {
        while self.heard.try_recv().is_ok() {}
        if signal_hook::low_level::raise(signal_hook::consts::SIGUSR1).is_ok() {
            let _ = self.heard.recv_timeout(Duration::from_secs(1));
        }
        self.paging.store(false, Ordering::SeqCst);
    }
}

fn read(scope: Scope<'_>, ui: &Ui) -> Result<Board> {
    let m = scope.read()?;
    let room = m.room(scope.home);
    let accounts = crate::systems::view::shown_accounts(scope, &m, &room)?;
    Ok(Board::new(scope.cfg, &m, &room, &accounts, ui.shown.all, ui.shown.everywhere, now_micros()))
}

/// Folds the chart again at `now`; one that cannot be read keeps the last good chart, with the cause
/// above it. Reads the buses and nothing else: no reading is started.
fn refold(scope: Scope<'_>, ui: &mut Ui, now: u64) {
    match Chart::read(scope, &ui.usage, now) {
        Ok(c) => (ui.chart, ui.error) = (Some(c), None),
        Err(e) => ui.error = Some(format!("read failed (chart as of its last read): {e:#}")),
    }
}

/// How often the cost feed looks at every transcript, not only the new and the lately written.
const COST_FULL_SWEEP: Duration = Duration::from_mins(30);

/// The cost line, from a thread of its own: the board never waits on the transcripts. Once a minute
/// it refreshes the cost index ([`crate::systems::view::cost::index::refresh`]) and sends today's and
/// this week's dollars. Only directories whose time moved are listed and only the transcripts written
/// in the last ten minutes are looked at again, so a minute with nothing new costs a few hundred
/// `stat`s; the first refresh and one every half hour look at every transcript, which catches an
/// old session resumed in place (an append changes no directory's time).
fn cost_feed() -> mpsc::Receiver<String> {
    use crate::systems::view::cost;
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        if tx.send("API-equivalent cost: reading the transcripts…".into()).is_err() {
            return;
        }
        let mut full_at: Option<Instant> = None;
        let mut kept = None;
        loop {
            let prices = crate::config::Policy::load().map(|p| p.map(|(p, _)| p.prices().clone()).unwrap_or_default());
            let full = full_at.is_none_or(|t| t.elapsed() >= COST_FULL_SWEEP);
            if full {
                full_at = Some(Instant::now());
            }
            let sweep = if full { cost::Sweep::Full } else { cost::Sweep::Changed };
            // The last index is kept (without its dedup keys) so that a minute with nothing new reads no file.
            let line = match (cost::refresh(sweep, kept.take()), prices) {
                (Ok((mut index, _)), Ok(prices)) => {
                    let line = cost::summary(&index, &prices);
                    index.release_keys();
                    kept = Some(index);
                    line
                }
                (Err(e), _) | (_, Err(e)) => format!("API-equivalent cost: {e:#}"),
            };
            if tx.send(line).is_err() {
                return;
            }
            std::thread::sleep(Duration::from_secs(60));
        }
    });
    rx
}

fn board_loop(
    terminal: &mut DefaultTerminal,
    scope: Scope<'_>,
    ui: &mut Ui,
    every: Duration,
    cost: &mpsc::Receiver<String>,
    handoff: &Handoff,
) -> Result<Close> {
    let version = crate::os::binary_version();
    // A failed read keeps the last good board (at first, an empty one) and says why; the next read retries.
    let mut board = Board::default();
    let mut good_at = "never".to_owned();
    let mut stale = true;
    let mut read_at = Instant::now();
    let mut followed_at = read_at;
    let mut drawn: Option<i64> = None;
    let mut changed = true;
    loop {
        if stale {
            if crate::os::binary_version() != version {
                return Ok(Close::Upgraded);
            }
            if ui.view == View::Usage {
                refold(scope, ui, now_micros());
            } else {
                match read(scope, ui) {
                    Ok(b) => {
                        (board, ui.error) = (b, None);
                        good_at = crate::os::local(jiff::Timestamp::now()).strftime("%H:%M:%S %Z").to_string();
                    }
                    Err(e) => ui.error = Some(format!("read failed (board as of {good_at}): {e:#}")),
                }
                ui.sync(&board);
            }
            (read_at, changed) = (Instant::now(), true);
        }
        if read_at.elapsed() >= FOLLOW && followed_at.elapsed() >= FOLLOW {
            ui.follow();
            (followed_at, changed) = (Instant::now(), true);
        }
        if let Some(line) = cost.try_iter().last() {
            (ui.cost, changed) = (Some(line), true);
        }
        // Drawn on a change, else once a second for the clock: an idle board stays quiet.
        let second = jiff::Timestamp::now().as_second();
        if changed || drawn != Some(second) {
            terminal.draw(|f| draw::draw(f, &board, ui))?;
            (drawn, changed) = (Some(second), false);
        }
        stale = read_at.elapsed() >= every;
        if !event::poll(Duration::from_millis(250))? {
            continue;
        }
        let e = event::read()?;
        changed = matches!(e, Event::Resize(..));
        let Some(action) = ui.action(&e) else { continue };
        changed = true;
        match action {
            Action::Quit => return Ok(Close::Quit),
            Action::ToggleAll => (ui.shown.all, stale) = (!ui.shown.all, true),
            Action::ToggleEverywhere if ui.can_toggle => (ui.shown.everywhere, stale) = (!ui.shown.everywhere, true),
            Action::Chart => {
                ui.apply(action, &board);
                stale = true;
            }
            Action::Trend => ui.apply(action, &board),
            Action::Open => {
                if let Some(text) = ui.detail(&board).page.clone()
                    && let Err(e) = page(terminal, &text, handoff)
                {
                    ui.error = Some(format!("{e:#}"));
                }
            }
            a => ui.apply(a, &board),
        }
    }
}

/// Hands `text` to `$PAGER` (else `less`) with the terminal given back for as long as it runs,
/// then takes the terminal again, whatever the pager did.
fn page(terminal: &mut DefaultTerminal, text: &str, handoff: &Handoff) -> Result<()> {
    #[allow(clippy::disallowed_methods, reason = "the person at the terminal chooses their pager")]
    let pager = std::env::var("PAGER").ok().filter(|p| !p.trim().is_empty()).unwrap_or_else(|| "less".into());
    execute!(stdout(), DisableMouseCapture, LeaveAlternateScreen)?;
    disable_raw_mode()?;
    handoff.give();
    let ran = run_pager(&pager, text);
    handoff.take_back();
    enable_raw_mode()?;
    execute!(stdout(), EnterAlternateScreen, EnableMouseCapture)?;
    terminal.clear()?;
    ran
}

/// Runs `pager` through the shell on `text`, its stderr left on the terminal (a pager is
/// interactive: some prompt there, or read keys through it). One the shell cannot start, or that
/// fails, is an error from its exit status; one ended by Ctrl-C was meant to end.
fn run_pager(pager: &str, text: &str) -> Result<()> {
    let mut child = Command::new("sh")
        .args(["-c", pager])
        .stdin(Stdio::piped())
        .spawn()
        .with_context(|| format!("starting the pager {pager}"))?;
    // A pager that quits before reading it all closes the pipe; that is no failure.
    let _ = child.stdin.take().context("the pager's stdin")?.write_all(text.as_bytes());
    #[allow(clippy::disallowed_methods, reason = "the pager, in the user's foreground until they quit it")]
    let status = child.wait().with_context(|| format!("waiting for {pager}"))?;
    pager_outcome(pager, status)
}

fn pager_outcome(pager: &str, status: std::process::ExitStatus) -> Result<()> {
    use std::os::unix::process::ExitStatusExt;
    let sigint = signal_hook::consts::SIGINT;
    // Killed by the interrupt, or a shell reporting that its command was.
    if status.success() || status.signal() == Some(sigint) || status.code() == Some(128 + sigint) {
        return Ok(());
    }
    // What the shell or the pager said went to the terminal's main screen, under the board: it
    // shows once the board quits.
    let what = match status.code() {
        Some(127) => " (the shell found no such command)",
        Some(126) => " (the shell could not run it)",
        _ => "",
    };
    anyhow::bail!("pager {pager}: {status}{what}; what it said shows when the board quits")
}

#[cfg(test)]
mod tests;
