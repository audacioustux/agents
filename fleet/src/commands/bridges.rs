//! `fleet setup` and `fleet doctor`: the bridges' files on disk, and the laptop's checks.

use std::fmt::Display;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::Result;

use super::Ctx;
use crate::config::expand;
use crate::setup::{self, Change, Host};
use crate::store;
use crate::system;

/// `fleet setup`: write each bridge's files under `out` that are new or changed, and list them all.
pub fn setup(ctx: &Ctx, out: &str, socat_dir: Option<&Path>, dry_run: bool) -> Result<ExitCode> {
    let out = expand(out, &ctx.home);
    for f in setup::render(&ctx.config, &Host::laptop(&ctx.home, socat_dir)) {
        let target = out.join(&f.path);
        let change = setup::compare(&f, fs::read_to_string(&target).ok().as_deref());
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

/// `fleet doctor`: one `ok` or `FAIL` line per check, failing if any check did.
pub fn doctor(ctx: &Ctx, socat_dir: Option<&Path>) -> ExitCode {
    let Ctx { config, store, home } = ctx;
    let mut report = Report::default();
    for (name, a) in &config.accounts {
        let dir = expand(&a.dir, home);
        let signed_in =
            dir.join(".claude.json").is_file() || dir.join(".credentials.json").is_file();
        report.check(signed_in, format_args!("account {name} signed in at {}", dir.display()));
    }
    for p in config.active() {
        if let Some(local) = &p.project.local {
            let dir = expand(local, home);
            report.check(
                dir.join(".git").exists(),
                format_args!("{} checkout at {}", p.name, dir.display()),
            );
        }
    }
    let probe = store.root().join(".doctor");
    report.check(
        store::write_atomic(&probe, "ok").is_ok() && fs::remove_file(&probe).is_ok(),
        format_args!("state folder {} writable", store.root().display()),
    );
    let socat = socat_dir
        .map(|d| d.join("socat"))
        .filter(|p| p.is_file())
        .or_else(|| system::which("socat"));
    report.check(socat.is_some(), "socat for the bridges' sandbox (pass --socat-dir on NixOS)");
    report.check(system::which("bwrap").is_some(), "bubblewrap for the bridges' sandbox");
    let claude = system::which(&config.claude).is_some() || Path::new(&config.claude).is_file();
    report.check(claude, format_args!("{} on PATH", config.claude));

    let units = home.join(".config/systemd/user");
    let rendered = setup::render(config, &Host::laptop(home, socat_dir));
    for f in rendered.iter().filter(|f| f.path.starts_with("systemd")) {
        let name: PathBuf = f.path.file_name().map(PathBuf::from).unwrap_or_default();
        let installed = fs::read_to_string(units.join(&name)).ok();
        report.check(
            setup::compare(f, installed.as_deref()) == Change::Same,
            format_args!("unit {} installed and current", name.display()),
        );
    }
    report.exit_code()
}

/// The doctor's tally.
#[derive(Debug, Default)]
struct Report {
    failed: usize,
}

impl Report {
    fn check(&mut self, ok: bool, what: impl Display) {
        println!("{} {what}", if ok { "ok  " } else { "FAIL" });
        if !ok {
            self.failed += 1;
        }
    }

    fn exit_code(&self) -> ExitCode {
        if self.failed == 0 { ExitCode::SUCCESS } else { ExitCode::FAILURE }
    }
}
