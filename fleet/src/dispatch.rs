//! Which manager project takes the next job, or why none may yet: the project's cap, any shared
//! cap, and how each account stands against its pace. Pure: readings and jobs come in, a decision
//! goes out.

use std::collections::BTreeMap;

use crate::config::{Config, Seat};
use crate::job::Job;
use crate::quota::{self, Meter, Role, Standing};

/// Dispatch's answer.
#[derive(Debug, Clone, PartialEq)]
pub enum Decision<'a> {
    Go { seat: &'a Seat, model: Option<&'a str>, standing: Standing, pick: Pick },
    Wait { reasons: Vec<String> },
}

/// Why the seat in a [`Decision::Go`] was chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    /// The account already holding the issue's context, close enough to the best to stay on.
    Kept,
    /// The account furthest under its pace.
    OnPace,
    /// Every account is past its pace: the one with the most room under its hard line.
    MostRoom,
}

/// Decide where `job` goes. `jobs` is every job Fleet knows (other projects' count against shared
/// caps, and an earlier job on the same issue names the account with its context); `readings`
/// holds each account's meters, read at `now`.
pub fn decide<'a>(
    config: &'a Config,
    job: &Job,
    jobs: &[Job],
    readings: &BTreeMap<String, Vec<Meter>>,
    now: i64,
) -> Decision<'a> {
    let Some(p) = config.project(&job.project) else {
        return Decision::Wait {
            reasons: vec![format!("{} is not an enabled project", job.project)],
        };
    };
    let holding = |name: &str| {
        u32::try_from(jobs.iter().filter(|j| j.project == name && j.state.holds_a_thread()).count())
            .unwrap_or(u32::MAX)
    };
    let mut reasons = Vec::new();
    let here = holding(p.name);
    if here >= p.cap {
        reasons.push(format!("{} has {here} threads, its cap", p.name));
    }
    for g in config.cap_groups.iter().filter(|g| g.projects.iter().any(|n| n == p.name)) {
        let together: u32 = g.projects.iter().map(|n| holding(n)).sum();
        if together >= g.max {
            reasons.push(format!(
                "{} have {together} threads together, their cap",
                g.projects.join(" and ")
            ));
        }
    }
    if !reasons.is_empty() {
        return Decision::Wait { reasons };
    }

    let model = job.kind.as_deref().and_then(|k| p.project.models.get(k)).map(String::as_str);
    let leads = config.lead_accounts();
    let mut candidates = Vec::new();
    for seat in p.managers {
        let role = Role::Manager { on_lead_account: leads.contains(seat.account.as_str()) };
        let meters = readings.get(&seat.account).map_or(&[][..], Vec::as_slice);
        match quota::assess(meters, &config.quota, role, model, now) {
            Ok(standing) => candidates.push((seat, standing)),
            Err(why) => reasons.push(format!("{}: {why}", seat.account)),
        }
    }
    let any_on_pace = candidates.iter().any(|(_, s)| s.on_pace());
    let score = |s: &Standing| if any_on_pace { s.headroom } else { s.room };
    let Some(&(seat, standing)) =
        candidates.iter().max_by(|a, b| score(&a.1).total_cmp(&score(&b.1)))
    else {
        return Decision::Wait { reasons };
    };
    let kept = context_account(job, jobs).and_then(|account| {
        candidates.iter().find(|(s, theirs)| {
            s.account == account
                && theirs.on_pace() == any_on_pace
                && score(&standing) - score(theirs) <= config.quota.switch_margin
        })
    });
    match kept {
        Some(&(seat, standing)) => Decision::Go { seat, model, standing, pick: Pick::Kept },
        None => Decision::Go {
            seat,
            model,
            standing,
            pick: if any_on_pace { Pick::OnPace } else { Pick::MostRoom },
        },
    }
}

