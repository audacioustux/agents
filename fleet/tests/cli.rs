//! The binary end to end, through the same argv, files and child processes a person's shell gives
//! it: a temporary HOME holding the config, the state folder, a fake `claude` that prints a
//! `/usage` reading, and a local git remote for the main alarm.

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use tempfile::TempDir;

const USAGE: &str = "Current session: 10% used\nCurrent week (all models): 20% used\n";

struct Laptop {
    home: TempDir,
}

impl Laptop {
    fn new() -> Self {
        let home = tempfile::tempdir().expect("tempdir");
        let h = home.path();
        for account in ["f6", "f9"] {
            let dir = h.join(format!(".claude.{account}"));
            fs::create_dir_all(&dir).expect("account dir");
            fs::write(dir.join(".credentials.json"), "{}").expect("signed in");
        }
        let claude = h.join("bin/claude");
        fs::create_dir_all(claude.parent().expect("bin")).expect("bin dir");
        fs::write(&claude, format!("#!/bin/sh\ncat <<'EOF'\n{USAGE}EOF\n")).expect("claude");
        fs::set_permissions(&claude, fs::Permissions::from_mode(0o755)).expect("chmod");

        let origin = h.join("origin");
        git(&origin, &["init", "-q", "-b", "main", origin.to_str().expect("utf-8")]);
        commit(&origin, "one");
        let local = h.join("local");
        git(h, &["init", "-q", local.to_str().expect("utf-8")]);
        git(&local, &["remote", "add", "origin", origin.to_str().expect("utf-8")]);

        let config = format!(
            r#"
            skills_pin = "abc123"
            claude = "{claude}"
            [alarm]
            command = ["sh", "-c", "echo \"$0\" >> {alarms}"]
            [accounts]
            f6 = {{ dir = "~/.claude.f6" }}
            f9 = {{ dir = "~/.claude.f9" }}
            [projects.optics]
            repo = "nobinalo/Optics"
            local = "~/local"
            cap = 2
            lead = {{ account = "f9", project = "chan_o9" }}
            managers = [{{ account = "f6", project = "chan_o6" }}, {{ account = "f9", project = "chan_o9m" }}]
            models = {{ routine = "claude-sonnet-5-5" }}
            "#,
            claude = claude.display(),
            alarms = h.join("alarms.txt").display(),
        );
        fs::create_dir_all(h.join("fleet")).expect("fleet dir");
        fs::write(h.join("fleet/fleet.toml"), config).expect("config");
        Self { home }
    }

    fn path(&self, rel: &str) -> PathBuf {
        self.home.path().join(rel)
    }

    fn fleet(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_fleet"))
            .args(args)
            .env("HOME", self.home.path())
            .output()
            .expect("fleet runs")
    }

    /// Run fleet and return its stdout, asserting it exited with `code`.
    fn ok(&self, args: &[&str], code: i32) -> String {
        let out = self.fleet(args);
        assert_eq!(
            out.status.code(),
            Some(code),
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).expect("utf-8")
    }

    fn main_tip(&self) -> String {
        let out = Command::new("git")
            .args(["-C"])
            .arg(self.path("origin"))
            .args(["rev-parse", "main"])
            .output();
        String::from_utf8(out.expect("git").stdout).expect("utf-8").trim().to_owned()
    }
}

fn git(dir: &Path, args: &[&str]) {
    fs::create_dir_all(dir).expect("dir");
    let status = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"])
        .args(args)
        .status()
        .expect("git runs");
    assert!(status.success(), "git {args:?}");
}

fn commit(repo: &Path, message: &str) {
    git(repo, &["commit", "-q", "--allow-empty", "-m", message]);
}

