//! Who reviews a pull request, and what accepts it. A weak model can be confidently wrong, so no
//! model's verdict accepts anything: evidence does (a fail-first test now passing, a green check, a
//! diff inside the brief's files). A small-model reviewer may only escalate or send back; risky
//! paths, large diffs and invariants always go to the strong tier; and a sample of small-model
//! passes is re-reviewed by the strong tier, whose disagreement promotes that kind of work for good.

use std::fmt;

use clap::ValueEnum;
use serde::Deserialize;
use sha2::{Digest, Sha256};

/// The review policy, from `[review]` in fleet.toml.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields, default)]
pub struct Policy {
    /// A diff over this many changed lines goes to the strong tier.
    pub line_budget: u32,
    /// One small-model pass in this many is re-reviewed by the strong tier.
    pub sample_one_in: u32,
    /// Path prefixes that hold invariants (types, state machines, CI, config): always strong.
    pub invariant_paths: Vec<String>,
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            line_budget: 200,
            sample_one_in: 5,
            invariant_paths: vec![".github/".into(), "fleet.toml".into()],
        }
    }
}

/// The two review tiers above the scripts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Tier {
    Small,
    Strong,
}

impl fmt::Display for Tier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Small => "Small",
            Self::Strong => "Strong",
        })
    }
}

/// What the diff is.
#[derive(Debug, Clone, Copy)]
pub struct Diff<'a> {
    pub paths: &'a [String],
    pub lines: u32,
    pub kind: Option<&'a str>,
}

/// The tier a diff needs, and why when it is strong. `risky` is the project's `risky_paths`;
/// `promoted` holds paths and job kinds a spot check moved up.
pub fn tier(
    diff: &Diff<'_>,
    policy: &Policy,
    risky: &[String],
    promoted: &[String],
) -> (Tier, Option<String>) {
    let hit = |prefixes: &[String]| {
        diff.paths.iter().find(|p| prefixes.iter().any(|x| p.starts_with(x.as_str()))).cloned()
    };
    if diff.lines > policy.line_budget {
        return (
            Tier::Strong,
            Some(format!("{} lines, over the budget of {}", diff.lines, policy.line_budget)),
        );
    }
    if let Some(p) = hit(risky) {
        return (Tier::Strong, Some(format!("{p} is a risky path")));
    }
    if let Some(p) = hit(&policy.invariant_paths) {
        return (Tier::Strong, Some(format!("{p} holds an invariant")));
    }
    if let Some(p) = hit(promoted) {
        return (Tier::Strong, Some(format!("{p} was promoted by a spot check")));
    }
    if let Some(k) = diff.kind.filter(|k| promoted.iter().any(|x| x == &format!("kind:{k}"))) {
        return (Tier::Strong, Some(format!("job kind {k} was promoted by a spot check")));
    }
    (Tier::Small, None)
}

/// What the scripts established about a pull request.
#[derive(Debug, Clone, Copy, Default)]
pub struct Evidence {
    /// A test that failed before the change passes after it.
    pub fail_first: bool,
    pub check_green: bool,
    /// Every changed file is one the brief named.
    pub in_scope: bool,
}

impl Evidence {
    /// What is missing; empty means the evidence holds.
    pub fn missing(self) -> Vec<&'static str> {
        let mut out = Vec::new();
        if !self.fail_first {
            out.push("no test that failed before the change and passes after it");
        }
        if !self.check_green {
            out.push("the check is not green");
        }
        if !self.in_scope {
            out.push("the diff reaches files the brief did not name");
        }
        out
    }
}

/// A reviewer's word. Only the strong tier's `Pass` counts toward approval on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Verdict {
    Pass,
    Escalate,
    SendBack,
}

/// What happens next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Next {
    /// Back to the thread, with the reasons.
    SendBack(Vec<String>),
    /// The strong tier reviews it (first review, escalation, or a spot check).
    StrongReview(String),
    /// Evidence holds and review passed: the lead decides, from one line.
    ToLead,
}

