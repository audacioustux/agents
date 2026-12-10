//! The daily digest: one short message from the jobs, the meters and the main alarm, so the owner
//! reads one line per project instead of every thread. No Claude writes or reads it.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use crate::job::Job;
use crate::quota::Meter;

/// Everything the digest says, gathered by the caller.
#[derive(Debug, Clone, Default)]
pub struct Inputs<'a> {
    pub date: &'a str,
    pub projects: Vec<&'a str>,
    pub jobs: &'a [Job],
    /// Jobs that moved to `landed` or `failed` since the last digest, by id.
    pub since: &'a [String],
    pub readings: BTreeMap<&'a str, Vec<Meter>>,
    /// Projects whose main alarm is raised, with its message.
    pub alarms: BTreeMap<&'a str, String>,
}

pub fn render(i: &Inputs<'_>) -> String {
    let mut out = String::new();
    // Writing to a String cannot fail.
    let _ = writeln!(out, "Fleet, {}", i.date);
    for &p in &i.projects {
        let mine: Vec<&Job> = i.jobs.iter().filter(|j| j.project == p).collect();
        let count = |pred: &dyn Fn(&Job) -> bool| mine.iter().filter(|j| pred(j)).count();
        let working = count(&|j| j.state.holds_a_thread());
        let review = count(&|j| j.state.name() == "green");
        let train = count(&|j| j.state.name() == "queued");
        let landed: Vec<&str> = mine
            .iter()
            .filter(|j| j.state.name() == "landed" && i.since.contains(&j.id))
            .map(|j| j.id.as_str())
            .collect();
        let failed: Vec<&str> = mine
            .iter()
            .filter(|j| j.state.name() == "failed" && i.since.contains(&j.id))
            .map(|j| j.id.as_str())
            .collect();
        let mut line = format!("{p}: {working} working, {review} for review, {train} in the train");
        if !landed.is_empty() {
            let _ = write!(line, "; landed {}", landed.join(", "));
        }
        if !failed.is_empty() {
            let _ = write!(line, "; RED {}", failed.join(", "));
        }
        if let Some(a) = i.alarms.get(p) {
            let _ = write!(line, "; ALARM {a}");
        }
        let _ = writeln!(out, "{line}");
    }
    let quota: Vec<String> = i
        .readings
        .iter()
        .map(|(account, meters)| match meters.iter().max_by(|a, b| a.used.total_cmp(&b.used)) {
            Some(m) => format!("{account} {:.0}% ({})", m.used * 100.0, m.name),
            None => format!("{account} unreadable"),
        })
        .collect();
    if !quota.is_empty() {
        let _ = writeln!(out, "quota: {}", quota.join(", "));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::job::Event;
    use crate::quota::parse_usage;

    #[test]
    fn one_line_per_project_and_one_for_quota() {
        let mut a = Job::new("o127-bdi".into(), "optics".into(), 127);
        for e in [Event::Dispatch, Event::Started, Event::PrOpened, Event::CheckPassed, Event::Approved, Event::Landed]
        {
            a.apply(&e, 3, 0).expect("allowed");
        }
        let mut b = Job::new("o128-words".into(), "optics".into(), 128);
        b.apply(&Event::Dispatch, 3, 0).expect("allowed");
        let jobs = [a, b];
        let since = ["o127-bdi".to_owned()];
        let i = Inputs {
            date: "11 Dec",
            projects: vec!["optics", "cortex"],
            jobs: &jobs,
            since: &since,
            readings: BTreeMap::from([(
                "f6",
                parse_usage("Current session: 12% used\nCurrent week (all models): 40% used"),
            )]),
            alarms: BTreeMap::new(),
        };
        assert_eq!(
            render(&i),
            "Fleet, 11 Dec\n\
             optics: 1 working, 0 for review, 0 in the train; landed o127-bdi\n\
             cortex: 0 working, 0 for review, 0 in the train\n\
             quota: f6 40% (seven_day)\n"
        );
    }
}
