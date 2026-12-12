//! Reading an account's room from what `claude -p /usage` prints, and deciding whether a job may
//! start there. The format and the model scoping follow relay's reader (`relay/src/harness/claude.rs`),
//! which was checked against hundreds of real readings; this one keeps only what dispatch needs.

mod reset;

use std::fmt;

use jiff::tz::TimeZone;

use crate::config::QuotaPolicy;

/// One meter: the five-hour session, the week, or one model's week.
#[derive(Debug, Clone, PartialEq)]
pub struct Meter {
    /// `five_hour`, `seven_day`, or `seven_day_<model>`.
    pub name: String,
    /// Share used, 0 to 1.
    pub used: f64,
    /// The model a model's week governs alone (`Fable`); `None` governs every job.
    pub scope: Option<String>,
    pub window: Window,
    /// When it resets, in unix seconds, if `/usage` said and it reads as a reset of this window.
    pub resets_at: Option<i64>,
}

/// How long a meter counts for before it resets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Window {
    FiveHours,
    Week,
}

impl Window {
    pub const fn seconds(self) -> i64 {
        match self {
            Self::FiveHours => 5 * 3_600,
            Self::Week => 7 * 24 * 3_600,
        }
    }
}

impl Meter {
    /// Whether this meter limits a job on `model` (`None`: the account's default model).
    pub fn governs(&self, model: Option<&str>) -> bool {
        match &self.scope {
            None => true,
            Some(s) => {
                model.is_some_and(|m| m.to_ascii_lowercase().contains(&s.to_ascii_lowercase()))
            },
        }
    }

    /// The share of this week gone by at `now`, 0 to 1: what an account that spreads its week
    /// evenly over the days would have used. `None` for the five-hour meter, or a reset not known.
    pub fn week_elapsed(&self, now: i64) -> Option<f64> {
        if self.window != Window::Week {
            return None;
        }
        let left = self.resets_at? - now;
        #[expect(clippy::cast_precision_loss, reason = "seconds within a week are exact in an f64")]
        let share = 1.0 - left as f64 / Window::Week.seconds() as f64;
        Some(share.clamp(0.0, 1.0))
    }
}

/// The model families `/usage` meters a week of apart.
const MODELS: [&str; 4] = ["Opus", "Sonnet", "Haiku", "Fable"];

/// Every meter in a `/usage` printout read at `now`, with resets that name no zone read in
/// `local`, the zone `claude` printed them in. Lines that are not meters are skipped, so an empty
/// result means the reading failed (signed out, or the format moved).
pub fn parse_usage(text: &str, now: i64, local: &TimeZone) -> Vec<Meter> {
    strip_ansi(text).lines().filter_map(|l| parse_line(l.trim(), now, local)).collect()
}

fn parse_line(line: &str, now: i64, local: &TimeZone) -> Option<Meter> {
    let rest = line.strip_prefix("Current ")?;
    let (what, rest) = rest.split_once(':')?;
    let (name, scope, window) = if what == "session" {
        ("five_hour".to_owned(), None, Window::FiveHours)
    } else {
        let inner = what.strip_prefix("week (")?.strip_suffix(')')?.trim();
        if inner == "all models" {
            ("seven_day".to_owned(), None, Window::Week)
        } else {
            let scope =
                MODELS.iter().find(|m| m.eq_ignore_ascii_case(inner)).map(|m| (*m).to_owned());
            let name = format!("seven_day_{}", inner.to_ascii_lowercase().replace(' ', "_"));
            (name, scope, Window::Week)
        }
    };
    let (pct, rest) = rest.trim().split_once("% used")?;
    let used = pct.trim().parse::<f64>().ok().filter(|p| p.is_finite() && *p >= 0.0)? / 100.0;
    let resets_at = rest
        .trim()
        .trim_start_matches('·')
        .trim()
        .strip_prefix("resets")
        .and_then(|r| reset::resets_at(r, now, window.seconds(), local));
    Some(Meter { name, used, scope, window, resets_at })
}

/// Drop terminal colour codes (`ESC [ ... letter`).
fn strip_ansi(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            if chars.next() == Some('[') {
                for d in chars.by_ref() {
                    if d.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// The meter nearest its limit.
pub fn fullest<'a>(meters: impl IntoIterator<Item = &'a Meter>) -> Option<&'a Meter> {
    meters.into_iter().max_by(|a, b| a.used.total_cmp(&b.used))
}

/// Who the job is for, which sets the line it must stay under.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// The lead's own work on its account: the full allowance.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "the lead's own threads are dispatched by hand until the lead brief lands"
        )
    )]
    Lead,
    /// A manager thread. On an account that also leads a project, it stops `lead_reserve` earlier.
    Manager { on_lead_account: bool },
}

