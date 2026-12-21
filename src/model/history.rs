//! The pages visited, newest first.

use super::tabs::host;
use jiff::ToSpan;
use jiff::civil::{Date, DateTime};

/// A page in a list of the profile: the history, a bookmark folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub title: String,
    pub address: String,
}

impl Entry {
    pub fn new(title: &str, address: &str) -> Entry {
        Entry {
            title: title.into(),
            address: address.into(),
        }
    }

    /// Every word of `query` stands in the title or in the address, in any
    /// case: what the address field and the pages of lists search by.
    pub fn matches(&self, query: &str) -> bool {
        let title = self.title.to_lowercase();
        let address = self.address.to_lowercase();
        query
            .to_lowercase()
            .split_whitespace()
            .all(|word| title.contains(word) || address.contains(word))
    }
}

/// One visit of a page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Visit {
    pub id: u64,
    pub entry: Entry,
    pub at: DateTime,
}

/// What "Clear history" can reach back to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Span {
    LastHour,
    Today,
    LastWeek,
    Everything,
}

impl Span {
    pub const ALL: [Span; 4] = [
        Span::LastHour,
        Span::Today,
        Span::LastWeek,
        Span::Everything,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Span::LastHour => "The last hour",
            Span::Today => "Today",
            Span::LastWeek => "The last 7 days",
            Span::Everything => "Everything",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Span::LastHour => "last-hour",
            Span::Today => "today",
            Span::LastWeek => "last-week",
            Span::Everything => "everything",
        }
    }

    /// Whether what happened at `at` is inside the span that ends at `now`.
    pub(super) fn reaches(self, at: DateTime, now: DateTime) -> bool {
        match self {
            Span::LastHour => now.checked_sub(1.hour()).is_ok_and(|from| at >= from),
            Span::Today => at.date() == now.date(),
            Span::LastWeek => now.checked_sub(7.days()).is_ok_and(|from| at >= from),
            Span::Everything => true,
        }
    }
}

/// The visits of one day, newest first.
#[derive(Debug)]
pub struct Day<'a> {
    pub date: Date,
    pub visits: Vec<&'a Visit>,
}

#[derive(Clone, Debug, Default)]
pub struct History {
    visits: Vec<Visit>,
    next_id: u64,
}

impl History {
    /// `visits` come newest first.
    pub fn from_visits(visits: Vec<(Entry, DateTime)>) -> History {
        let mut history = History::default();
        for (entry, at) in visits {
            history.push(entry, at);
        }
        history
    }

    fn push(&mut self, entry: Entry, at: DateTime) {
        self.visits.push(Visit {
            id: self.next_id,
            entry,
            at,
        });
        self.next_id += 1;
    }

    #[cfg(test)]
    pub fn visits(&self) -> &[Visit] {
        &self.visits
    }

    pub fn is_empty(&self) -> bool {
        self.visits.is_empty()
    }

    /// The entry of every visit, newest first.
    pub fn entries(&self) -> impl Iterator<Item = &Entry> {
        self.visits.iter().map(|visit| &visit.entry)
    }

    pub fn title_of(&self, address: &str) -> Option<&str> {
        self.entries()
            .find(|entry| entry.address == address)
            .map(|entry| &*entry.title)
    }

    /// A page seen again right after itself, as a reload is, stays one visit
    /// with the new time; any other visit stands at the top.
    pub fn visit(&mut self, title: &str, address: &str, at: DateTime) {
        match self.visits.first_mut() {
            Some(last) if last.entry.address == address => {
                last.entry.title = title.into();
                last.at = at;
            }
            _ => {
                let id = self.next_id;
                self.next_id += 1;
                self.visits.insert(
                    0,
                    Visit {
                        id,
                        entry: Entry::new(title, address),
                        at,
                    },
                );
            }
        }
    }

    pub fn remove(&mut self, id: u64) {
        self.visits.retain(|visit| visit.id != id);
    }

