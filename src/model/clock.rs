//! The time the browser lives in. The demo stands still at one moment, so
//! that pictures and tests do not change from day to day; release builds
//! read the system's clock.

use jiff::Unit;
use jiff::civil::{Date, DateTime};

#[derive(Clone, Copy, Debug)]
pub struct Clock {
    /// `None` reads the system's clock.
    fixed: Option<DateTime>,
}

impl Clock {
    pub fn system() -> Clock {
        Clock { fixed: None }
    }

    /// A clock that never moves.
    pub fn fixed(at: DateTime) -> Clock {
        Clock { fixed: Some(at) }
    }

    pub fn now(&self) -> DateTime {
        self.fixed
            .unwrap_or_else(|| jiff::ZonedDateTime::now().datetime())
    }

    pub fn today(&self) -> Date {
        self.now().date()
    }
}

/// "9:05": no zero before the hour.
pub fn time_text(at: DateTime) -> String {
    format!("{}:{:02}", at.hour(), at.minute())
}

/// "Today", "Yesterday", "Friday, 18 December"; a day of another year has the
/// year after it.
pub fn day_label(day: Date, today: Date) -> String {
    match today.since(day).map(|span| span.get_days()) {
        Ok(0) => "Today".into(),
        Ok(1) => "Yesterday".into(),
        _ if day.year() == today.year() => day.strftime("%A, %-d %B").to_string(),
        _ => day.strftime("%A, %-d %B %Y").to_string(),
    }
}

/// "4 October 2026".
pub fn date_text(day: Date) -> String {
    day.strftime("%-d %B %Y").to_string()
}

/// "just now", "2 minutes ago", "3 hours ago", "5 days ago".
pub fn ago_text(then: DateTime, now: DateTime) -> String {
    let seconds = now
        .since((Unit::Second, then))
        .map_or(0, |span| span.get_seconds());
    let (number, unit) = match seconds {
        ..60 => return "just now".into(),
        60..3600 => (seconds / 60, "minute"),
        3600..86400 => (seconds / 3600, "hour"),
        _ => (seconds / 86400, "day"),
    };
    let plural = if number == 1 { "" } else { "s" };
    format!("{number} {unit}{plural} ago")
}

/// Whole days from `day` to `today`; negative for a day to come.
pub fn days_between(day: Date, today: Date) -> i32 {
    today.since(day).map_or(0, |span| span.get_days())
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::{date, datetime};

    #[test]
    fn a_fixed_clock_stands_still_and_the_system_one_moves_on() {
        let at = datetime(2026, 12, 21, 11, 20, 0, 0);
        let clock = Clock::fixed(at);
        assert_eq!(clock.now(), at);
        assert_eq!(clock.today(), date(2026, 12, 21));
        assert!(Clock::system().now().year() >= 2026);
    }

    #[test]
    fn a_time_has_no_zero_before_the_hour() {
        assert_eq!(time_text(datetime(2026, 12, 21, 9, 5, 0, 0)), "9:05");
        assert_eq!(time_text(datetime(2026, 12, 21, 18, 40, 0, 0)), "18:40");
    }

    #[test]
    fn the_days_are_named_today_yesterday_and_by_the_calendar() {
        let today = date(2026, 12, 21);
        assert_eq!(day_label(today, today), "Today");
        assert_eq!(day_label(date(2026, 12, 20), today), "Yesterday");
        assert_eq!(day_label(date(2026, 12, 18), today), "Friday, 18 December");
        assert_eq!(day_label(date(2026, 12, 1), today), "Tuesday, 1 December");
    }

    #[test]
    fn yesterday_is_found_across_a_month_and_a_year() {
        let first = date(2027, 1, 1);
        assert_eq!(day_label(date(2026, 12, 31), first), "Yesterday");
        assert_eq!(
            day_label(date(2026, 12, 30), first),
            "Wednesday, 30 December 2026"
        );
        let march = date(2026, 3, 1);
        assert_eq!(day_label(date(2026, 2, 28), march), "Yesterday");
        assert_eq!(day_label(date(2026, 2, 27), march), "Friday, 27 February");
        let leap = date(2028, 3, 1);
        assert_eq!(day_label(date(2028, 2, 29), leap), "Yesterday");
    }

    #[test]
    fn a_day_of_the_past_year_carries_its_year() {
        let today = date(2026, 12, 21);
        assert_eq!(
            day_label(date(2025, 12, 21), today),
            "Sunday, 21 December 2025"
        );
    }

    #[test]
    fn a_day_to_come_is_named_by_the_calendar() {
        let today = date(2026, 12, 21);
        assert_eq!(day_label(date(2026, 12, 22), today), "Tuesday, 22 December");
    }

    #[test]
    fn a_date_is_written_in_full() {
        assert_eq!(date_text(date(2026, 10, 4)), "4 October 2026");
    }

    #[test]
    fn days_between_counts_across_months_and_years() {
        assert_eq!(days_between(date(2026, 12, 18), date(2026, 12, 21)), 3);
        assert_eq!(days_between(date(2026, 12, 21), date(2027, 1, 2)), 12);
        assert_eq!(days_between(date(2026, 12, 22), date(2026, 12, 21)), -1);
    }

    #[test]
    fn a_time_ago_is_said_in_the_biggest_whole_unit() {
        let now = datetime(2026, 12, 21, 11, 20, 0, 0);
        let ago = |then: DateTime| ago_text(then, now);
        assert_eq!(ago(datetime(2026, 12, 21, 11, 20, 0, 0)), "just now");
        assert_eq!(ago(datetime(2026, 12, 21, 11, 19, 10, 0)), "just now");
        assert_eq!(ago(datetime(2026, 12, 21, 11, 19, 0, 0)), "1 minute ago");
        assert_eq!(ago(datetime(2026, 12, 21, 11, 18, 0, 0)), "2 minutes ago");
        assert_eq!(ago(datetime(2026, 12, 21, 10, 20, 0, 0)), "1 hour ago");
        assert_eq!(ago(datetime(2026, 12, 21, 8, 20, 0, 0)), "3 hours ago");
        assert_eq!(ago(datetime(2026, 12, 20, 11, 20, 0, 0)), "1 day ago");
        assert_eq!(ago(datetime(2026, 12, 16, 11, 20, 0, 0)), "5 days ago");
        assert_eq!(ago(datetime(2026, 12, 21, 12, 0, 0, 0)), "just now");
    }
}