/// The account holding `job`'s context: its own, once dispatched, or else that of the latest
/// other job on the same issue.
fn context_account<'j>(job: &'j Job, jobs: &'j [Job]) -> Option<&'j str> {
    job.account.as_deref().or_else(|| {
        jobs.iter()
            .filter(|j| j.id != job.id && j.project == job.project && j.issue == job.issue)
            .filter_map(|j| Some((j.log.last()?.0, j.account.as_deref()?)))
            .max_by_key(|&(at, _)| at)
            .map(|(_, account)| account)
    })
}

#[cfg(test)]
mod tests {
    use jiff::tz::TimeZone;

    use super::*;
    use crate::job::{Event, Job};
    use crate::quota::parse_usage;

    fn config() -> Config {
        Config::parse(
            r#"
            skills_pin = "abc"
            [accounts]
            f6 = { dir = "~/.claude.6b08c1f6" }
            f9 = { dir = "~/.claude.6b08c1f9" }
            fa = { dir = "~/.claude.6b08c1fa" }
            [projects.optics]
            repo = "nobinalo/Optics"
            local = "/w/Optics"
            cap = 2
            lead = { account = "f9", project = "chan_o9" }
            managers = [{ account = "f6", project = "chan_o6" }, { account = "f9", project = "chan_o9m" }]
            peers = ["cortex"]
            models = { routine = "claude-sonnet-5-5" }
            [projects.cortex]
            repo = "nobinalo/Cortex"
            local = "/w/Cortex"
            cap = 2
            lead = { account = "fa", project = "chan_ca" }
            managers = [{ account = "f6", project = "chan_c6" }]
            peers = ["optics"]
            [[cap_groups]]
            projects = ["optics", "cortex"]
            max = 3
            "#,
        )
        .expect("parses")
    }

    /// 2026-12-11T12:00:00Z, a Friday.
    const NOW: i64 = 1_796_990_400;

    /// A week four days in.
    const MID: Option<&str> = Some("Dec 14 at 12pm");

    /// An account's meters: the session and week `used`, the week resetting `resets` if given.
    fn reading(session: u32, week: u32, resets: Option<&str>) -> Vec<Meter> {
        let resets = resets.map(|r| format!(" · resets {r} (UTC)")).unwrap_or_default();
        parse_usage(
            &format!(
                "Current session: {session}% used\nCurrent week (all models): {week}% used{resets}\n"
            ),
            NOW,
            &TimeZone::UTC,
        )
    }

    fn readings(f6: Vec<Meter>, f9: Vec<Meter>) -> BTreeMap<String, Vec<Meter>> {
        BTreeMap::from([("f6".to_owned(), f6), ("f9".to_owned(), f9)])
    }

    fn job(kind: Option<&str>) -> Job {
        let mut j = Job::new("o7-thing".into(), "optics".into(), 7);
        j.kind = kind.map(str::to_owned);
        j
    }

    /// A finished earlier job on issue 7 that ran on `account`.
    fn earlier(account: &str) -> Job {
        let mut j = Job::new("o7-before".into(), "optics".into(), 7);
        j.account = Some(account.into());
        j.log.push((NOW - 3_600, "merged".into()));
        j
    }

    fn working(project: &str, n: usize) -> Vec<Job> {
        (0..n)
            .map(|i| {
                let mut j = Job::new(format!("{project}{i}"), project.into(), 1);
                j.apply(&Event::Dispatch, 3, 0).expect("allowed");
                j
            })
            .collect()
    }

    fn go(d: Decision<'_>) -> (&str, Option<&str>, Pick) {
        match d {
            Decision::Go { seat, model, pick, .. } => (seat.account.as_str(), model, pick),
            Decision::Wait { reasons } => panic!("waits: {reasons:?}"),
        }
    }

    #[test]
    fn the_account_furthest_under_its_pace_takes_it() {
        let c = config();
        let r = readings(reading(70, 40, MID), reading(10, 20, MID));
        let (account, model, pick) = go(decide(&c, &job(Some("routine")), &[], &r, NOW));
        assert_eq!(account, "f9", "f9 leads, but at 20% it is further under its 75% line");
        assert_eq!(model, Some("claude-sonnet-5-5"));
        assert_eq!(pick, Pick::OnPace);
    }

