//! The filter lists the blocker works from (spec 4): downloaded by the
//! browser, never shipped inside it.

use super::clock::time_text;
use jiff::civil::{Date, DateTime};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilterList {
    pub name: String,
    pub rules: u32,
    /// `None` until the list was downloaded for the first time.
    pub updated: Option<DateTime>,
}

impl FilterList {
    pub fn new(name: &str, rules: u32, updated: Option<DateTime>) -> FilterList {
        FilterList {
            name: name.into(),
            rules,
            updated,
        }
    }

    /// "Updated today at 9:05", "Updated yesterday at 21:40", "Updated 18
    /// December at 9:05".
    pub fn updated_text(&self, today: Date) -> String {
        let Some(at) = self.updated else {
            return "Not downloaded yet".into();
        };
        let day = match today.since(at.date()).map(|span| span.get_days()) {
            Ok(0) => "today".to_string(),
            Ok(1) => "yesterday".to_string(),
            _ => at.date().strftime("%-d %B").to_string(),
        };
        format!("Updated {day} at {}", time_text(at))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Filters {
    lists: Vec<FilterList>,
}

impl Filters {
    pub fn new(lists: Vec<FilterList>) -> Filters {
        Filters { lists }
    }

    /// The lists a new profile starts with: the ones uBlock Origin uses, not
    /// downloaded yet.
    pub fn undownloaded() -> Filters {
        Filters::new(
            [
                "uBlock filters",
                "EasyList",
                "EasyPrivacy",
                "Peter Lowe's ad and tracking servers",
                "uBlock filters: badware risks",
                "Online malicious URL blocklist",
            ]
            .map(|name| FilterList::new(name, 0, None))
            .into(),
        )
    }

    pub fn lists(&self) -> &[FilterList] {
        &self.lists
    }

    /// "Update lists": every list is as new as `now`.
    pub fn update_all(&mut self, now: DateTime) {
        for list in &mut self.lists {
            list.updated = Some(now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::datetime;

    #[test]
    fn the_age_of_a_list_is_said_in_days_and_a_time() {
        let today = datetime(2026, 12, 21, 11, 20, 0, 0).date();
        let at = |day, hour, minute| Some(datetime(2026, 12, day, hour, minute, 0, 0));
        assert_eq!(
            FilterList::new("A", 1, at(21, 9, 5)).updated_text(today),
            "Updated today at 9:05"
        );
        assert_eq!(
            FilterList::new("A", 1, at(20, 21, 40)).updated_text(today),
            "Updated yesterday at 21:40"
        );
        assert_eq!(
            FilterList::new("A", 1, at(18, 9, 5)).updated_text(today),
            "Updated 18 December at 9:05"
        );
        assert_eq!(
            FilterList::new("A", 0, None).updated_text(today),
            "Not downloaded yet"
        );
    }

    #[test]
    fn updating_brings_every_list_to_the_time_of_the_press() {
        let now = datetime(2026, 12, 21, 11, 20, 0, 0);
        let mut filters = Filters::undownloaded();
        assert_eq!(filters.lists().len(), 6);
        assert!(filters.lists().iter().all(|list| list.updated.is_none()));
        filters.update_all(now);
        assert!(filters.lists().iter().all(|list| list.updated == Some(now)));
    }
}
