//! What the blocker stopped on each page, and the sites where the user turned
//! it off.

use std::collections::{HashMap, HashSet};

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
        }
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