#[test]
fn check_passes_a_clean_config_and_lists_every_problem() {
    let l = Laptop::new();
    assert_eq!(l.ok(&["check"], 0), "ok: 2 accounts, 1 enabled projects\n");

    fs::write(l.path("bad.toml"), "skills_pin = \"<x>\"\n[accounts]\n[projects]\n")
        .expect("bad config");
    let bad = l.path("bad.toml");
    let out = l.ok(&["--config", bad.to_str().expect("utf-8"), "check"], 1);
    assert_eq!(out, "skills_pin: must name an agents commit\naccounts: lists no account\n");
    let refused = l.fleet(&["--config", bad.to_str().expect("utf-8"), "status"]);
    assert_eq!(refused.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&refused.stderr)
            .contains("the config has problems; `fleet check` lists them")
    );
}

#[test]
fn a_job_runs_its_course_through_dispatch_review_and_the_digest() {
    let l = Laptop::new();
    assert_eq!(
        l.ok(
            &["job", "new", "o1-x", "--project", "optics", "--issue", "1", "--kind", "routine"],
            0
        ),
        "o1-x: planned\n"
    );
    let again = l.fleet(&["job", "new", "o1-x", "--project", "optics", "--issue", "1"]);
    assert_eq!(again.status.code(), Some(1));
    assert_eq!(String::from_utf8_lossy(&again.stderr), "fleet: job o1-x exists\n");

    let refused = l.fleet(&["job", "move", "o1-x", "dispatch"]);
    assert_eq!(refused.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&refused.stderr).contains("fleet dispatch o1-x --record"));
    assert!(!l.fleet(&["job", "move", "o1-x", "nonsense"]).status.success());
    assert!(!l.fleet(&["job", "move", "o1-x", "landed"]).status.success(), "out of order");

    assert_eq!(
        l.ok(&["dispatch", "o1-x", "--record"], 0),
        "o1-x: f6 project chan_o6, every account is over its pace; most room: 10 points over \
         pace, 75% room, model claude-sonnet-5-5\n",
        "the fake /usage prints no reset, so each week is paced as just begun and both accounts \
         are over; f9 leads, so its manager line is 75% and f6 has the most room"
    );
    assert_eq!(
        l.ok(&["quota"], 0),
        "f6: five_hour 10%, seven_day 20% (reset unreadable: paced as just begun)\n\
         f9: five_hour 10%, seven_day 20% (reset unreadable: paced as just begun)\n"
    );
    assert_eq!(l.ok(&["job", "move", "o1-x", "started"], 0), "o1-x: working\n");
    assert_eq!(l.ok(&["job", "move", "o1-x", "pr-opened", "--pr", "12"], 0), "o1-x: pr_open\n");
    assert_eq!(l.ok(&["job", "move", "o1-x", "check-failed"], 0), "o1-x: check red (round 1)\n");
    assert_eq!(
        l.ok(&["status"], 0),
        "optics (nobinalo/Optics): 1 of 2 threads\n  o1-x #1: check red (round 1) PR #12 on f6\n\
         f6: fullest seven_day at 20%\nf9: fullest seven_day at 20%\n"
    );
    assert_eq!(l.ok(&["job", "list"], 0), "o1-x optics #1: check red (round 1)\n");

    let review = [
        "review",
        "o1-x",
        "--paths",
        "src/a.rs,src/b.rs",
        "--lines",
        "10",
        "--fail-first",
        "--green",
    ];
    assert_eq!(
        l.ok(&review, 0),
        "o1-x: Small tier\nsend back: the diff reaches files the brief did not name\n"
    );
    let passed =
        [&review[..], &["--in-scope", "--reviewed-by", "strong", "--verdict", "pass"]].concat();
    assert_eq!(l.ok(&passed, 0), "o1-x: Small tier\nto the lead\n");
    assert_eq!(l.ok(&["promote", "kind:routine"], 0), "");
    assert_eq!(l.ok(&["promote", "kind:routine"], 0), "", "promoting twice keeps one entry");
    assert_eq!(
        fs::read_to_string(l.path("fleet/state/review/promoted")).expect("promoted"),
        "kind:routine\n"
    );
    assert_eq!(
        l.ok(&[&review[..], &["--in-scope"]].concat(), 0),
        "o1-x: Strong tier (job kind routine was promoted by a spot check)\nstrong review: the diff needs the strong tier\n"
    );
    assert!(!l.fleet(&[&passed[..], &["--verdict", "maybe"]].concat()).status.success());
    assert!(
        !l.fleet(&["review", "o1-x", "--lines", "1", "--reviewed-by", "medium"]).status.success()
    );

    for e in ["check-passed", "approved", "landed"] {
        l.ok(&["job", "move", "o1-x", e], 0);
    }
    let digest = l.ok(&["digest"], 0);
    let (date, rest) = digest.split_once('\n').expect("a date line");
    assert!(date.starts_with("Fleet, 20") && date.len() == "Fleet, 2026-12-11".len(), "{date}");
    assert_eq!(
        rest,
        "optics: 0 working, 0 for review, 0 in the train; landed o1-x\nquota: f6 20% (seven_day), f9 20% (seven_day)\n"
    );
    assert!(!l.ok(&["digest"], 0).contains("landed"), "a landed job is named once");
}

