//! One issue's life as an explicit state machine: every state it can be in, every event that
//! moves it, and the moves that are allowed. Anything else is refused, so the state on disk is
//! always one the plan describes.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

/// Where a job stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum State {
    /// On the board with a brief, not yet handed out.
    Planned,
    /// Handed to a manager project's bridge; the thread has not reported in.
    Dispatched,
    /// The thread is working on its branch.
    Working,
    /// A pull request is open and its check has not finished.
    PrOpen,
    /// The check is red; the thread is fixing it. `round` counts red checks so far.
    CheckRed {
        round: u32,
    },
    /// The check is green; the lead's review decides.
    Green,
    /// In the train, waiting for its batch's pool gate.
    Queued,
    /// On main.
    Landed,
    Failed {
        reason: String,
    },
    Cancelled,
}

impl State {
    /// Whether the job holds a thread, and so counts against its project's cap.
    pub fn holds_a_thread(&self) -> bool {
        matches!(self, Self::Dispatched | Self::Working | Self::PrOpen | Self::CheckRed { .. })
    }

    pub fn is_final(&self) -> bool {
        matches!(self, Self::Landed | Self::Failed { .. } | Self::Cancelled)
    }

    fn name(&self) -> &'static str {
        match self {
            Self::Planned => "planned",
            Self::Dispatched => "dispatched",
            Self::Working => "working",
            Self::PrOpen => "pr_open",
            Self::CheckRed { .. } => "check_red",
            Self::Green => "green",
            Self::Queued => "queued",
            Self::Landed => "landed",
            Self::Failed { .. } => "failed",
            Self::Cancelled => "cancelled",
        }
    }
}

impl fmt::Display for State {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CheckRed { round } => write!(f, "check red (round {round})"),
            Self::Failed { reason } => write!(f, "failed: {reason}"),
            other => f.write_str(other.name()),
        }
    }
}

/// What can happen to a job.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Dispatch,
    Started,
    PrOpened,
    CheckFailed,
    CheckPassed,
    /// The lead's review passed it into the train.
    Approved,
    /// The lead's review, or a red train, sent it back to its thread.
    SentBack,
    Landed,
    Fail(String),
    Cancel,
}

impl FromStr for Event {
    type Err = UnknownEvent;

    /// The names the CLI takes (`check-failed`, `fail:<reason>`).
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(match s {
            "dispatch" => Self::Dispatch,
            "started" => Self::Started,
            "pr-opened" => Self::PrOpened,
            "check-failed" => Self::CheckFailed,
            "check-passed" => Self::CheckPassed,
            "approved" => Self::Approved,
            "sent-back" => Self::SentBack,
            "landed" => Self::Landed,
            "cancel" => Self::Cancel,
            other => match other.strip_prefix("fail:") {
                Some(reason) => Self::Fail(reason.trim().to_owned()),
                None => return Err(UnknownEvent(other.to_owned())),
            },
        })
    }
}

/// A word that names no event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownEvent(String);

impl fmt::Display for UnknownEvent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} is not an event", self.0)
    }
}

impl std::error::Error for UnknownEvent {}

/// A move the machine does not allow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused {
    pub from: State,
    pub event: Event,
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?} is not allowed from {}", self.event, self.from)
    }
}

impl std::error::Error for Refused {}

/// The next state, or a refusal. `max_rounds` is how many red checks a thread gets before the
/// job fails and comes back to the lead.
pub fn next(from: &State, event: &Event, max_rounds: u32) -> Result<State, Refused> {
    use Event as E;
    use State as S;
    let red = |round: u32| {
        if round >= max_rounds {
            S::Failed { reason: format!("check red {round} times") }
        } else {
            S::CheckRed { round }
        }
    };
    Ok(match (from, event) {
        (s, _) if s.is_final() => return Err(Refused { from: from.clone(), event: event.clone() }),
        (_, E::Fail(reason)) => S::Failed { reason: reason.clone() },
        (_, E::Cancel) => S::Cancelled,
        (S::Planned, E::Dispatch) => S::Dispatched,
        (S::Dispatched, E::Started) | (S::Green | S::Queued, E::SentBack) => S::Working,
        (S::Working | S::Dispatched, E::PrOpened) => S::PrOpen,
        (S::PrOpen, E::CheckFailed) => red(1),
        (S::CheckRed { round }, E::CheckFailed) => red(round + 1),
        (S::PrOpen | S::CheckRed { .. }, E::CheckPassed) => S::Green,
        (S::Green, E::Approved) => S::Queued,
        (S::Queued, E::Landed) => S::Landed,
        _ => return Err(Refused { from: from.clone(), event: event.clone() }),
    })
}

