//! Reading an account's room from what `claude -p /usage` prints, and deciding whether a job may
//! start there. The format and the model scoping follow relay's reader (`relay/src/harness/claude.rs`),
//! which was checked against hundreds of real readings; this one keeps only what dispatch needs.

use std::fmt;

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
    /// The reset as printed (`3pm`, `Dec 14 at 9am`), for people; dispatch does not parse it.
    pub resets: Option<String>,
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
}

/// The model families `/usage` meters a week of apart.
const MODELS: [&str; 4] = ["Opus", "Sonnet", "Haiku", "Fable"];

/// Every meter in a `/usage` printout. Lines that are not meters are skipped, so an empty result
/// means the reading failed (signed out, or the format moved).
pub fn parse_usage(text: &str) -> Vec<Meter> {
    strip_ansi(text).lines().filter_map(|l| parse_line(l.trim())).collect()
}

fn parse_line(line: &str) -> Option<Meter> {
    let rest = line.strip_prefix("Current ")?;
    let (what, rest) = rest.split_once(':')?;
    let (name, scope) = if what == "session" {
        ("five_hour".to_owned(), None)
    } else {
        let inner = what.strip_prefix("week (")?.strip_suffix(')')?.trim();
        if inner == "all models" {
            ("seven_day".to_owned(), None)
        } else {
            let scope =
                MODELS.iter().find(|m| m.eq_ignore_ascii_case(inner)).map(|m| (*m).to_owned());
            (format!("seven_day_{}", inner.to_ascii_lowercase().replace(' ', "_")), scope)
        }
    };
    let rest = rest.trim();
    let (pct, rest) = rest.split_once("% used")?;
    let used = pct.trim().parse::<f64>().ok()? / 100.0;
    let resets = rest
        .trim()
        .trim_start_matches('·')
        .trim()
        .strip_prefix("resets")
        .map(|r| r.trim().to_owned())
        .filter(|r| !r.is_empty());
    Some(Meter { name, used, scope, resets })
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

/// Why an account may not take a job.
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

/// The room left for a job on `model`: one minus the fullest meter that governs it, measured
/// against the line for `role`.
pub fn room(
    meters: &[Meter],
    policy: &QuotaPolicy,
    role: Role,
    model: Option<&str>,
) -> Result<f64, Refusal> {
    if meters.is_empty() {
        return Err(Refusal::Unreadable);
    }
    let line = match role {
        Role::Lead | Role::Manager { on_lead_account: false } => policy.stop_at,
        Role::Manager { on_lead_account: true } => policy.stop_at - policy.lead_reserve,
    };
    match fullest(meters.iter().filter(|m| m.governs(model))) {
        Some(m) if m.used >= line => {
            Err(Refusal::Full { meter: m.name.clone(), used: m.used, line })
        },
        Some(m) => Ok(line - m.used),
        None => Ok(line),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const READING: &str = "\u{1b}[1mCurrent session\u{1b}[0m: 34% used · resets 3pm (Asia/Dhaka)\n\
        Current week (all models): 61% used · resets Dec 14 at 9am\n\
        Current week (Fable): 88% used · resets Dec 14 at 9am\n\
        Something else entirely\n";

    #[test]
    fn reads_every_meter_and_its_scope() {
        let m = parse_usage(READING);
        assert_eq!(m.len(), 3);
        assert_eq!(m[0].name, "five_hour");
        assert!((m[0].used - 0.34).abs() < 1e-9);
        assert_eq!(m[0].resets.as_deref(), Some("3pm (Asia/Dhaka)"));
        assert_eq!(m[1].name, "seven_day");
        assert_eq!(m[2].name, "seven_day_fable");
        assert_eq!(m[2].scope.as_deref(), Some("Fable"));
    }

    #[test]
    fn a_models_week_governs_only_that_model() {
        let m = parse_usage(READING);
        let p = QuotaPolicy::default();
        let opus = room(&m, &p, Role::Lead, Some("claude-opus-5-5")).expect("room");
        assert!((opus - (0.90 - 0.61)).abs() < 1e-9);
        let fable = room(&m, &p, Role::Lead, Some("claude-fable-5-2"));
        assert!(matches!(fable, Ok(r) if (r - 0.02).abs() < 1e-9), "{fable:?}");
    }

    #[test]
    fn manager_work_on_a_lead_account_stops_early() {
        let m = parse_usage("Current session: 10% used\nCurrent week (all models): 75% used\n");
        let p = QuotaPolicy::default();
        let got = room(&m, &p, Role::Manager { on_lead_account: true }, Some("claude-opus-5-5"));
        assert_eq!(
            got,
            Err(Refusal::Full { meter: "seven_day".into(), used: 0.75, line: 0.90 - 0.20 })
        );
        room(&m, &p, Role::Manager { on_lead_account: false }, Some("claude-opus-5-5"))
            .expect("off a lead account, the full line");
        room(&m, &p, Role::Lead, None).expect("the lead itself keeps the full allowance");
    }

    #[test]
    fn nothing_readable_is_a_refusal() {
        assert_eq!(
            room(&parse_usage("Please run /login"), &QuotaPolicy::default(), Role::Lead, None),
            Err(Refusal::Unreadable)
        );
    }
}
