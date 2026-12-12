//! What `fleet setup` writes: one sandboxed bridge per account and project checkout, serving every
//! Claude project of that account that works there, as a settings file and a systemd user service. Rendering is pure; the caller writes the files, reports what changed, and
//! never starts, stops or enables a service on its own.

use std::path::{Path, PathBuf};

use serde_json::json;
use sha2::{Digest, Sha256};

use crate::config::{Active, Config, Seat, expand};

/// One file setup wants on disk, relative to its output directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    pub path: PathBuf,
    pub content: String,
}

/// Paths a bridge must never read, beyond other accounts' config.
const DENY: [&str; 6] =
    ["~/.ssh", "~/.config/gh", "~/.git-credentials", "~/.netrc", "~/.aws", "~/.npmrc"];

/// Where the inputs that are not in the config come from.
#[derive(Debug, Clone)]
pub struct Host<'a> {
    pub home: &'a Path,
    /// The directory holding `socat`, put first on the bridge's PATH (the sandbox needs it; on
    /// NixOS it comes from the store, nothing installed).
    pub socat_dir: Option<&'a Path>,
    /// The PATH the bridge gets after `socat_dir`.
    pub path: &'a str,
}

impl<'a> Host<'a> {
    /// The laptop as fleet runs on it: NixOS's system profile, then the usual directories.
    pub fn laptop(home: &'a Path, socat_dir: Option<&'a Path>) -> Self {
        Self { home, socat_dir, path: "/run/current-system/sw/bin:/usr/bin:/bin" }
    }
}

/// The bridge's name: `<project>-<account>`.
pub fn bridge_id(project: &str, seat: &Seat) -> String {
    format!("{project}-{}", seat.account)
}

/// Every file for every enabled project's bridges, sorted by path.
pub fn render(config: &Config, host: &Host<'_>) -> Vec<File> {
    let mut files = Vec::new();
    for p in config.active() {
        for seat in std::iter::once(p.lead).chain(p.managers) {
            let id = bridge_id(p.name, seat);
            let settings = settings_json(config, seat, host.home);
            let hash = hex8(&settings);
            let settings_path =
                PathBuf::from("bridges").join(&id).join(format!("settings-{hash}.json"));
            let settings_at = host.home.join("fleet").join(&settings_path);
            let unit = unit_text(config, &p, seat, &id, &settings_at, host);
            files.push(File { path: settings_path, content: settings });
            files.push(File {
                path: PathBuf::from("systemd").join(format!("fleet-bridge-{id}.service")),
                content: unit,
            });
        }
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    files.dedup_by(|a, b| a.path == b.path);
    files
}

fn settings_json(config: &Config, seat: &Seat, home: &Path) -> String {
    let mut deny: Vec<String> = config
        .accounts
        .iter()
        .filter(|(name, _)| **name != seat.account)
        .map(|(_, a)| expand(&a.dir, home).display().to_string())
        .collect();
    deny.extend(DENY.iter().map(|d| expand(d, home).display().to_string()));
    let read_rules: Vec<String> = deny.iter().map(|d| format!("Read({d}/**)")).collect();
    let value = json!({
        "sandbox": {
            "enabled": true,
            "failIfUnavailable": true,
            "allowUnsandboxedCommands": false,
            "autoAllowBashIfSandboxed": true,
            "filesystem": { "denyRead": deny }
        },
        "permissions": { "deny": read_rules }
    });
    let mut text = serde_json::to_string_pretty(&value).expect("a json! value serializes");
    text.push('\n');
    text
}

/// The systemd user unit for one bridge; `{name}` placeholders are filled by [`unit_text`].
const UNIT_TEMPLATE: &str = include_str!("setup/bridge.service");

/// The unit runs the bridge in the project's checkout, which the account has accepted the trust
/// dialog for, and gives each thread's session a git worktree of its own (`--spawn worktree`), so
/// threads running at once never share a working tree; at most the project's cap run at once.
/// Every project of the account that asks for this checkout is served by this one bridge.
fn unit_text(
    config: &Config,
    project: &Active<'_>,
    seat: &Seat,
    id: &str,
    settings: &Path,
    host: &Host<'_>,
) -> String {
    let checkout = expand(project.local, host.home);
    let config_dir =
        config.accounts.get(&seat.account).map(|a| expand(&a.dir, host.home)).unwrap_or_default();
    let path = match host.socat_dir {
        Some(s) => format!("{}:{}", s.display(), host.path),
        None => host.path.to_owned(),
    };
    fill(
        UNIT_TEMPLATE,
        &[
            ("id", id),
            ("project", &seat.project),
            ("config_dir", &config_dir.display().to_string()),
            ("path", &path),
            ("checkout", &checkout.display().to_string()),
            ("capacity", &project.cap.to_string()),
            ("claude", &config.claude),
            ("settings", &settings.display().to_string()),
        ],
    )
}

/// `template` with each `{name}` replaced by its value from `vars`, in one pass: a value is never
/// read for placeholders of its own.
///
/// # Panics
///
/// On a placeholder `vars` does not name, or one left open: the template is fleet's own, so either
/// is a bug in it, and the golden-file test catches it.
fn fill(template: &str, vars: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some((text, tail)) = rest.split_once('{') {
        let (name, after) = tail.split_once('}').expect("every template placeholder is closed");
        let value = vars
            .iter()
            .find_map(|&(k, v)| (k == name).then_some(v))
            .unwrap_or_else(|| panic!("the template names {{{name}}}, which nothing fills"));
        out.push_str(text);
        out.push_str(value);
        rest = after;
    }
    out.push_str(rest);
    out
}

/// The first four bytes of `text`'s SHA-256, as hex: enough to tell one settings file from the next.
fn hex8(text: &str) -> String {
    let h = Sha256::digest(text.as_bytes());
    format!("{:08x}", u32::from_be_bytes([h[0], h[1], h[2], h[3]]))
}

/// How a rendered file compares with what is on disk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    New,
    Changed,
    Same,
}