    #[test]
    fn pace_outranks_raw_room() {
        let c = config();
        // f6 has used 40% one day into its week: over pace, though it has the most room. f9 has
        // used 50% with a day to go: under pace.
        let r = readings(
            reading(10, 40, Some("Dec 17 at 12pm")),
            reading(10, 50, Some("Dec 12 at 12pm")),
        );
        assert_eq!(go(decide(&c, &job(None), &[], &r, NOW)), ("f9", None, Pick::OnPace));
    }

    #[test]
    fn when_every_account_is_over_pace_the_most_room_takes_it() {
        let c = config();
        let r = readings(
            reading(10, 40, Some("Dec 17 at 12pm")),
            reading(10, 30, Some("Dec 17 at 12pm")),
        );
        assert_eq!(go(decide(&c, &job(None), &[], &r, NOW)), ("f6", None, Pick::MostRoom));
    }

    #[test]
    fn the_lead_reserve_turns_a_lead_account_away() {
        let c = config();
        let r = readings(reading(80, 85, MID), reading(10, 75, MID));
        let (account, ..) = go(decide(&c, &job(None), &[], &r, NOW));
        assert_eq!(account, "f6", "f9 is past its 75% manager line");
    }

    #[test]
    fn an_issue_stays_with_the_account_holding_its_context_unless_another_is_clearly_better() {
        let c = config();
        let before = [earlier("f9")];
        // Four days in, f6 has 24 points of headroom and f9 23: inside the margin, so f9 keeps it.
        let near = readings(reading(10, 40, MID), reading(10, 30, MID));
        assert_eq!(go(decide(&c, &job(None), &before, &near, NOW)), ("f9", None, Pick::Kept));
        // f9 at 50% has 3: 21 points behind, so the issue moves.
        let far = readings(reading(10, 40, MID), reading(10, 50, MID));
        assert_eq!(go(decide(&c, &job(None), &before, &far, NOW)), ("f6", None, Pick::OnPace));
        // Over its pace while f6 is under it, f9 gives it up whatever the margin.
        let over = readings(
            reading(10, 20, Some("Dec 17 at 12pm")),
            reading(10, 25, Some("Dec 17 at 12pm")),
        );
        let (account, _, pick) = go(decide(&c, &job(None), &before, &over, NOW));
        assert_eq!((account, pick), ("f6", Pick::OnPace));
    }

    #[test]
    fn the_latest_job_on_the_issue_names_the_account_with_its_context() {
        let c = config();
        let mut older = earlier("f6");
        older.id = "o7-first".into();
        older.log[0].0 = NOW - 7_200;
        let before = [older, earlier("f9")];
        let r = readings(reading(10, 40, MID), reading(10, 30, MID));
        assert_eq!(go(decide(&c, &job(None), &before, &r, NOW)), ("f9", None, Pick::Kept));
    }

    #[test]
    fn caps_hold_alone_and_together() {
        let c = config();
        let r = BTreeMap::from([("f6".to_owned(), reading(0, 0, None))]);
        let Decision::Wait { reasons } = decide(&c, &job(None), &working("optics", 2), &r, NOW)
        else {
            panic!("over its own cap")
        };
        assert_eq!(reasons, ["optics has 2 threads, its cap"]);
        let mut jobs = working("optics", 1);
        jobs.extend(working("cortex", 2));
        let Decision::Wait { reasons } = decide(&c, &job(None), &jobs, &r, NOW) else {
            panic!("over the shared cap")
        };
        assert_eq!(reasons, ["optics and cortex have 3 threads together, their cap"]);
    }

    #[test]
    fn no_room_anywhere_says_why_for_each_account() {
        let c = config();
        let r = BTreeMap::from([("f6".to_owned(), reading(96, 10, None))]);
        let Decision::Wait { reasons } = decide(&c, &job(None), &[], &r, NOW) else {
            panic!("no room")
        };
        assert_eq!(reasons.len(), 2);
        assert!(reasons[0].starts_with("f6: five_hour at 96%"), "{reasons:?}");
        assert!(reasons[1].starts_with("f9: usage unreadable"), "{reasons:?}");
    }
}
