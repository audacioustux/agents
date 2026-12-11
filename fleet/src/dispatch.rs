//! Which manager project takes the next job, or why none may yet: the project's cap, any shared
//! cap, and each account's room. Pure: readings and jobs come in, a decision goes out.

use std::collections::BTreeMap;

use crate::config::{Config, Seat};
use crate::job::Job;
use crate::quota::{self, Meter, Role};

/// Dispatch's answer.
#[derive(Debug, Clone, PartialEq)]
pub enum Decision<'a> {
    Go { seat: &'a Seat, model: Option<&'a str>, room: f64 },
    Wait { reasons: Vec<String> },
}

/// Decide for a job of `kind` on `project`. `jobs` is every job Fleet knows (other projects'
/// count against shared caps); `readings` holds each account's meters.
pub fn decide<'a>(
    config: &'a Config,
    project: &str,
    kind: Option<&str>,
    jobs: &[Job],
    readings: &BTreeMap<String, Vec<Meter>>,
) -> Decision<'a> {
    let Some(p) = config.project(project) else {
        return Decision::Wait { reasons: vec![format!("{project} is not an enabled project")] };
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

    let model = kind.and_then(|k| p.project.models.get(k)).map(String::as_str);
    let leads = config.lead_accounts();
    let mut best: Option<(&Seat, f64)> = None;
    for seat in p.managers {
        let role = Role::Manager { on_lead_account: leads.contains(seat.account.as_str()) };
        let meters = readings.get(&seat.account).map_or(&[][..], Vec::as_slice);
        match quota::room(meters, &config.quota, role, model) {
            Ok(room) if best.is_none_or(|(_, r)| room > r) => best = Some((seat, room)),
            Ok(_) => {},
            Err(why) => reasons.push(format!("{}: {why}", seat.account)),
        }
    }
    match best {
        Some((seat, room)) => Decision::Go { seat, model, room },
        None => Decision::Wait { reasons },
    }
}

#[cfg(test)]
mod tests {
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

    fn reading(session: u32, week: u32) -> Vec<Meter> {
        parse_usage(&format!(
            "Current session: {session}% used\nCurrent week (all models): {week}% used\n"
        ))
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

    #[test]
    fn the_account_with_most_room_takes_it() {
        let c = config();
        let readings = BTreeMap::from([
            ("f6".to_owned(), reading(70, 40)),
            ("f9".to_owned(), reading(10, 20)),
        ]);
        match decide(&c, "optics", Some("routine"), &[], &readings) {
            Decision::Go { seat, model, .. } => {
                assert_eq!(
                    seat.account, "f9",
                    "f9 leads, but at 20% it still has more room under 70%"
                );
                assert_eq!(model, Some("claude-sonnet-5-5"));
            },
            other @ Decision::Wait { .. } => panic!("{other:?}"),
        }
    }

    #[test]
    fn the_lead_reserve_turns_a_lead_account_away() {
        let c = config();
        let readings = BTreeMap::from([
            ("f6".to_owned(), reading(80, 85)),
            ("f9".to_owned(), reading(10, 75)),
        ]);
        match decide(&c, "optics", None, &[], &readings) {
            Decision::Go { seat, .. } => {
                assert_eq!(seat.account, "f6", "f9 is past its 70% manager line");
            },
            other @ Decision::Wait { .. } => panic!("{other:?}"),
        }
    }

    #[test]
    fn caps_hold_alone_and_together() {
        let c = config();
        let readings = BTreeMap::from([("f6".to_owned(), reading(0, 0))]);
        let Decision::Wait { reasons } =
            decide(&c, "optics", None, &working("optics", 2), &readings)
        else {
            panic!("over its own cap")
        };
        assert_eq!(reasons, ["optics has 2 threads, its cap"]);
        let mut jobs = working("optics", 1);
        jobs.extend(working("cortex", 2));
        let Decision::Wait { reasons } = decide(&c, "optics", None, &jobs, &readings) else {
            panic!("over the shared cap")
        };
        assert_eq!(reasons, ["optics and cortex have 3 threads together, their cap"]);
    }

    #[test]
    fn no_room_anywhere_says_why_for_each_account() {
        let c = config();
        let readings = BTreeMap::from([("f6".to_owned(), reading(95, 10))]);
        let Decision::Wait { reasons } = decide(&c, "optics", None, &[], &readings) else {
            panic!("no room")
        };
        assert_eq!(reasons.len(), 2);
        assert!(reasons[0].starts_with("f6: five_hour at 95%"), "{reasons:?}");
        assert!(reasons[1].starts_with("f9: usage unreadable"), "{reasons:?}");
    }
}