/// Why an account may not take a job at all.
#[derive(Debug, Clone, PartialEq)]
pub enum Refusal {
    Unreadable,
    Full { meter: String, used: f64, line: f64 },
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable => f.write_str("usage unreadable (signed out, or /usage changed)"),
            Self::Full { meter, used, line } => {
                write!(f, "{meter} at {:.0}% (stops at {:.0}%)", used * 100.0, line * 100.0)
            },
        }
    }
}

/// Where an account stands for a job: how far under its pace, and how far under its hard line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Standing {
    /// The least, over the meters that govern the job, of what each may still use now: a week's
    /// share of its line for the days gone by plus `pace_slack` (so a quiet day's share carries
    /// forward; none gone by when its reset is unread), the five-hour meter's whole line. Above 0 means on pace.
    pub headroom: f64,
    /// The hard line less the fullest governing meter: the room left at all.
    pub room: f64,
}

impl Standing {
    pub fn on_pace(self) -> bool {
        self.headroom > 0.0
    }
}

/// Where the account whose `meters` these are stands for a job on `model` at `now`, or why it may
/// take none: a governing meter at or past the hard line (`stop_at`, less `lead_reserve` for
/// manager work on a lead's account).
pub fn assess(
    meters: &[Meter],
    policy: &QuotaPolicy,
    role: Role,
    model: Option<&str>,
    now: i64,
) -> Result<Standing, Refusal> {
    if meters.is_empty() {
        return Err(Refusal::Unreadable);
    }
    let line = match role {
        Role::Lead | Role::Manager { on_lead_account: false } => policy.stop_at,
        Role::Manager { on_lead_account: true } => policy.stop_at - policy.lead_reserve,
    };
    let governing = || meters.iter().filter(|m| m.governs(model));
    let room = match fullest(governing()) {
        Some(m) if m.used >= line => {
            return Err(Refusal::Full { meter: m.name.clone(), used: m.used, line });
        },
        Some(m) => line - m.used,
        None => line,
    };
    // A week whose reset could not be read is taken as just begun: the account is held back,
    // never favoured, when `/usage` changes its wording.
    let allowed = |m: &Meter| match m.window {
        Window::FiveHours => line,
        Window::Week => (m.week_elapsed(now).unwrap_or(0.0) * line + policy.pace_slack).min(line),
    };
    let headroom = governing().map(|m| allowed(m) - m.used).fold(room, f64::min);
    Ok(Standing { headroom, room })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2026-12-11T12:00:00Z.
    const NOW: i64 = 1_796_990_400;
    const DAY: i64 = 24 * 3_600;

    const READING: &str = "\u{1b}[1mCurrent session\u{1b}[0m: 34% used · resets 3pm (UTC)\n\
        Current week (all models): 61% used · resets Dec 14 at 12pm (UTC)\n\
        Current week (Fable): 88% used · resets Dec 14 at 12pm (UTC)\n\
        Something else entirely\n";

    fn read(text: &str) -> Vec<Meter> {
        parse_usage(text, NOW, &TimeZone::UTC)
    }

    /// A week with `used` of it gone, `days_left` days before it resets.
    fn week(used: u32, days_left: i64) -> Vec<Meter> {
        let mut m =
            read(&format!("Current session: 10% used\nCurrent week (all models): {used}% used\n"));
        m[1].resets_at = Some(NOW + days_left * DAY);
        m
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn reads_every_meter_its_scope_and_its_reset() {
        let m = read(READING);
        assert_eq!(m.len(), 3);
        assert_eq!((m[0].name.as_str(), m[0].window), ("five_hour", Window::FiveHours));
        assert!(close(m[0].used, 0.34));
        assert_eq!(m[0].resets_at, Some(NOW + 3 * 3_600));
        assert_eq!((m[1].name.as_str(), m[1].window), ("seven_day", Window::Week));
        assert_eq!(m[1].resets_at, Some(NOW + 3 * DAY));
        assert_eq!(m[2].name, "seven_day_fable");
        assert_eq!(m[2].scope.as_deref(), Some("Fable"));
    }

    #[test]
    fn a_week_four_days_in_allows_four_sevenths_of_its_line_and_the_slack() {
        let p = QuotaPolicy::default();
        let m = read(READING);
        assert!(close(m[1].week_elapsed(NOW).expect("a week"), 4.0 / 7.0));
        assert_eq!(m[0].week_elapsed(NOW), None, "the session is not paced");
        let s = assess(&m, &p, Role::Lead, Some("claude-opus-5-5"), NOW).expect("under the line");
        let allowed = 4.0 / 7.0 * p.stop_at + p.pace_slack;
        assert!(close(s.headroom, allowed - 0.61), "{s:?}");
        assert!(close(s.room, p.stop_at - 0.61));
        assert!(s.on_pace());
    }

    #[test]
    fn a_week_spent_ahead_of_its_days_is_over_pace_but_not_refused() {
        let p = QuotaPolicy::default();
        let s = assess(&week(60, 5), &p, Role::Lead, None, NOW).expect("under the hard line");
        assert!(!s.on_pace(), "60% used two days in: {s:?}");
        assert!(close(s.room, p.stop_at - 0.60));
    }

    #[test]
    fn unused_days_carry_forward() {
        let p = QuotaPolicy::default();
        let quiet = assess(&week(10, 1), &p, Role::Lead, None, NOW).expect("room");
        let busy = assess(&week(80, 1), &p, Role::Lead, None, NOW).expect("room");
        assert!(quiet.headroom > busy.headroom);
        let one_day = p.stop_at / 7.0 + p.pace_slack;
        assert!(
            quiet.headroom > 3.0 * one_day,
            "late in a quiet week, more than three days. shares are still free: {quiet:?}"
        );
    }

    #[test]
    fn a_full_session_bounds_the_headroom() {
        let p = QuotaPolicy::default();
        let mut m = week(10, 3);
        m[0].used = 0.90;
        let s = assess(&m, &p, Role::Lead, None, NOW).expect("under the line");
        assert!(close(s.headroom, p.stop_at - 0.90), "{s:?}");
    }

    #[test]
    fn a_models_week_governs_only_that_model() {
        let m = read(READING);
        let p = QuotaPolicy::default();
        let opus = assess(&m, &p, Role::Lead, Some("claude-opus-5-5"), NOW).expect("room");
        assert!(close(opus.room, p.stop_at - 0.61));
        let fable = assess(&m, &p, Role::Lead, Some("claude-fable-5-2"), NOW).expect("room");
        assert!(close(fable.room, p.stop_at - 0.88));
    }

    #[test]
    fn the_hard_line_refuses_and_a_lead_account_keeps_its_reserve() {
        let m = read("Current session: 10% used\nCurrent week (all models): 80% used\n");
        let p = QuotaPolicy::default();
        let got = assess(&m, &p, Role::Manager { on_lead_account: true }, None, NOW);
        let line = p.stop_at - p.lead_reserve;
        assert_eq!(got, Err(Refusal::Full { meter: "seven_day".into(), used: 0.80, line }));
        assess(&m, &p, Role::Manager { on_lead_account: false }, None, NOW)
            .expect("off a lead account, the full line");
        let full = read("Current week (all models): 96% used\n");
        assess(&full, &p, Role::Lead, None, NOW).expect_err("past the 95% backstop");
    }

    #[test]
    fn nothing_readable_is_a_refusal() {
        let got =
            assess(&read("Please run /login"), &QuotaPolicy::default(), Role::Lead, None, NOW);
        assert_eq!(got, Err(Refusal::Unreadable));
    }

    #[test]
    fn a_week_with_an_unread_reset_is_held_back_not_favoured() {
        let p = QuotaPolicy::default();
        let mut m = week(30, 1);
        m[1].resets_at = None;
        let s = assess(&m, &p, Role::Lead, None, NOW).expect("under the line");
        assert!(close(s.headroom, p.pace_slack - 0.30), "taken as the week's first hour: {s:?}");
    }

    #[test]
    fn the_last_hours_of_a_week_allow_the_line_and_no_more() {
        let p = QuotaPolicy::default();
        let s = assess(&week(40, 0), &p, Role::Lead, None, NOW).expect("under the line");
        assert!(close(s.headroom, s.room), "the slack never lifts a week past its line: {s:?}");
        let early = &week(5, 8)[1];
        assert_eq!(
            early.week_elapsed(NOW),
            Some(0.0),
            "a reset past a week ahead reads as none gone"
        );
    }

    #[test]
    fn a_usage_that_is_not_a_share_is_not_a_meter() {
        assert_eq!(
            read(
                "Current session: NaN% used
Current week (all models): -50% used
"
            ),
            []
        );
    }
}