    /// Forgets the visits inside `span` and says how many were.
    pub fn clear(&mut self, span: Span, now: DateTime) -> usize {
        let before = self.visits.len();
        self.visits.retain(|visit| !span.reaches(visit.at, now));
        before - self.visits.len()
    }

    /// Forgets the visits before `from`.
    pub fn trim(&mut self, from: DateTime) {
        self.visits.retain(|visit| visit.at >= from);
    }

    pub fn forget_site(&mut self, site: &str) {
        self.visits
            .retain(|visit| host(&visit.entry.address) != site);
    }

    /// The visits that match `query`, grouped by their day.
    pub fn days(&self, query: &str) -> Vec<Day<'_>> {
        let mut days: Vec<Day> = Vec::new();
        for visit in self
            .visits
            .iter()
            .filter(|visit| visit.entry.matches(query))
        {
            let date = visit.at.date();
            match days.last_mut() {
                Some(day) if day.date == date => day.visits.push(visit),
                _ => days.push(Day {
                    date,
                    visits: vec![visit],
                }),
            }
        }
        days
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::datetime;

    const NOW: DateTime = datetime(2026, 12, 21, 11, 20, 0, 0);

    fn at(day: i8, hour: i8, minute: i8) -> DateTime {
        datetime(2026, 12, day, hour, minute, 0, 0)
    }

    fn history() -> History {
        History::from_visits(vec![
            (Entry::new("Night sky", "https://night-sky.example/a"), NOW),
            (
                Entry::new("Harbor docs", "https://harbor.example/"),
                at(21, 10, 40),
            ),
            (
                Entry::new("Borscht", "https://kitchen.example/borscht"),
                at(21, 8, 5),
            ),
            (
                Entry::new("Train", "https://trains.example/"),
                at(20, 18, 30),
            ),
            (
                Entry::new("Night sky", "https://night-sky.example/a"),
                at(18, 21, 0),
            ),
            (
                Entry::new("Old forum", "http://old-forum.example/"),
                at(14, 11, 0),
            ),
        ])
    }

    fn titles(history: &History) -> Vec<&str> {
        history.entries().map(|entry| &*entry.title).collect()
    }

    #[test]
    fn the_newest_visit_is_first() {
        let mut history = History::default();
        history.visit("One", "https://one.example/", at(20, 9, 0));
        history.visit("Two", "https://two.example/", at(21, 9, 0));
        assert_eq!(titles(&history), ["Two", "One"]);
        assert_eq!(history.visits()[0].at, at(21, 9, 0));
    }

    #[test]
    fn a_page_seen_again_after_another_stands_twice_but_a_reload_stands_once() {
        let mut history = History::default();
        history.visit("One", "https://one.example/", at(21, 9, 0));
        history.visit("Two", "https://two.example/", at(21, 9, 5));
        history.visit("One again", "https://one.example/", at(21, 9, 10));
        assert_eq!(history.visits().len(), 3);
        history.visit("One once more", "https://one.example/", at(21, 9, 11));
        assert_eq!(history.visits().len(), 3);
        assert_eq!(history.visits()[0].entry.title, "One once more");
        assert_eq!(history.visits()[0].at, at(21, 9, 11));
    }

    #[test]
    fn a_title_is_found_by_address() {
        let history = history();
        assert_eq!(
            history.title_of("https://harbor.example/"),
            Some("Harbor docs")
        );
        assert_eq!(history.title_of("https://nowhere.example/"), None);
    }

    #[test]
    fn an_entry_matches_when_every_word_is_in_its_title_or_address() {
        let entry = Entry::new("Borscht with pears", "https://Kitchen.example/recipes");
        assert!(entry.matches(""));
        assert!(entry.matches("BORSCHT kitchen"));
        assert!(entry.matches("  pears   recipes "));
        assert!(!entry.matches("borscht tomato"));
    }