/// Decide the next step. `verdict` is the tier's own review, if it ran; `sampled` says whether this
/// job is in the spot-check sample.
pub fn next(
    evidence: Evidence,
    tier: Tier,
    reviewed_by: Option<Tier>,
    verdict: Option<Verdict>,
    sampled: bool,
) -> Next {
    let missing = evidence.missing();
    if !missing.is_empty() {
        return Next::SendBack(missing.into_iter().map(str::to_owned).collect());
    }
    match (tier, reviewed_by, verdict) {
        (_, _, Some(Verdict::SendBack)) => Next::SendBack(vec!["the reviewer sent it back".into()]),
        (Tier::Small, Some(Tier::Small), Some(Verdict::Pass)) if sampled => {
            Next::StrongReview("in the spot-check sample".into())
        },
        (_, Some(Tier::Strong), Some(Verdict::Pass))
        | (Tier::Small, Some(Tier::Small), Some(Verdict::Pass)) => Next::ToLead,
        (_, Some(Tier::Small), Some(Verdict::Escalate)) => {
            Next::StrongReview("the small reviewer escalated".into())
        },
        (Tier::Strong, _, _) => Next::StrongReview("the diff needs the strong tier".into()),
        (Tier::Small, _, _) => Next::StrongReview("no small review on record".into()),
    }
}

/// Whether `job` is in the one-in-`n` sample. Deterministic, so a rerun asks the same question.
pub fn sampled(job: &str, one_in: u32) -> bool {
    if one_in <= 1 {
        return true;
    }
    let h = Sha256::digest(job.as_bytes());
    u32::from_be_bytes([h[0], h[1], h[2], h[3]]) % one_in == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| (*s).to_owned()).collect()
    }

    fn d(ps: &[String], lines: u32) -> Diff<'_> {
        Diff { paths: ps, lines, kind: Some("routine") }
    }

    const GOOD: Evidence = Evidence { fail_first: true, check_green: true, in_scope: true };

    #[test]
    fn size_risk_invariants_and_promotions_go_strong() {
        let p = Policy::default();
        let risky = paths(&["packages/core/src/model/"]);
        let small = paths(&["packages/svelte/src/content/Composer.svelte"]);
        assert_eq!(tier(&d(&small, 12), &p, &risky, &[]).0, Tier::Small);
        assert_eq!(tier(&d(&small, 500), &p, &risky, &[]).0, Tier::Strong);
        assert_eq!(
            tier(&d(&paths(&["packages/core/src/model/presence.ts"]), 3), &p, &risky, &[]).0,
            Tier::Strong
        );
        assert_eq!(
            tier(&d(&paths(&[".github/workflows/check.yml"]), 3), &p, &risky, &[]).0,
            Tier::Strong
        );
        assert_eq!(
            tier(&d(&small, 3), &p, &risky, &paths(&["packages/svelte/src/content/"])).0,
            Tier::Strong
        );
        assert_eq!(tier(&d(&small, 3), &p, &risky, &paths(&["kind:routine"])).0, Tier::Strong);
    }

    #[test]
    fn no_verdict_accepts_without_evidence() {
        let weak = Evidence { fail_first: false, check_green: true, in_scope: true };
        let got = next(weak, Tier::Strong, Some(Tier::Strong), Some(Verdict::Pass), false);
        assert_eq!(
            got,
            Next::SendBack(vec![
                "no test that failed before the change and passes after it".into()
            ])
        );
    }

    #[test]
    fn a_small_reviewer_cannot_approve_strong_work() {
        assert!(matches!(
            next(GOOD, Tier::Strong, Some(Tier::Small), Some(Verdict::Pass), false),
            Next::StrongReview(_)
        ));
        assert!(matches!(
            next(GOOD, Tier::Small, Some(Tier::Small), Some(Verdict::Escalate), false),
            Next::StrongReview(_)
        ));
        assert_eq!(
            next(GOOD, Tier::Small, Some(Tier::Small), Some(Verdict::Pass), false),
            Next::ToLead
        );
    }

    #[test]
    fn sampled_small_passes_get_a_strong_look() {
        assert!(matches!(
            next(GOOD, Tier::Small, Some(Tier::Small), Some(Verdict::Pass), true),
            Next::StrongReview(_)
        ));
        assert_eq!(
            next(GOOD, Tier::Small, Some(Tier::Strong), Some(Verdict::Pass), true),
            Next::ToLead
        );
    }

    #[test]
    fn the_sample_is_stable_and_near_its_rate() {
        assert_eq!(sampled("o127-bdi", 5), sampled("o127-bdi", 5));
        let hits = (0..1000).filter(|i| sampled(&format!("job{i}"), 5)).count();
        assert!((150..=250).contains(&hits), "{hits} of 1000");
    }
}
