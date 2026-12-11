//! Everything fleet asks of the laptop beyond its own files: the caller's HOME and PATH, and the
//! child processes it runs (`claude -p /usage`, `git ls-remote`, the alarm command). The rest of
//! the crate stays pure and takes what these return as arguments.

use std::env;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use anyhow::{Context as _, Result};

/// The caller's home, against which `~` in the config expands.
#[expect(clippy::disallowed_methods, reason = "the one reading of the caller's HOME")]
pub fn home() -> Result<PathBuf> {
    env::var_os("HOME").map(PathBuf::from).context("HOME is not set")
}

/// The first `program` on the caller's PATH.
#[expect(clippy::disallowed_methods, reason = "the one reading of the caller's PATH")]
pub fn which(program: &str) -> Option<PathBuf> {
    let path = env::var_os("PATH")?;
    env::split_paths(&path).map(|dir| dir.join(program)).find(|p| p.is_file())
}

/// `claude -p /usage` for the account whose config is `account_dir`, as relay reads it, bounded to
/// 90 seconds. A failure reads as no output, which parses as no meters.
pub fn read_usage(claude: &str, account_dir: &Path) -> String {
    Command::new("timeout")
        .args([
            "90",
            claude,
            "-p",
            "/usage",
            "--strict-mcp-config",
            "--setting-sources",
            "project,local",
        ])
        .env("CLAUDE_CONFIG_DIR", account_dir)
        .output()
        .map(|out| String::from_utf8_lossy(&out.stdout).into_owned())
        .unwrap_or_default()
}

/// `git ls-remote origin refs/heads/main` in the checkout at `dir`.
pub fn ls_remote_main(dir: &Path) -> Result<Output> {
    Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["ls-remote", "origin", "refs/heads/main"])
        .output()
        .context("running git ls-remote")
}

/// Run the alarm `command` with `message` appended. A failure is reported, not returned: the alarm
/// is already printed, and the state that keeps it from repeating must still be written.
pub fn ring(command: &[String], message: &str) {
    let Some((program, args)) = command.split_first() else { return };
    if let Err(e) = Command::new(program).args(args).arg(message).status() {
        eprintln!("fleet: the alarm command failed: {e}");
    }
}
