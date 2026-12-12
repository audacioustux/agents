//! `fleet.toml`: accounts, projects, caps and the skills pin, and the checks a config must pass
//! before anything acts on it. Pure: reading the file is the caller's job.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Path, PathBuf};

use serde::Deserialize;

/// The whole of `fleet.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// The agents commit whose skills every thread uses.
    pub skills_pin: String,
    /// Where dispatch, train and gate state live on the laptop.
    #[serde(default = "default_state_dir")]
    pub state_dir: String,
    /// The Claude Code program the bridges and the quota read run.
    #[serde(default = "default_claude")]
    pub claude: String,
    #[serde(default)]
    pub quota: QuotaPolicy,
    #[serde(default)]
    pub alarm: Alarm,
    #[serde(default)]
    pub review: crate::review::Policy,
    pub accounts: BTreeMap<String, Account>,
    pub projects: BTreeMap<String, Project>,
    #[serde(default)]
    pub cap_groups: Vec<CapGroup>,
}

fn default_state_dir() -> String {
    "~/fleet/state".to_owned()
}

fn default_claude() -> String {
    "claude".to_owned()
}

/// How accounts share out new threads: each spreads its week over the days, the one furthest
/// under its pace takes the next job, and a hard line stops any account outright.
#[derive(Debug, Clone, Copy, Deserialize, PartialEq)]
#[serde(deny_unknown_fields, default)]
pub struct QuotaPolicy {
    /// The backstop: no new thread once any meter that governs the job is at or past this share.
    pub stop_at: f64,
    /// On a lead's account, manager work stops this much earlier, so the lead is never starved.
    pub lead_reserve: f64,
    /// How far ahead of an even spread of its week an account may run and still count as on pace.
    pub pace_slack: f64,
    /// How much more headroom another account needs before a job leaves the account that already
    /// has its issue's context.
    pub switch_margin: f64,
    /// How long a `/usage` reading is reused before it is read again.
    pub cache_secs: u64,
}

impl QuotaPolicy {
    /// Each setting out of its range, with what it must be.
    fn problems(self) -> Vec<(&'static str, &'static str)> {
        let mut out = Vec::new();
        if !(0.0..=1.0).contains(&self.stop_at) || self.stop_at == 0.0 {
            out.push(("quota.stop_at", "must be a share above 0 and at most 1"));
        }
        if !(0.0..self.stop_at.max(f64::MIN_POSITIVE)).contains(&self.lead_reserve) {
            out.push(("quota.lead_reserve", "must be at least 0 and below stop_at"));
        }
        for (at, share) in
            [("quota.pace_slack", self.pace_slack), ("quota.switch_margin", self.switch_margin)]
        {
            if !(0.0..=1.0).contains(&share) {
                out.push((at, "must be a share from 0 to 1"));
            }
        }
        out
    }
}

impl Default for QuotaPolicy {
    fn default() -> Self {
        Self {
            stop_at: 0.95,
            lead_reserve: 0.20,
            pace_slack: 0.10,
            switch_margin: 0.15,
            cache_secs: 300,
        }
    }
}

/// What the main alarm runs. The message is appended as the last argument.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Alarm {
    #[serde(default)]
    pub command: Vec<String>,
}

/// One signed-in Claude account.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Account {
    /// Its `CLAUDE_CONFIG_DIR`.
    pub dir: String,
    #[serde(default)]
    #[expect(
        dead_code,
        reason = "a note for people reading the config; nothing branches on the plan yet"
    )]
    pub plan: Option<String>,
}

/// A Claude project on one account.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Seat {
    pub account: String,
    /// The project's id on claude.ai (`chan_...`).
    pub project: String,
}

/// One repo and the projects that work on it.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    #[serde(default = "yes")]
    pub enabled: bool,
    /// `owner/name` on GitHub.
    pub repo: Option<String>,
    /// The laptop's checkout, for the train and the main alarm.
    pub local: Option<String>,
    /// Threads at once, across all its managers.
    pub cap: Option<u32>,
    pub lead: Option<Seat>,
    #[serde(default)]
    pub managers: Vec<Seat>,
    /// Projects whose leads this one's lead may message.
    #[serde(default)]
    pub peers: Vec<String>,
    /// Paths whose changes get the adversarial review tier.
    #[serde(default)]
    pub risky_paths: Vec<String>,
    /// Model per job kind (`routine`, `design`, ...); a kind not listed uses the project default.
    #[serde(default)]
    pub models: BTreeMap<String, String>,
}