/// One issue's job as it is kept on disk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Job {
    /// `<project letter><issue>-<slug>`, as relay named jobs (`o127-composer-bdi`).
    pub id: String,
    pub project: String,
    pub issue: u64,
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub account: Option<String>,
    #[serde(default)]
    pub pr: Option<u64>,
    #[serde(flatten)]
    pub state: State,
    /// Every move, oldest first: unix seconds and the state it moved to.
    #[serde(default)]
    pub log: Vec<(i64, String)>,
}

impl Job {
    pub fn new(id: String, project: String, issue: u64) -> Self {
        Self {
            id,
            project,
            issue,
            kind: None,
            model: None,
            account: None,
            pr: None,
            state: State::Planned,
            log: Vec::new(),
        }
    }

    /// Apply `event` at `now`; the job is unchanged when the move is refused.
    pub fn apply(&mut self, event: &Event, max_rounds: u32, now: i64) -> Result<(), Refused> {
        self.state = next(&self.state, event, max_rounds)?;
        self.log.push((now, self.state.to_string()));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_happy_path_lands() {
        let mut j = Job::new("o127-composer-bdi".into(), "optics".into(), 127);
        for e in [
            Event::Dispatch,
            Event::Started,
            Event::PrOpened,
            Event::CheckPassed,
            Event::Approved,
            Event::Landed,
        ] {
            j.apply(&e, 3, 0).expect("allowed");
        }
        assert_eq!(j.state, State::Landed);
        assert_eq!(j.log.len(), 6);
    }

    #[test]
    fn red_checks_fail_after_the_last_round() {
        let mut s = State::PrOpen;
        for want in [State::CheckRed { round: 1 }, State::CheckRed { round: 2 }] {
            s = next(&s, &Event::CheckFailed, 3).expect("allowed");
            assert_eq!(s, want);
        }
        s = next(&s, &Event::CheckFailed, 3).expect("allowed");
        assert_eq!(s, State::Failed { reason: "check red 3 times".into() });
    }

    #[test]
    fn moves_out_of_order_are_refused() {
        let refused = next(&State::Planned, &Event::Landed, 3).expect_err("not yet");
        assert_eq!(refused.to_string(), "Landed is not allowed from planned");
        next(&State::Working, &Event::Approved, 3).expect_err("no review before a green check");
        next(&State::Landed, &Event::Cancel, 3).expect_err("final states stay final");
    }

    #[test]
    fn only_working_states_hold_a_thread() {
        assert!(State::CheckRed { round: 1 }.holds_a_thread());
        assert!(!State::Green.holds_a_thread());
        assert!(!State::Queued.holds_a_thread());
    }

    #[test]
    fn a_job_round_trips_through_json() {
        let mut j = Job::new("o1-x".into(), "optics".into(), 1);
        j.apply(&Event::Dispatch, 3, 5).expect("allowed");
        let text = serde_json::to_string(&j).expect("serializes");
        assert!(text.contains("\"state\":\"dispatched\""), "{text}");
        assert_eq!(serde_json::from_str::<Job>(&text).expect("parses"), j);
    }

    #[test]
    fn events_parse_from_cli_words() {
        assert_eq!("check-failed".parse(), Ok(Event::CheckFailed));
        assert_eq!("fail: thread stalled".parse(), Ok(Event::Fail("thread stalled".into())));
        let err = "nonsense".parse::<Event>().expect_err("not an event");
        assert_eq!(err.to_string(), "nonsense is not an event");
    }
}
