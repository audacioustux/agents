//! The daily digest: one short message from the jobs, the meters and the main alarm, so the owner
//! reads one line per project instead of every thread. No Claude writes or reads it.

use std::collections::BTreeMap;
use std::fmt;

use crate::job::{Job, State};
use crate::quota::{Meter, fullest};

/// Everything the digest says, gathered by the caller. Its `Display` is the message.
#[derive(Debug, Clone)]
pub struct Digest<'a> {
    pub date: &'a str,
    pub projects: Vec<&'a str>,
    pub jobs: &'a [Job],
    /// Jobs that moved to `landed` or `failed` since the last digest, by id.
    pub since: &'a [String],
    pub readings: &'a BTreeMap<String, Vec<Meter>>,
    /// Projects whose main alarm is raised, with its message.
    pub alarms: BTreeMap<&'a str, String>,
}

impl fmt::Display for Digest<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "Fleet, {}", self.date)?;
        for &project in &self.projects {
            self.project_line(f, project)?;
        }
        let quota: Vec<String> = self
            .readings
            .iter()
            .map(|(account, meters)| match fullest(meters) {
                Some(m) => format!("{account} {:.0}% ({})", m.used * 100.0, m.name),
                None => format!("{account} unreadable"),
            })
            .collect();
        if !quota.is_empty() {
            writeln!(f, "quota: {}", quota.join(", "))?;
        }
        Ok(())
    }
}

impl Digest<'_> {
    fn project_line(&self, f: &mut fmt::Formatter<'_>, project: &str) -> fmt::Result {
        let mine = || self.jobs.iter().filter(move |j| j.project == project);
        let working = mine().filter(|j| j.state.holds_a_thread()).count();
        let review = mine().filter(|j| j.state == State::Green).count();
        let train = mine().filter(|j| j.state == State::Queued).count();
        let ended = |wanted: fn(&State) -> bool| -> Vec<&str> {
            mine()
                .filter(|j| wanted(&j.state) && self.since.contains(&j.id))
                .map(|j| j.id.as_str())
                .collect()
        };
        let landed = ended(|s| *s == State::Landed);
        let failed = ended(|s| matches!(s, State::Failed { .. }));

        write!(f, "{project}: {working} working, {review} for review, {train} in the train")?;
        if !landed.is_empty() {
            write!(f, "; landed {}", landed.join(", "))?;
        }
        if !failed.is_empty() {
            write!(f, "; RED {}", failed.join(", "))?;
        }
        if let Some(alarm) = self.alarms.get(project) {
            write!(f, "; ALARM {alarm}")?;
        }
        writeln!(f)
    }
}

#[cfg(test)]
mod tests {
    use jiff::tz::TimeZone;

    use super::*;
    use crate::job::Event;
    use crate::quota::parse_usage;

    fn moved(id: &str, events: &[Event]) -> Job {
        let mut j = Job::new(id.into(), "optics".into(), 1);
        for e in events {
            j.apply(e, 3, 0).expect("allowed");
        }
        j
    }

    #[test]
    fn one_line_per_project_and_one_for_quota() {
        use Event as E;
        let jobs = [
            moved(
                "o127-bdi",
                &[E::Dispatch, E::Started, E::PrOpened, E::CheckPassed, E::Approved, E::Landed],
            ),
            moved("o128-words", &[E::Dispatch]),
            moved("o129-red", &[E::Fail("stalled".into())]),
            moved("o130-old", &[E::Fail("stalled".into())]),
            moved("o131-review", &[E::Dispatch, E::PrOpened, E::CheckPassed]),
        ];
        let since = ["o127-bdi".to_owned(), "o129-red".to_owned()];
        let readings = BTreeMap::from([
            (
                "f6".to_owned(),
                parse_usage(
                    "Current session: 12% used\nCurrent week (all models): 40% used",
                    0,
                    &TimeZone::UTC,
                ),
            ),
            ("f9".to_owned(), Vec::new()),
        ]);
        let digest = Digest {
            date: "11 Dec",
            projects: vec!["optics", "cortex"],
            jobs: &jobs,
            since: &since,
            readings: &readings,
            alarms: BTreeMap::from([("cortex", "main at 0b68d6274b55".to_owned())]),
        };
        assert_eq!(
            digest.to_string(),
            "Fleet, 11 Dec\n\
             optics: 1 working, 1 for review, 0 in the train; landed o127-bdi; RED o129-red\n\
             cortex: 0 working, 0 for review, 0 in the train; ALARM main at 0b68d6274b55\n\
             quota: f6 40% (seven_day), f9 unreadable\n"
        );
    }

    #[test]
    fn no_readings_no_quota_line() {
        let digest = Digest {
            date: "d",
            projects: Vec::new(),
            jobs: &[],
            since: &[],
            readings: &BTreeMap::new(),
            alarms: BTreeMap::new(),
        };
        assert_eq!(digest.to_string(), "Fleet, d\n");
    }
}
