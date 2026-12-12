//! When a meter resets, from the words `/usage` prints after "resets": `3pm (Asia/Dhaka)`,
//! `Dec 14 at 9am`, `Nov 18, 3pm (UTC)`, `Nov 13, 1:59am`. The grammar and the window check follow
//! relay's reader (`relay/src/harness/report.rs`, `parse_reset_in`), checked on real readings.

use std::sync::LazyLock;

use jiff::Timestamp;
use jiff::civil::{Date, Time};
use jiff::tz::TimeZone;
use regex::Regex;

static RESET: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^(?:(?P<mon>[a-z]{3})\s+(?P<day>\d{1,2}),?\s+)?(?:at\s+)?(?P<h>\d{1,2})(?::(?P<m>\d{2}))?\s*(?P<ap>am|pm)\s*(?:\((?P<tz>[^)]+)\))?",
    )
    .expect("the reset pattern is a valid regex")
});

/// A reset that passed this long ago is still that moment, not one a window later: `/usage` can
/// print a reset for a minute after it.
const GRACE_S: i64 = 120;

/// The unix second `text` names, read in `local` unless it names its zone, and taken as the
/// meter's reset only if it falls in `(now - grace, now + window]`: of the candidate days (the year
/// before, of, and after; or yesterday, today and tomorrow), the earliest in range.
pub fn resets_at(text: &str, now: i64, window: i64, local: &TimeZone) -> Option<i64> {
    let c = RESET.captures(text.trim())?;
    let tz = match c.name("tz").map(|z| z.as_str()) {
        None => local.clone(),
        Some("UTC" | "GMT") => TimeZone::UTC,
        Some(name) => TimeZone::get(name).ok()?,
    };
    let mut hour: i8 = c["h"].parse().ok().filter(|h| (1..=12).contains(h))?;
    let minute: i8 = c.name("m").map_or(Some(0), |m| m.as_str().parse().ok())?;
    if hour == 12 {
        hour = 0;
    }
    if c["ap"].eq_ignore_ascii_case("pm") {
        hour += 12;
    }
    let time = Time::new(hour, minute, 0, 0).ok()?;
    let today = Timestamp::from_second(now).ok()?.to_zoned(tz.clone()).date();
    let at = |date: Date| {
        date.to_datetime(time).to_zoned(tz.clone()).ok().map(|z| z.timestamp().as_second())
    };
    let days: Vec<Date> = match (c.name("mon"), c.name("day")) {
        (Some(mon), Some(day)) => {
            let month = month_number(mon.as_str())?;
            let day: i8 = day.as_str().parse().ok()?;
            let year = today.year();
            [year - 1, year, year + 1]
                .into_iter()
                .filter_map(|y| Date::new(y, month, day).ok())
                .collect()
        },
        _ => [today.yesterday().ok()?, today, today.tomorrow().ok()?].into(),
    };
    let mut candidates: Vec<i64> = days.into_iter().filter_map(at).collect();
    candidates.sort_unstable();
    candidates.into_iter().find(|&r| r > now - GRACE_S && r <= now + window)
}

fn month_number(m: &str) -> Option<i8> {
    const MONTHS: [&str; 12] =
        ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
    let m = m.to_ascii_lowercase();
    MONTHS.iter().position(|x| *x == m).and_then(|i| i8::try_from(i + 1).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2026-12-11T12:00:00Z.
    const NOW: i64 = 1_796_990_400;
    const HOUR: i64 = 3_600;
    const WEEK: i64 = 7 * 24 * HOUR;

    #[test]
    fn a_time_alone_is_the_next_one_within_the_window() {
        let utc = TimeZone::UTC;
        assert_eq!(resets_at("3pm (UTC)", NOW, 5 * HOUR, &utc), Some(NOW + 3 * HOUR));
        assert_eq!(resets_at("11am", NOW, 5 * HOUR, &utc), None, "an hour ago, past the grace");
        assert_eq!(resets_at("9am", NOW, WEEK, &utc), Some(NOW + 21 * HOUR), "tomorrow");
        assert_eq!(resets_at("12:30pm", NOW, 5 * HOUR, &utc), Some(NOW + HOUR / 2));
    }

    #[test]
    fn a_date_is_this_year_or_the_next_within_a_week() {
        let utc = TimeZone::UTC;
        assert_eq!(
            resets_at("Dec 14 at 9am", NOW, WEEK, &utc),
            Some(NOW + 3 * 24 * HOUR - 3 * HOUR)
        );
        assert_eq!(resets_at("Dec 18, 3pm (UTC)", NOW, WEEK, &utc), None, "past the week ahead");
        assert_eq!(resets_at("Dec 18, 11am (UTC)", NOW, WEEK, &utc), Some(NOW + WEEK - HOUR));
    }

    #[test]
    fn a_date_early_next_year_is_next_year() {
        // 2026-12-31T20:00:00Z.
        let nye = NOW + 20 * 24 * HOUR + 8 * HOUR;
        let reset = resets_at("Jan 2 at 9am (UTC)", nye, WEEK, &TimeZone::UTC);
        assert_eq!(reset, Some(nye + 37 * HOUR), "2027-01-02T09:00Z");
    }

    #[test]
    fn a_reset_just_passed_on_yesterdays_date_is_still_that_one() {
        // At +12, NOW is midnight starting Dec 12: 11:59pm was a minute ago, on Dec 11.
        let east = TimeZone::fixed(jiff::tz::offset(12));
        assert_eq!(resets_at("11:59pm", NOW, 5 * HOUR, &east), Some(NOW - 60));
    }

    #[test]
    fn an_hour_outside_one_to_twelve_is_not_a_time() {
        assert_eq!(resets_at("13am (UTC)", NOW, WEEK, &TimeZone::UTC), None);
        assert_eq!(resets_at("0pm (UTC)", NOW, WEEK, &TimeZone::UTC), None);
        assert_eq!(resets_at("12am (UTC)", NOW, WEEK, &TimeZone::UTC), Some(NOW + 12 * HOUR));
    }

    #[test]
    fn a_named_zone_is_read_in_that_zone() {
        let dhaka = TimeZone::fixed(jiff::tz::offset(6));
        let local = resets_at("6pm", NOW, 5 * HOUR, &dhaka);
        assert_eq!(local, Some(NOW), "6pm at +06 is noon UTC");
        assert_eq!(resets_at("nonsense", NOW, WEEK, &TimeZone::UTC), None);
    }
}
