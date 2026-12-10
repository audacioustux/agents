//! `fleet`: the laptop's side of running coding work as Claude project threads. It dispatches by
//! quota and caps, keeps each job's state machine, watches main, renders the sandboxed bridges'
//! services, and writes the daily digest. It starts no Claude session of its own beyond the
//! `/usage` read, and it never starts, stops or enables a service.

mod config;
mod digest;
mod dispatch;
mod job;
mod mainwatch;
mod quota;
mod review;
mod setup;
mod store;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{Context as _, Result, bail};
use clap::{Parser, Subcommand};

use crate::config::{Config, expand};
use crate::dispatch::Decision;
use crate::job::{Event, Job};
use crate::mainwatch::Verdict;
use crate::setup::Change;
use crate::store::Store;

/// Red checks a thread gets before its job fails back to the lead.
const MAX_ROUNDS: u32 = 3;

#[derive(Debug, Parser)]
#[command(version, about)]
struct Cli {
    /// The config; `~` is the caller's home.
    #[arg(long, global = true, default_value = "~/fleet/fleet.toml")]
    config: String,
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Debug, Subcommand)]
enum Cmd {
    /// Check the config and say every problem.
    Check,
    /// Each project's jobs and each account's room.
    Status,
    /// Read every account's meters (cached for `quota.cache_secs` unless --refresh).
    Quota {
        #[arg(long)]
        refresh: bool,
    },
    /// Create, move or list jobs.
    Job {
        #[command(subcommand)]
        what: JobCmd,
    },
    /// Pick the manager project for a planned job. Prints the decision; --record also moves the job.
    Dispatch {
        id: String,
        #[arg(long)]
        record: bool,
    },
    /// Compare each project's main with the train's last gated commit; exit 2 on a new alarm.
    WatchMain,
    /// Record the commit the train just gated and pushed, so the main alarm stays quiet for it.
    Gated { project: String, commit: String },
    /// Write each bridge's settings and systemd unit under --out, and list what changed.
    Setup {
        #[arg(long, default_value = "~/fleet")]
        out: String,
        /// The directory holding socat (on NixOS: `nix build --print-out-paths nixpkgs#socat`/bin).
        #[arg(long)]
        socat_dir: Option<PathBuf>,
        /// Show what would change without writing.
        #[arg(long)]
        dry_run: bool,
    },
    /// The next review step for a job's pull request: the tier its diff needs, whether the evidence
    /// holds, and who looks next. No model's verdict accepts anything on its own.
    Review {
        id: String,
        /// Changed paths, comma-separated.
        #[arg(long, value_delimiter = ',')]
        paths: Vec<String>,
        #[arg(long)]
        lines: u32,
        /// A test failed before the change and passes after it.
        #[arg(long)]
        fail_first: bool,
        #[arg(long)]
        green: bool,
        /// Every changed file is one the brief named.
        #[arg(long)]
        in_scope: bool,
        /// Which tier reviewed it, if one did: small or strong.
        #[arg(long)]
        reviewed_by: Option<String>,
        /// That review's word: pass, escalate or send-back.
        #[arg(long)]
        verdict: Option<String>,
    },
    /// After a spot check disagreed: send this path prefix (or `kind:<kind>`) to the strong tier for good.
    Promote { what: String },
    /// The daily digest, printed. Jobs that landed or failed since the last digest are named once.
    Digest,
    /// Check the laptop: config, accounts, checkouts, state, socat, the bridges' units.
    Doctor {
        #[arg(long)]
        socat_dir: Option<PathBuf>,
    },
}

#[derive(Debug, Subcommand)]
enum JobCmd {
    /// A planned job for an issue.
    New {
        id: String,
        #[arg(long)]
        project: String,
        #[arg(long)]
        issue: u64,
        /// The job kind, which picks the model from the project's `models`.
        #[arg(long)]
        kind: Option<String>,
    },
    /// Apply an event: started, pr-opened, check-failed, check-passed, approved, sent-back, landed,
    /// cancel, or fail:<reason>.
    Move {
        id: String,
        event: String,
        #[arg(long)]
        pr: Option<u64>,
    },
    List,
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("fleet: {e:#}");
            ExitCode::FAILURE
        }
    }
}