#[test]
fn the_main_alarm_rings_once_per_foreign_tip() {
    let l = Laptop::new();
    assert!(!l.fleet(&["gated", "nowhere", "abc"]).status.success());
    let tip = l.main_tip();
    let unwatched = l.fleet(&["watch-main"]);
    assert_eq!(unwatched.status.code(), Some(0), "nothing gated yet is no alarm");
    assert_eq!(unwatched.stdout, b"");
    assert!(
        String::from_utf8_lossy(&unwatched.stderr).contains(&format!("fleet gated optics {tip}"))
    );
    assert!(!l.path("alarms.txt").exists(), "the alarm did not ring");
    assert_eq!(l.ok(&["gated", "optics", &tip], 0), "");
    assert_eq!(l.ok(&["watch-main"], 0), "", "main is where the train left it");

    commit(&l.path("origin"), "two");
    let foreign = l.main_tip();
    let want = format!(
        "optics: main is at {}, which the train did not ship (the train gated {}); the lead reverts it\n",
        &foreign[..12],
        &tip[..12]
    );
    assert_eq!(l.ok(&["watch-main"], 2), want);
    assert_eq!(fs::read_to_string(l.path("alarms.txt")).expect("the alarm ran"), want);
    assert_eq!(l.ok(&["watch-main"], 0), "", "the same tip is not raised twice");
    let digest = l.ok(&["digest"], 0);
    assert!(digest.contains(&format!("; ALARM main at {}\n", &foreign[..12])), "{digest}");
}

#[test]
fn setup_writes_what_changed_and_doctor_checks_it() {
    let l = Laptop::new();
    let out = l.path("out");
    let out_arg = out.to_str().expect("utf-8");
    let dry = l.ok(&["setup", "--out", out_arg, "--dry-run"], 0);
    assert_eq!(dry.lines().count(), 4, "{dry}");
    assert!(dry.lines().all(|line| line.starts_with("new      ")), "{dry}");
    assert!(!out.exists(), "a dry run writes nothing");

    let wrote = l.ok(&["setup", "--out", out_arg], 0);
    assert!(wrote.ends_with("`systemctl --user enable --now` it\n"), "{wrote}");
    let unit =
        fs::read_to_string(out.join("systemd/fleet-bridge-optics-f6.service")).expect("unit");
    assert!(unit.starts_with("# Written by fleet setup"), "{unit}");
    let again = l.ok(&["setup", "--out", out_arg, "--dry-run"], 0);
    assert!(again.lines().all(|line| line.starts_with("same     ")), "{again}");

    let doctor = l.fleet(&["doctor"]);
    let text = String::from_utf8(doctor.stdout).expect("utf-8");
    for want in [
        "ok   account f6 signed in at",
        "ok   account f9's /usage reads its meters",
        "ok   optics checkout at",
        "ok   state folder",
        "FAIL unit fleet-bridge-optics-f6.service installed and current",
    ] {
        assert!(text.contains(want), "missing {want:?} in {text}");
    }
    assert_eq!(doctor.status.code(), Some(1), "the units are not installed");
}