    #[test]
    fn the_days_group_the_visits_and_keep_their_order() {
        let history = history();
        let days = history.days("");
        let counts: Vec<(Date, usize)> = days
            .iter()
            .map(|day| (day.date, day.visits.len()))
            .collect();
        assert_eq!(
            counts,
            [
                (jiff::civil::date(2026, 12, 21), 3),
                (jiff::civil::date(2026, 12, 20), 1),
                (jiff::civil::date(2026, 12, 18), 1),
                (jiff::civil::date(2026, 12, 14), 1),
            ]
        );
        assert_eq!(days[0].visits[2].entry.title, "Borscht");
    }

    #[test]
    fn a_search_keeps_the_days_of_what_it_found_and_drops_the_empty_ones() {
        let history = history();
        let days = history.days("night sky");
        let counts: Vec<usize> = days.iter().map(|day| day.visits.len()).collect();
        assert_eq!(counts, [1, 1]);
        assert!(history.days("tomato").is_empty());
        assert_eq!(history.days("OLD").len(), 1);
    }

    #[test]
    fn a_visit_is_removed_by_its_id_and_the_others_stay() {
        let mut history = history();
        let id = history.visits()[1].id;
        history.remove(id);
        assert_eq!(history.visits().len(), 5);
        assert!(history.title_of("https://harbor.example/").is_none());
        history.remove(999);
        assert_eq!(history.visits().len(), 5);
    }

    #[test]
    fn the_last_hour_reaches_back_exactly_one_hour() {
        let mut history = history();
        assert_eq!(history.clear(Span::LastHour, NOW), 2);
        assert_eq!(history.visits().len(), 4);
        assert_eq!(history.visits()[0].entry.title, "Borscht");
        let mut edge = History::from_visits(vec![
            (
                Entry::new("Just inside", "https://a.example/"),
                at(21, 10, 20),
            ),
            (
                Entry::new("Just outside", "https://b.example/"),
                at(21, 10, 19),
            ),
        ]);
        assert_eq!(edge.clear(Span::LastHour, NOW), 1);
        assert_eq!(edge.visits()[0].entry.title, "Just outside");
    }

    #[test]
    fn today_reaches_back_to_midnight() {
        let mut history = history();
        assert_eq!(history.clear(Span::Today, NOW), 3);
        assert_eq!(history.visits().len(), 3);
    }

    #[test]
    fn the_last_week_reaches_back_seven_days_over_a_month_and_a_year() {
        let mut history = history();
        assert_eq!(history.clear(Span::LastWeek, NOW), 5);
        assert_eq!(titles(&history), ["Old forum"]);
        let new_year = datetime(2027, 1, 2, 9, 0, 0, 0);
        let mut across = History::from_visits(vec![
            (
                Entry::new("Inside", "https://a.example/"),
                datetime(2026, 12, 26, 9, 0, 0, 0),
            ),
            (
                Entry::new("Outside", "https://b.example/"),
                datetime(2026, 12, 25, 8, 59, 0, 0),
            ),
        ]);
        assert_eq!(across.clear(Span::LastWeek, new_year), 1);
        assert_eq!(across.visits()[0].entry.title, "Outside");
    }

    #[test]
    fn everything_leaves_nothing_and_clearing_again_removes_nothing() {
        let mut history = history();
        assert_eq!(history.clear(Span::Everything, NOW), 6);
        assert!(history.is_empty());
        assert_eq!(history.clear(Span::Everything, NOW), 0);
    }

    #[test]
    fn every_span_has_its_words_and_its_name_for_tests() {
        let labels: Vec<_> = Span::ALL.iter().map(|span| span.label()).collect();
        assert_eq!(
            labels,
            ["The last hour", "Today", "The last 7 days", "Everything"]
        );
        let ids: std::collections::HashSet<_> = Span::ALL.iter().map(|span| span.id()).collect();
        assert_eq!(ids.len(), 4);
    }
}
