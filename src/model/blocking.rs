//! What the blocker stopped on each page, and the sites where the user turned
//! it off.

use jiff::ToSpan as _;
use jiff::civil::Date;
use std::collections::{BTreeMap, HashMap, HashSet};

/// The days the count of the week takes in, today with them.
pub const WEEK: i64 = 7;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Ad,
    Tracker,
}

/// Requests of one kind that went to one domain.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Blocked {
    pub domain: String,
    pub kind: Kind,
    pub count: u32,
}

impl Blocked {
    pub fn new(domain: &str, kind: Kind, count: u32) -> Blocked {
        Blocked {
            domain: domain.into(),
            kind,
            count,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Blocking {
    reports: HashMap<String, Vec<Blocked>>,
    off: HashSet<String>,
    /// What the settings let the blocker stop; a kind that is off is reported
    /// as nothing.
    ads: bool,
    trackers: bool,
    /// How many requests were stopped on each day (AC46). Only the numbers:
    /// no site is kept, so the count tells nothing about where the user was.
    days: BTreeMap<Date, u32>,
}

impl Default for Blocking {
    fn default() -> Blocking {
        Blocking::from_reports(Vec::new())
    }
}

impl Blocking {
    /// `reports` holds what was blocked on each host, biggest domain first.
    pub fn from_reports(reports: Vec<(&str, Vec<Blocked>)>) -> Blocking {
        Blocking {
            reports: reports
                .into_iter()
                .map(|(host, list)| (host.to_string(), list))
                .collect(),
            off: HashSet::new(),
            ads: true,
            trackers: true,
            days: BTreeMap::new(),
        }
    }

    /// The counts of the days before, as the demo has them.
    pub fn with_days(mut self, days: impl IntoIterator<Item = (Date, u32)>) -> Blocking {
        self.days.extend(days);
        self
    }

    /// A page of `host` arrived on `day`: what was stopped on it is counted.
    pub fn record(&mut self, host: &str, day: Date) {
        let stopped = self.total(host);
        if stopped > 0 {
            *self.days.entry(day).or_default() += stopped;
        }
    }

    /// The requests stopped in the last `WEEK` days, today among them.
    pub fn week(&self, today: Date) -> u32 {
        let first = week_start(today);
        self.days.range(first..=today).map(|(_, count)| count).sum()
    }

    /// Forgets the days the week no longer reaches: a day is kept no longer
    /// than it is counted.
    pub fn trim(&mut self, today: Date) {
        let first = week_start(today);
        self.days.retain(|day, _| *day >= first);
    }

    pub fn blocks(&self, kind: Kind) -> bool {
        match kind {
            Kind::Ad => self.ads,
            Kind::Tracker => self.trackers,
        }
    }

    pub fn set_blocks(&mut self, kind: Kind, on: bool) {
        match kind {
            Kind::Ad => self.ads = on,
            Kind::Tracker => self.trackers = on,
        }
    }

    /// The hosts where blocking is off, in alphabetical order.
    pub fn off_hosts(&self) -> Vec<&str> {
        let mut hosts: Vec<&str> = self.off.iter().map(String::as_str).collect();
        hosts.sort_unstable();
        hosts
    }

    pub fn is_off(&self, host: &str) -> bool {
        self.off.contains(host)
    }

    pub fn set_off(&mut self, host: &str, off: bool) {
        if off {
            self.off.insert(host.to_string());
        } else {
            self.off.remove(host);
        }
    }

    /// What was blocked on `host`: nothing where blocking is off, and nothing
    /// of a kind the settings turned off.
    pub fn report(&self, host: &str) -> Vec<&Blocked> {
        if self.is_off(host) {
            return Vec::new();
        }
        self.reports
            .get(host)
            .map_or(&[][..], Vec::as_slice)
            .iter()
            .filter(|row| self.blocks(row.kind))
            .collect()
    }

    pub fn total(&self, host: &str) -> u32 {
        self.report(host).iter().map(|row| row.count).sum()
    }

    pub fn count(&self, host: &str, kind: Kind) -> u32 {
        self.report(host)
            .iter()
            .filter(|row| row.kind == kind)
            .map(|row| row.count)
            .sum()
    }
}

fn week_start(today: Date) -> Date {
    today.saturating_sub((WEEK - 1).days())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Blocking {
        Blocking::from_reports(vec![(
            "night-sky.example",
            vec![
                Blocked::new("ads.sky-banners.example", Kind::Ad, 4),
                Blocked::new("t.skystat.example", Kind::Tracker, 2),
                Blocked::new("adserve.nova-net.example", Kind::Ad, 5),
            ],
        )])
    }

    #[test]
    fn the_week_counts_the_last_seven_days_and_forgets_the_rest() {
        use jiff::civil::date;
        let today = date(2026, 12, 21);
        let mut blocking = sample().with_days([
            (date(2026, 12, 14), 500),
            (date(2026, 12, 15), 120),
            (date(2026, 12, 20), 30),
        ]);
        // The 15th is the first of the seven days; the 14th is out.
        assert_eq!(blocking.week(today), 150);
        blocking.record("night-sky.example", today);
        blocking.record("night-sky.example", today);
        assert_eq!(blocking.week(today), 172);
        // Nothing stopped, nothing counted; off on a site, nothing stopped.
        blocking.record("docs.harbor.example", today);
        blocking.set_off("night-sky.example", true);
        blocking.record("night-sky.example", today);
        assert_eq!(blocking.week(today), 172);
        blocking.trim(today);
        assert_eq!(blocking.days.len(), 3);
        assert_eq!(blocking.week(date(2026, 12, 27)), 22);
        assert_eq!(blocking.week(date(2026, 12, 28)), 0);
    }

    #[test]
    fn totals_are_counted_by_kind() {
        let blocking = sample();
        assert_eq!(blocking.total("night-sky.example"), 11);
        assert_eq!(blocking.count("night-sky.example", Kind::Ad), 9);
        assert_eq!(blocking.count("night-sky.example", Kind::Tracker), 2);
    }

    #[test]
    fn a_host_nobody_blocked_on_has_nothing() {
        let blocking = sample();
        assert!(blocking.report("docs.harbor.example").is_empty());
        assert_eq!(blocking.total("docs.harbor.example"), 0);
    }

    #[test]
    fn turning_it_off_hides_the_report_and_turning_it_on_brings_it_back() {
        let mut blocking = sample();
        blocking.set_off("night-sky.example", true);
        assert!(blocking.is_off("night-sky.example"));
        assert_eq!(blocking.total("night-sky.example"), 0);
        assert!(blocking.report("night-sky.example").is_empty());
        assert!(!blocking.is_off("other.example"));
        blocking.set_off("night-sky.example", false);
        assert_eq!(blocking.total("night-sky.example"), 11);
    }

    #[test]
    fn a_kind_the_settings_turned_off_is_not_reported() {
        let mut blocking = sample();
        blocking.set_blocks(Kind::Ad, false);
        assert!(!blocking.blocks(Kind::Ad));
        assert!(blocking.blocks(Kind::Tracker));
        assert_eq!(blocking.total("night-sky.example"), 2);
        assert_eq!(blocking.count("night-sky.example", Kind::Ad), 0);
        assert_eq!(blocking.report("night-sky.example").len(), 1);
        blocking.set_blocks(Kind::Ad, true);
        blocking.set_blocks(Kind::Tracker, false);
        assert_eq!(blocking.total("night-sky.example"), 9);
    }

    #[test]
    fn the_hosts_with_blocking_off_are_listed_in_order() {
        let mut blocking = sample();
        assert!(blocking.off_hosts().is_empty());
        blocking.set_off("wpt.fyi", true);
        blocking.set_off("night-sky.example", true);
        assert_eq!(blocking.off_hosts(), ["night-sky.example", "wpt.fyi"]);
        blocking.set_off("wpt.fyi", false);
        assert_eq!(blocking.off_hosts(), ["night-sky.example"]);
    }
}
