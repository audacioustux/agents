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
        report
            .check(signed_in(&dir), format_args!("account {name} signed in at {}", dir.display()));
    }
    match ctx.readings(false) {
        Ok(readings) => {
            for (name, meters) in readings {
                let readable = !meters.is_empty();
                report.check(readable, format_args!("account {name}'s /usage reads its meters"));
            }
        },
        Err(e) => report.check(false, format_args!("the accounts' /usage read: {e:#}")),
    }
    for p in config.active() {
        let dir = expand(p.local, home);
        report.check(
            dir.join(".git").exists(),
            format_args!("{} checkout at {}", p.name, dir.display()),
        );
        for seat in std::iter::once(p.lead).chain(p.managers) {
            let Some(account) = config.accounts.get(&seat.account) else { continue };
            report.check(
                trusts(&expand(&account.dir, home), &dir),
                format_args!(
                    "account {} trusts {}, where {}'s bridge works",
                    seat.account,
                    dir.display(),
                    p.name
                ),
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

/// Whether the account at `dir` has signed in. Any run of Claude Code writes `.claude.json`, a
/// `/usage` read on a fresh folder included, so that file alone proves nothing: the sign-in is
/// `.credentials.json`, or the account `.claude.json` names once it has one.
fn signed_in(dir: &Path) -> bool {
    dir.join(".credentials.json").is_file()
        || fs::read_to_string(dir.join(".claude.json"))
            .ok()
            .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
            .is_some_and(|config| config.get("oauthAccount").is_some())
}

/// Whether the account at `dir` has accepted Claude Code's trust dialog for `folder`. A bridge
/// cannot answer the dialog, so on an untrusted folder it exits at once and systemd restarts it
/// forever; running `claude` there once under that account and accepting it fixes that.
fn trusts(dir: &Path, folder: &Path) -> bool {
    fs::read_to_string(dir.join(".claude.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .and_then(|config| {
            config.get("projects")?.get(folder.to_str()?)?.get("hasTrustDialogAccepted")?.as_bool()
        })
        .unwrap_or(false)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_config_file_any_run_writes_is_not_a_sign_in() {
        let dir = tempfile::tempdir().expect("tempdir");
        let config = dir.path().join(".claude.json");
        assert!(!signed_in(dir.path()), "nothing there");
        fs::write(&config, r#"{"firstStartTime": "2026-12-11T11:33:36.674Z"}"#).expect("written");
        assert!(!signed_in(dir.path()), "what a /usage read on a fresh folder leaves");
        fs::write(&config, r#"{"oauthAccount": {"accountUuid": "x"}}"#).expect("written");
        assert!(signed_in(dir.path()));
        fs::remove_file(&config).expect("removed");
        fs::write(dir.path().join(".credentials.json"), "{}").expect("written");
        assert!(signed_in(dir.path()));
    }

    #[test]
    fn a_folder_is_trusted_only_once_its_dialog_was_accepted() {
        let dir = tempfile::tempdir().expect("tempdir");
        let config = dir.path().join(".claude.json");
        let optics = Path::new("/workspaces/Optics");
        assert!(!trusts(dir.path(), optics));
        fs::write(
            &config,
            r#"{"projects": {"/workspaces/Optics": {"hasTrustDialogAccepted": false}}}"#,
        )
        .expect("written");
        assert!(!trusts(dir.path(), optics));
        fs::write(
            &config,
            r#"{"projects": {"/workspaces/Optics": {"hasTrustDialogAccepted": true}}}"#,
        )
        .expect("written");
        assert!(trusts(dir.path(), optics));
        assert!(!trusts(dir.path(), Path::new("/workspaces/Tickify")));
    }
}