fn home() -> Result<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from).context("HOME is not set")
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

fn load(path: &str, home: &Path) -> Result<Config> {
    let path = expand(path, home);
    let text = fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
    Config::parse(&text).with_context(|| format!("parsing {}", path.display()))
}

/// The config, refused unless it has no problems.
fn load_clean(path: &str, home: &Path) -> Result<Config> {
    let c = load(path, home)?;
    let problems = c.problems();
    if !problems.is_empty() {
        let list: Vec<String> = problems.iter().map(ToString::to_string).collect();
        bail!("the config has problems; `fleet check` lists them:\n  {}", list.join("\n  "));
    }
    Ok(c)
}

fn run(cli: Cli) -> Result<ExitCode> {
    let home = home()?;
    if let Cmd::Check = cli.command {
        let c = load(&cli.config, &home)?;
        let problems = c.problems();
        for p in &problems {
            println!("{p}");
        }
        if problems.is_empty() {
            println!("ok: {} accounts, {} enabled projects", c.accounts.len(), c.active().count());
            return Ok(ExitCode::SUCCESS);
        }
        return Ok(ExitCode::FAILURE);
    }
    let config = load_clean(&cli.config, &home)?;
    let store = Store::new(expand(&config.state_dir, &home));
    match cli.command {
        Cmd::Check => unreachable!("handled above"),
        Cmd::Status => status(&config, &store, &home),
        Cmd::Quota { refresh } => {
            for (account, meters) in readings(&config, &store, &home, refresh)? {
                let line: Vec<String> = meters.iter().map(|m| format!("{} {:.0}%", m.name, m.used * 100.0)).collect();
                println!("{account}: {}", if line.is_empty() { "unreadable".to_owned() } else { line.join(", ") });
            }
            Ok(ExitCode::SUCCESS)
        }
        Cmd::Job { what } => job_cmd(&config, &store, what),
        Cmd::Dispatch { id, record } => dispatch_cmd(&config, &store, &home, &id, record),
        Cmd::WatchMain => watch_main(&config, &store, &home),
        Cmd::Gated { project, commit } => {
            if config.project(&project).is_none() {
                bail!("{project} is not an enabled project");
            }
            store.set_value(&format!("main/{project}.gated"), &commit)?;
            Ok(ExitCode::SUCCESS)
        }
        Cmd::Setup { out, socat_dir, dry_run } => {
            setup_cmd(&config, &home, &expand(&out, &home), socat_dir.as_deref(), dry_run)
        }
        Cmd::Review { id, paths, lines, fail_first, green, in_scope, reviewed_by, verdict } => {
            let j = store.job(&id)?.with_context(|| format!("no job {id}"))?;
            let p = config.project(&j.project).with_context(|| format!("{} is not an enabled project", j.project))?;
            let promoted: Vec<String> =
                store.value("review/promoted")?.map(|v| v.lines().map(str::to_owned).collect()).unwrap_or_default();
            let diff = review::Diff { paths: &paths, lines, kind: j.kind.as_deref() };
            let (tier, why) = review::tier(&diff, &config.review, &p.project.risky_paths, &promoted);
            let parse_tier = |t: &str| match t {
                "small" => Ok(review::Tier::Small),
                "strong" => Ok(review::Tier::Strong),
                other => bail!("{other} is not a tier (small or strong)"),
            };
            let reviewed_by = reviewed_by.as_deref().map(parse_tier).transpose()?;
            let verdict = match verdict.as_deref() {
                None => None,
                Some("pass") => Some(review::Verdict::Pass),
                Some("escalate") => Some(review::Verdict::Escalate),
                Some("send-back") => Some(review::Verdict::SendBack),
                Some(other) => bail!("{other} is not a verdict (pass, escalate or send-back)"),
            };
            let evidence = review::Evidence { fail_first, check_green: green, in_scope };
            let sampled = review::sampled(&id, config.review.sample_one_in);
            println!("{id}: {:?} tier{}", tier, why.map(|w| format!(" ({w})")).unwrap_or_default());
            match review::next(evidence, tier, reviewed_by, verdict, sampled) {
                review::Next::SendBack(reasons) => println!("send back: {}", reasons.join("; ")),
                review::Next::StrongReview(why) => println!("strong review: {why}"),
                review::Next::ToLead => println!("to the lead"),
            }
            Ok(ExitCode::SUCCESS)
        }
        Cmd::Promote { what } => {
            let mut all: Vec<String> =
                store.value("review/promoted")?.map(|v| v.lines().map(str::to_owned).collect()).unwrap_or_default();
            if !all.contains(&what) {
                all.push(what);
            }
            store.set_value("review/promoted", &all.join("\n"))?;
            Ok(ExitCode::SUCCESS)
        }
        Cmd::Digest => digest_cmd(&config, &store, &home),
        Cmd::Doctor { socat_dir } => Ok(doctor(&config, &store, &home, socat_dir.as_deref())),
    }
}