fn yes() -> bool {
    true
}

/// A cap shared by several projects (Optics and Cortex at most 6 together).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CapGroup {
    pub projects: Vec<String>,
    pub max: u32,
}

/// One thing wrong with a config. Every problem is reported, not only the first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub at: String,
    pub what: String,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.at, self.what)
    }
}

/// An enabled project with every field it needs, as dispatch and setup use it.
#[derive(Debug, Clone, Copy)]
pub struct Active<'a> {
    pub name: &'a str,
    pub repo: &'a str,
    /// The laptop's checkout: the train's, the main alarm's, and where its bridges' threads work.
    pub local: &'a str,
    pub cap: u32,
    pub lead: &'a Seat,
    pub managers: &'a [Seat],
    pub project: &'a Project,
}

impl Config {
    pub fn parse(text: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(text)
    }

    /// Every problem in the config; empty means it may be acted on.
    pub fn problems(&self) -> Vec<Problem> {
        let mut out = Vec::new();
        let mut add = |at: String, what: &str| out.push(Problem { at, what: what.to_owned() });

        if self.skills_pin.trim().is_empty() || self.skills_pin.contains('<') {
            add("skills_pin".into(), "must name an agents commit");
        }
        for (at, what) in self.quota.problems() {
            add(at.into(), what);
        }
        if self.accounts.is_empty() {
            add("accounts".into(), "lists no account");
        }
        for (name, a) in &self.accounts {
            if a.dir.trim().is_empty() {
                add(format!("accounts.{name}.dir"), "is empty");
            }
        }

        let known = |account: &str| self.accounts.contains_key(account);
        for (name, p) in &self.projects {
            let at = |field: &str| format!("projects.{name}.{field}");
            for peer in &p.peers {
                match self.projects.get(peer) {
                    None => add(at("peers"), &format!("names {peer}, which is not a project")),
                    Some(other) if !other.peers.iter().any(|x| x == name) => {
                        add(at("peers"), &format!("names {peer}, which does not name {name} back"));
                    },
                    Some(_) => {},
                }
            }
            if !p.enabled {
                continue;
            }
            let owner_name = |r: &str| r.split('/').filter(|s| !s.is_empty()).count() == 2;
            if p.repo.as_deref().is_none_or(|r| !owner_name(r)) {
                add(at("repo"), "must be owner/name");
            }
            if p.local.is_none() {
                add(
                    at("local"),
                    "is missing: the train and the main alarm need the laptop's checkout",
                );
            }
            if matches!(p.cap, None | Some(0)) {
                add(at("cap"), "must be at least 1");
            }
            match &p.lead {
                None => add(at("lead"), "is missing: every enabled project has one lead"),
                Some(s) if !known(&s.account) => {
                    add(at("lead"), &format!("names account {}, which is not listed", s.account));
                },
                Some(_) => {},
            }
            if p.managers.is_empty() {
                add(at("managers"), "lists none: issue threads need a manager project");
            }
            for m in &p.managers {
                if !known(&m.account) {
                    add(
                        at("managers"),
                        &format!("names account {}, which is not listed", m.account),
                    );
                }
            }
            let mut seen = BTreeSet::new();
            for s in p.lead.iter().chain(&p.managers) {
                if !s.project.starts_with("chan_") {
                    add(
                        at("project ids"),
                        &format!("{} is not a claude.ai project id (chan_...)", s.project),
                    );
                }
                if !seen.insert(&s.project) {
                    add(at("project ids"), &format!("{} is listed twice", s.project));
                }
            }
        }

        for (i, g) in self.cap_groups.iter().enumerate() {
            let at = format!("cap_groups[{i}]");
            if g.projects.len() < 2 {
                add(at.clone(), "groups fewer than two projects");
            }
            if g.max == 0 {
                add(at.clone(), "max must be at least 1");
            }
            for p in &g.projects {
                if !self.projects.contains_key(p) {
                    add(at.clone(), &format!("names {p}, which is not a project"));
                }
            }
        }
        out
    }

