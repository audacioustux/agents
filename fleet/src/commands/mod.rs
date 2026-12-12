//! One function per subcommand: each reads what it needs through [`Ctx`], calls the pure modules,
//! prints, and returns the exit code. Output wording is part of the interface; `tests/cli.rs` pins it.

mod bridges;
mod digest;
mod jobs;
mod main_alarm;
mod review;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use jiff::tz::TimeZone;

use anyhow::{Context as _, Result, bail};

pub use self::bridges::{doctor, setup};
pub use self::digest::digest;
pub use self::jobs::{dispatch, job};
pub use self::main_alarm::{gated, watch_main};
pub use self::review::{promote, review};
use crate::clock;
use crate::config::{Active, Config, expand};
use crate::quota::{self, Meter, Window};
use crate::store::Store;
use crate::system;

/// What every command but `check` works from: a config with no problems, its state folder, and the
/// caller's home.
#[derive(Debug)]
pub struct Ctx {
    pub config: Config,
    pub store: Store,
    pub home: PathBuf,
}

impl Ctx {
    /// Load the config at `path`, refused unless it has no problems.
    pub fn load(path: &Path, home: PathBuf) -> Result<Self> {
        let config = load(path)?;
        let problems = config.problems();
        if !problems.is_empty() {
            let list: Vec<String> = problems.iter().map(ToString::to_string).collect();
            bail!("the config has problems; `fleet check` lists them:\n  {}", list.join("\n  "));
        }
        let store = Store::new(expand(&config.state_dir, &home));
        Ok(Self { config, store, home })
    }

    /// The enabled project `name`, or an error naming it.
    fn project(&self, name: &str) -> Result<Active<'_>> {
        self.config.project(name).with_context(|| format!("{name} is not an enabled project"))
    }

    /// Each account's meters, from the cache when it is younger than `quota.cache_secs`.
    fn readings(&self, refresh: bool) -> Result<BTreeMap<String, Vec<Meter>>> {
        let max_age = if refresh {
            Duration::ZERO
        } else {
            Duration::from_secs(self.config.quota.cache_secs)
        };
        let (now, local) = (clock::now(), TimeZone::system());
        let mut out = BTreeMap::new();
        for (name, account) in &self.config.accounts {
            let text = if let Some(cached) = self.store.usage(name, max_age)? {
                cached
            } else {
                let read =
                    system::read_usage(&self.config.claude, &expand(&account.dir, &self.home));
                self.store.set_usage(name, &read)?;
                read
            };
            out.insert(name.clone(), quota::parse_usage(&text, now, &local));
        }
        Ok(out)
    }
}

fn load(path: &Path) -> Result<Config> {
    let text = fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    Config::parse(&text).with_context(|| format!("parsing {}", path.display()))
}

/// `fleet check`: every problem in the config, or a one-line summary when there are none.
pub fn check(path: &Path) -> Result<ExitCode> {
    let config = load(path)?;
    let problems = config.problems();
    for p in &problems {
        println!("{p}");
    }
    if !problems.is_empty() {
        return Ok(ExitCode::FAILURE);
    }
    println!(
        "ok: {} accounts, {} enabled projects",
        config.accounts.len(),
        config.active().count()
    );
    Ok(ExitCode::SUCCESS)
}

/// `fleet quota`: every meter of every account.
pub fn quota(ctx: &Ctx, refresh: bool) -> Result<ExitCode> {
    for (account, meters) in ctx.readings(refresh)? {
        if meters.is_empty() {
            println!("{account}: unreadable");
            continue;
        }
        let now = clock::now();
        let line: Vec<String> = meters
            .iter()
            .map(|m| {
                let gone = match (m.window, m.week_elapsed(now)) {
                    (Window::Week, Some(e)) => format!(" ({:.0}% of its week gone)", e * 100.0),
                    (Window::Week, None) => " (reset unreadable: paced as just begun)".to_owned(),
                    (Window::FiveHours, _) => String::new(),
                };
                format!("{} {:.0}%{gone}", m.name, m.used * 100.0)
            })
            .collect();
        println!("{account}: {}", line.join(", "));
    }
    Ok(ExitCode::SUCCESS)
}

/// `fleet status`: each project's threads against its cap, and each account's fullest meter.
pub fn status(ctx: &Ctx) -> Result<ExitCode> {
    let jobs = ctx.store.jobs()?;
    for p in ctx.config.active() {
        let mine = || jobs.iter().filter(|j| j.project == p.name);
        let holding = mine().filter(|j| j.state.holds_a_thread()).count();
        println!("{} ({}): {holding} of {} threads", p.name, p.repo, p.cap);
        for j in mine().filter(|j| !j.state.is_final()) {
            let pr = j.pr.map(|n| format!(" PR #{n}")).unwrap_or_default();
            let account = j.account.as_ref().map(|a| format!(" on {a}")).unwrap_or_default();
            println!("  {} #{}: {}{pr}{account}", j.id, j.issue, j.state);
        }
    }
    for (account, meters) in ctx.readings(false)? {
        match quota::fullest(&meters) {
            Some(m) => println!("{account}: fullest {} at {:.0}%", m.name, m.used * 100.0),
            None => println!("{account}: usage unreadable"),
        }
    }
    Ok(ExitCode::SUCCESS)
}