/// Each account's meters, from the cache when it is fresh enough.
fn readings(config: &Config, store: &Store, home: &Path, refresh: bool) -> Result<BTreeMap<String, Vec<quota::Meter>>> {
    let max_age = if refresh { Duration::ZERO } else { Duration::from_secs(config.quota.cache_secs) };
    let mut out = BTreeMap::new();
    for (name, account) in &config.accounts {
        let cache = format!("quota/{name}.txt");
        let text = if let Some(t) = store.fresh(&cache, max_age)? {
            t
        } else {
            let t = read_usage(&config.claude, &expand(&account.dir, home));
            store.set_value(&cache, &t)?;
            t
        };
        out.insert(name.clone(), quota::parse_usage(&text));
    }
    Ok(out)
}

/// `claude -p /usage` for one account, as relay reads it. A failure reads as no meters.
fn read_usage(claude: &str, dir: &Path) -> String {
    let out = Command::new("timeout")
        .args(["90", claude, "-p", "/usage", "--strict-mcp-config", "--setting-sources", "project,local"])
        .env("CLAUDE_CONFIG_DIR", dir)
        .output();
    match out {
        Ok(o) => String::from_utf8_lossy(&o.stdout).into_owned(),
        Err(_) => String::new(),
    }
}

fn status(config: &Config, store: &Store, home: &Path) -> Result<ExitCode> {
    let jobs = store.jobs()?;
    for p in config.active() {
        let holding = jobs.iter().filter(|j| j.project == p.name && j.state.holds_a_thread()).count();
        println!("{} ({}): {holding} of {} threads", p.name, p.repo, p.cap);
        for j in jobs.iter().filter(|j| j.project == p.name && !j.state.is_final()) {
            let pr = j.pr.map(|n| format!(" PR #{n}")).unwrap_or_default();
            println!(
                "  {} #{}: {}{pr}{}",
                j.id,
                j.issue,
                j.state,
                j.account.as_ref().map(|a| format!(" on {a}")).unwrap_or_default()
            );
        }
    }
    for (account, meters) in readings(config, store, home, false)? {
        match meters.iter().max_by(|a, b| a.used.total_cmp(&b.used)) {
            Some(m) => println!("{account}: fullest {} at {:.0}%", m.name, m.used * 100.0),
            None => println!("{account}: usage unreadable"),
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn job_cmd(config: &Config, store: &Store, what: JobCmd) -> Result<ExitCode> {
    match what {
        JobCmd::New { id, project, issue, kind } => {
            if config.project(&project).is_none() {
                bail!("{project} is not an enabled project");
            }
            if store.job(&id)?.is_some() {
                bail!("job {id} exists");
            }
            let mut j = Job::new(id, project, issue);
            j.kind = kind;
            store.save_job(&j)?;
            println!("{}: planned", j.id);
        }
        JobCmd::Move { id, event, pr } => {
            let mut j = store.job(&id)?.with_context(|| format!("no job {id}"))?;
            let e = Event::parse(&event).with_context(|| format!("{event} is not an event"))?;
            if e == Event::Dispatch {
                bail!("dispatch through `fleet dispatch {id} --record`, which picks the account");
            }
            j.apply(&e, MAX_ROUNDS, now())?;
            if pr.is_some() {
                j.pr = pr;
            }
            store.save_job(&j)?;
            println!("{}: {}", j.id, j.state);
        }
        JobCmd::List => {
            for j in store.jobs()? {
                println!("{} {} #{}: {}", j.id, j.project, j.issue, j.state);
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn dispatch_cmd(config: &Config, store: &Store, home: &Path, id: &str, record: bool) -> Result<ExitCode> {
    let mut j = store.job(id)?.with_context(|| format!("no job {id}"))?;
    let jobs = store.jobs()?;
    let readings = readings(config, store, home, false)?;
    match dispatch::decide(config, &j.project, j.kind.as_deref(), &jobs, &readings) {
        Decision::Go { seat, model, room } => {
            println!(
                "{id}: {} project {} with {:.0}% room{}",
                seat.account,
                seat.project,
                room * 100.0,
                model.map(|m| format!(", model {m}")).unwrap_or_default()
            );
            if record {
                j.apply(&Event::Dispatch, MAX_ROUNDS, now())?;
                j.account = Some(seat.account.clone());
                j.model = model.map(str::to_owned);
                store.save_job(&j)?;
            }
            Ok(ExitCode::SUCCESS)
        }
        Decision::Wait { reasons } => {
            println!("{id}: waits");
            for r in reasons {
                println!("  {r}");
            }
            Ok(ExitCode::from(3))
        }
    }
}

fn watch_main(config: &Config, store: &Store, home: &Path) -> Result<ExitCode> {
    let mut raised = false;
    for p in config.active() {
        let Some(local) = &p.project.local else { continue };
        let out = Command::new("git")
            .arg("-C")
            .arg(expand(local, home))
            .args(["ls-remote", "origin", "refs/heads/main"])
            .output()
            .context("running git ls-remote")?;
        let text = String::from_utf8_lossy(&out.stdout);
        let Some(tip) = mainwatch::tip_from_ls_remote(&text) else {
            eprintln!("{}: could not read main ({})", p.name, String::from_utf8_lossy(&out.stderr).trim());
            continue;
        };
        let gated = store.value(&format!("main/{}.gated", p.name))?;
        let alarmed = store.value(&format!("main/{}.alarmed", p.name))?;
        match mainwatch::judge(p.name, tip, gated.as_deref(), alarmed.as_deref()) {
            Verdict::Quiet | Verdict::Reported => {}
            Verdict::Alarm(msg) => {
                println!("{msg}");
                alarm(config, &msg);
                store.set_value(&format!("main/{}.alarmed", p.name), tip)?;
                raised = true;
            }
        }
    }
    Ok(if raised { ExitCode::from(2) } else { ExitCode::SUCCESS })
}

fn alarm(config: &Config, msg: &str) {
    let Some((program, args)) = config.alarm.command.split_first() else { return };
    if let Err(e) = Command::new(program).args(args).arg(msg).status() {
        eprintln!("fleet: the alarm command failed: {e}");
    }
}

fn setup_cmd(config: &Config, home: &Path, out: &Path, socat_dir: Option<&Path>, dry_run: bool) -> Result<ExitCode> {
    let path = "/run/current-system/sw/bin:/usr/bin:/bin";
    let host = setup::Host { home, socat_dir, path };
    for f in setup::render(config, &host) {
        let target = out.join(&f.path);
        let on_disk = fs::read_to_string(&target).ok();
        let change = setup::compare(&f, on_disk.as_deref());
        let word = match change {
            Change::New => "new",
            Change::Changed => "changed",
            Change::Same => "same",
        };
        println!("{word:8} {}", target.display());
        if change != Change::Same && !dry_run {
            store::write_atomic(&target, &f.content)?;
        }
    }
    if !dry_run {
        println!(
            "nothing was started; to run a bridge: link its unit into ~/.config/systemd/user and `systemctl --user enable --now` it"
        );
    }
    Ok(ExitCode::SUCCESS)
}

fn digest_cmd(config: &Config, store: &Store, home: &Path) -> Result<ExitCode> {
    let jobs = store.jobs()?;
    let reported: Vec<String> =
        store.value("digest/reported")?.map(|v| v.split(',').map(str::to_owned).collect()).unwrap_or_default();
    let since: Vec<String> = jobs
        .iter()
        .filter(|j| matches!(j.state.name(), "landed" | "failed") && !reported.contains(&j.id))
        .map(|j| j.id.clone())
        .collect();
    let readings = readings(config, store, home, false)?;
    let mut alarms = BTreeMap::new();
    for p in config.active() {
        if let Some(a) = store.value(&format!("main/{}.alarmed", p.name))?
            && store.value(&format!("main/{}.gated", p.name))?.as_deref() != Some(a.as_str())
        {
            alarms.insert(p.name, format!("main at {}", &a[..a.len().min(12)]));
        }
    }
    let date = utc_date(now());
    let text = digest::render(&digest::Inputs {
        date: &date,
        projects: config.active().map(|p| p.name).collect(),
        jobs: &jobs,
        since: &since,
        readings: readings.iter().map(|(k, v)| (k.as_str(), v.clone())).collect(),
        alarms,
    });
    print!("{text}");
    let mut all = reported;
    all.extend(since);
    store.set_value("digest/reported", &all.join(","))?;
    Ok(ExitCode::SUCCESS)
}

fn doctor(config: &Config, store: &Store, home: &Path, socat_dir: Option<&Path>) -> ExitCode {
    let mut bad = 0;
    let mut check = |ok: bool, what: String| {
        println!("{} {what}", if ok { "ok  " } else { "FAIL" });
        if !ok {
            bad += 1;
        }
    };
    for (name, a) in &config.accounts {
        let dir = expand(&a.dir, home);
        check(
            dir.join(".claude.json").is_file() || dir.join(".credentials.json").is_file(),
            format!("account {name} signed in at {}", dir.display()),
        );
    }
    for p in config.active() {
        if let Some(local) = &p.project.local {
            let dir = expand(local, home);
            check(dir.join(".git").exists(), format!("{} checkout at {}", p.name, dir.display()));
        }
    }
    let probe = store.root().join(".doctor");
    check(
        store::write_atomic(&probe, "ok").is_ok() && fs::remove_file(&probe).is_ok(),
        format!("state folder {} writable", store.root().display()),
    );
    let socat = socat_dir.map(|d| d.join("socat")).filter(|p| p.is_file()).or_else(|| which("socat"));
    check(socat.is_some(), "socat for the bridges' sandbox (pass --socat-dir on NixOS)".to_owned());
    check(which("bwrap").is_some(), "bubblewrap for the bridges' sandbox".to_owned());
    check(which(&config.claude).is_some() || Path::new(&config.claude).is_file(), format!("{} on PATH", config.claude));
    let units = home.join(".config/systemd/user");
    let host = setup::Host { home, socat_dir, path: "/run/current-system/sw/bin:/usr/bin:/bin" };
    for f in setup::render(config, &host).iter().filter(|f| f.path.starts_with("systemd")) {
        let name = f.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let installed = fs::read_to_string(units.join(&name)).ok();
        check(setup::compare(f, installed.as_deref()) == Change::Same, format!("unit {name} installed and current"));
    }
    if bad == 0 { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

fn which(program: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).map(|d| d.join(program)).find(|p| p.is_file())
}

/// `YYYY-MM-DD` in UTC for unix seconds (Howard Hinnant's days-to-civil).
fn utc_date(secs: i64) -> String {
    let z = secs.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

#[cfg(test)]
mod tests {
    use super::utc_date;

    #[test]
    fn dates_are_utc_calendar_days() {
        assert_eq!(utc_date(0), "1970-01-01");
        assert_eq!(utc_date(1_796_947_200), "2026-12-11");
        assert_eq!(utc_date(951_782_400), "2000-02-29");
    }
}