    /// The enabled projects, complete. Call after [`Config::problems`] came back empty.
    pub fn active(&self) -> impl Iterator<Item = Active<'_>> {
        self.projects.iter().filter(|(_, p)| p.enabled).filter_map(|(name, p)| {
            Some(Active {
                name,
                repo: p.repo.as_deref()?,
                local: p.local.as_deref()?,
                cap: p.cap?,
                lead: p.lead.as_ref()?,
                managers: &p.managers,
                project: p,
            })
        })
    }

    pub fn project(&self, name: &str) -> Option<Active<'_>> {
        self.active().find(|a| a.name == name)
    }

    /// The accounts that lead some enabled project.
    pub fn lead_accounts(&self) -> BTreeSet<&str> {
        self.active().map(|a| a.lead.account.as_str()).collect()
    }
}

/// `~/x` against `home`; anything else unchanged.
pub fn expand(path: &str, home: &Path) -> PathBuf {
    match path.strip_prefix("~/") {
        Some(rest) => home.join(rest),
        None if path == "~" => home.to_path_buf(),
        None => PathBuf::from(path),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub const EXAMPLE: &str = include_str!("../fleet.example.toml");

    #[test]
    fn the_example_is_clean_but_for_its_placeholders() {
        let c = Config::parse(EXAMPLE).expect("parses");
        let problems: Vec<String> = c.problems().iter().map(ToString::to_string).collect();
        assert!(
            problems.iter().all(|p| p.starts_with("skills_pin") || p.contains("chan_")),
            "{problems:#?}"
        );
        assert_eq!(c.active().count(), 4, "thegrid stays off");
    }

    #[test]
    fn every_problem_is_reported() {
        let c = Config::parse(
            r#"
            skills_pin = "abc123"
            [accounts.f6]
            dir = "~/.claude.6b08c1f6"
            [projects.a]
            repo = "nobinalo"
            cap = 0
            lead = { account = "f1", project = "chan_1" }
            managers = [{ account = "f6", project = "chan_1" }]
            peers = ["b", "c"]
            [projects.b]
            enabled = false
            [[cap_groups]]
            projects = ["a"]
            max = 0
            "#,
        )
        .expect("parses");
        let got: Vec<String> = c.problems().iter().map(ToString::to_string).collect();
        for want in [
            "projects.a.peers: names b, which does not name a back",
            "projects.a.peers: names c, which is not a project",
            "projects.a.repo: must be owner/name",
            "projects.a.local: is missing",
            "projects.a.cap: must be at least 1",
            "projects.a.lead: names account f1, which is not listed",
            "projects.a.project ids: chan_1 is listed twice",
            "cap_groups[0]: groups fewer than two projects",
            "cap_groups[0]: max must be at least 1",
        ] {
            assert!(got.iter().any(|g| g.starts_with(want)), "missing {want:?} in {got:#?}");
        }
    }

    #[test]
    fn unknown_keys_are_refused() {
        let err =
            Config::parse("skills_pin = \"a\"\ncaps = 3\n[accounts]\n[projects]\n").unwrap_err();
        assert!(err.to_string().contains("unknown field"), "{err}");
    }

    #[test]
    fn tilde_expands_against_home() {
        let home = Path::new("/home/dev");
        assert_eq!(expand("~/fleet/state", home), Path::new("/home/dev/fleet/state"));
        assert_eq!(expand("/abs", home), Path::new("/abs"));
    }

    #[test]
    fn each_quota_setting_out_of_range_is_named() {
        let bad = QuotaPolicy {
            stop_at: 0.0,
            lead_reserve: -0.1,
            pace_slack: 1.5,
            switch_margin: -0.1,
            cache_secs: 300,
        };
        let named: Vec<&str> = bad.problems().into_iter().map(|(at, _)| at).collect();
        assert_eq!(
            named,
            ["quota.stop_at", "quota.lead_reserve", "quota.pace_slack", "quota.switch_margin"]
        );
        assert_eq!(QuotaPolicy::default().problems(), []);
    }
}