pub fn compare(file: &File, on_disk: Option<&str>) -> Change {
    match on_disk {
        None => Change::New,
        Some(text) if text == file.content => Change::Same,
        Some(_) => Change::Changed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rendered() -> Vec<File> {
        let mut c = Config::parse(include_str!("../fleet.example.toml")).expect("parses");
        c.skills_pin = "abc".into();
        let host = Host {
            home: Path::new("/home/dev"),
            socat_dir: Some(Path::new("/nix/store/x-socat/bin")),
            path: "/usr/bin",
        };
        render(&c, &host)
    }

    #[test]
    fn one_settings_file_and_one_unit_per_bridge() {
        let files = rendered();
        let units: Vec<String> = files
            .iter()
            .filter(|f| f.path.starts_with("systemd"))
            .map(|f| f.path.file_name().expect("name").to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            units,
            [
                "fleet-bridge-anydrop-f5.service",
                "fleet-bridge-anydrop-fa.service",
                "fleet-bridge-cortex-f4.service",
                "fleet-bridge-cortex-f6.service",
                "fleet-bridge-optics-f6.service",
                "fleet-bridge-optics-f9.service",
                "fleet-bridge-tickify-f6.service",
                "fleet-bridge-tickify-f9.service",
            ]
        );
        assert_eq!(files.len(), 16);
    }

    #[test]
    fn a_bridge_cannot_read_other_accounts_or_credentials() {
        let files = rendered();
        let s = files.iter().find(|f| f.path.starts_with("bridges/optics-f6")).expect("settings");
        assert!(
            s.content.contains("/home/dev/.claude.6b08c1f9"),
            "another account's config is denied"
        );
        assert!(!s.content.contains("/home/dev/.claude.6b08c1f6\""), "its own is not");
        assert!(
            s.content.contains("/home/dev/.config/gh")
                && s.content.contains("\"failIfUnavailable\": true")
        );
    }

    #[test]
    fn the_unit_runs_the_bridge_sandboxed_and_restarts_it() {
        let files = rendered();
        let u = files
            .iter()
            .find(|f| f.path.ends_with("fleet-bridge-optics-f9.service"))
            .expect("unit");
        assert!(u.content.contains("Environment=CLAUDE_CONFIG_DIR=/home/dev/.claude.6b08c1f9"));
        assert!(u.content.contains("Environment=PATH=/nix/store/x-socat/bin:/usr/bin"));
        assert!(u.content.contains(
            "remote-control --spawn worktree --no-create-session-in-dir --capacity 4 --settings /home/dev/fleet/bridges/optics-f9/settings-"
        ));
        assert!(u.content.contains("Restart=on-failure"));
    }

    #[test]
    fn a_settings_change_changes_its_name() {
        let a = rendered();
        let mut c = Config::parse(include_str!("../fleet.example.toml")).expect("parses");
        c.accounts.remove("f4");
        let host = Host { home: Path::new("/home/dev"), socat_dir: None, path: "/usr/bin" };
        let b = render(&c, &host);
        let name = |fs: &[File]| {
            fs.iter().find(|f| f.path.starts_with("bridges/optics-f9")).map(|f| f.path.clone())
        };
        assert_ne!(name(&a), name(&b));
    }

    #[test]
    fn the_unit_and_settings_are_byte_for_byte_these() {
        let files = rendered();
        let file = |name: &str| {
            files.iter().find(|f| f.path.ends_with(name)).expect(name).content.as_str()
        };
        assert_eq!(
            file("fleet-bridge-optics-f9.service"),
            include_str!("setup/testdata/fleet-bridge-optics-f9.service")
        );
        assert_eq!(
            file("settings-c800b58e.json"),
            include_str!("setup/testdata/optics-f9.settings.json")
        );
    }

    #[test]
    fn fill_replaces_each_placeholder_once() {
        let got = fill("{a} and {b}, {a}", &[("a", "{b}"), ("b", "2")]);
        assert_eq!(got, "{b} and 2, {b}", "a value is not read again for placeholders");
        assert_eq!(fill("no placeholders", &[]), "no placeholders");
    }

    #[test]
    #[should_panic(expected = "the template names {c}, which nothing fills")]
    fn fill_refuses_a_placeholder_nothing_fills() {
        fill("{c}", &[("a", "1")]);
    }

    #[test]
    fn compare_tells_new_changed_and_same() {
        let f = File { path: "x".into(), content: "a".into() };
        assert_eq!(compare(&f, None), Change::New);
        assert_eq!(compare(&f, Some("b")), Change::Changed);
        assert_eq!(compare(&f, Some("a")), Change::Same);
    }
}
