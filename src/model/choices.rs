//! The settings that are one of a few choices (AC38).

use jiff::ToSpan as _;
use jiff::civil::DateTime;
use std::time::Duration;

/// A setting with a few choices: each has a name for the owner and one for the
/// tests.
pub trait Choice: Copy + PartialEq + 'static {
    const ALL: &'static [Self];
    /// What the ids of its rows start with.
    const PREFIX: &'static str;
    fn label(self) -> &'static str;
    fn id(self) -> &'static str;
}

/// How long the history is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeepHistory {
    Month,
    ThreeMonths,
    Year,
    Always,
}

impl Choice for KeepHistory {
    const ALL: &'static [KeepHistory] = &[
        KeepHistory::Month,
        KeepHistory::ThreeMonths,
        KeepHistory::Year,
        KeepHistory::Always,
    ];
    const PREFIX: &'static str = "keep";

    fn label(self) -> &'static str {
        match self {
            KeepHistory::Month => "1 month",
            KeepHistory::ThreeMonths => "3 months",
            KeepHistory::Year => "1 year",
            KeepHistory::Always => "Until you clear it",
        }
    }

    fn id(self) -> &'static str {
        match self {
            KeepHistory::Month => "month",
            KeepHistory::ThreeMonths => "three-months",
            KeepHistory::Year => "year",
            KeepHistory::Always => "always",
        }
    }
}

impl KeepHistory {
    /// Visits before this moment are forgotten.
    pub fn from(self, now: DateTime) -> Option<DateTime> {
        let span = match self {
            KeepHistory::Month => 1.month(),
            KeepHistory::ThreeMonths => 3.months(),
            KeepHistory::Year => 1.year(),
            KeepHistory::Always => return None,
        };
        now.checked_sub(span).ok()
    }
}

/// How long a tab stands unseen before it is put to sleep.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SleepAfter {
    HalfHour,
    TwoHours,
    SixHours,
}

impl Choice for SleepAfter {
    const ALL: &'static [SleepAfter] = &[
        SleepAfter::HalfHour,
        SleepAfter::TwoHours,
        SleepAfter::SixHours,
    ];
    const PREFIX: &'static str = "sleep-after";

    fn label(self) -> &'static str {
        match self {
            SleepAfter::HalfHour => "After 30 minutes",
            SleepAfter::TwoHours => "After 2 hours",
            SleepAfter::SixHours => "After 6 hours",
        }
    }

    fn id(self) -> &'static str {
        match self {
            SleepAfter::HalfHour => "half-hour",
            SleepAfter::TwoHours => "two-hours",
            SleepAfter::SixHours => "six-hours",
        }
    }
}

impl SleepAfter {
    pub fn time(self) -> Duration {
        Duration::from_secs(match self {
            SleepAfter::HalfHour => 30 * 60,
            SleepAfter::TwoHours => 2 * 60 * 60,
            SleepAfter::SixHours => 6 * 60 * 60,
        })
    }
}

/// Who turns the names of sites into addresses. Besides the system's own way,
/// the requests are encrypted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dns {
    System,
    Quad9,
    Cloudflare,
    Mullvad,
}

impl Choice for Dns {
    const ALL: &'static [Dns] = &[Dns::System, Dns::Quad9, Dns::Cloudflare, Dns::Mullvad];
    const PREFIX: &'static str = "dns";

    fn label(self) -> &'static str {
        match self {
            Dns::System => "Off, as the system does it",
            Dns::Quad9 => "Through Quad9",
            Dns::Cloudflare => "Through Cloudflare",
            Dns::Mullvad => "Through Mullvad",
        }
    }

    fn id(self) -> &'static str {
        match self {
            Dns::System => "system",
            Dns::Quad9 => "quad9",
            Dns::Cloudflare => "cloudflare",
            Dns::Mullvad => "mullvad",
        }
    }
}

/// What goes when the last window is closed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClearOnClose {
    pub history: bool,
    pub cookies: bool,
    pub cache: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::datetime;
    use std::collections::HashSet;

    fn names<C: Choice>() -> usize {
        let labels: HashSet<_> = C::ALL.iter().map(|choice| choice.label()).collect();
        let ids: HashSet<_> = C::ALL.iter().map(|choice| choice.id()).collect();
        assert_eq!(labels.len(), ids.len(), "{}", C::PREFIX);
        ids.len()
    }

    #[test]
    fn every_choice_has_names_of_its_own() {
        assert_eq!(names::<KeepHistory>(), 4);
        assert_eq!(names::<SleepAfter>(), 3);
        assert_eq!(names::<Dns>(), 4);
    }

    #[test]
    fn the_history_reaches_back_as_far_as_it_is_kept() {
        let now = datetime(2026, 12, 21, 11, 20, 0, 0);
        let from = |keep: KeepHistory| keep.from(now).map(|from| from.date().to_string());
        assert_eq!(from(KeepHistory::Month).as_deref(), Some("2026-11-21"));
        assert_eq!(
            from(KeepHistory::ThreeMonths).as_deref(),
            Some("2026-09-21")
        );
        assert_eq!(from(KeepHistory::Year).as_deref(), Some("2025-12-21"));
        assert_eq!(from(KeepHistory::Always), None);
    }

    #[test]
    fn the_times_of_sleep_grow() {
        let times: Vec<Duration> = SleepAfter::ALL.iter().map(|after| after.time()).collect();
        assert!(times.is_sorted());
        assert_eq!(times[0].as_secs(), 1800);
    }
}
