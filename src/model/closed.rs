//! The tabs closed in the last 24 hours (AC36). All usual windows share one
//! list; a private window keeps its own, which goes with it.

use super::history::Span;
use super::tabs::closed::Closing;
use super::tabs::host;
use jiff::ToSpan as _;
use jiff::civil::DateTime;

#[derive(Clone, Debug)]
pub struct ClosedTab {
    pub id: u64,
    pub closing: Closing,
    /// The number of the window it was closed in: there it comes back to its
    /// place and to its group.
    pub window: u64,
    pub at: DateTime,
}

#[derive(Clone, Debug, Default)]
pub struct ClosedTabs {
    /// The last closed is the last.
    list: Vec<ClosedTab>,
    next_id: u64,
}

impl ClosedTabs {
    pub fn add(&mut self, closings: Vec<Closing>, window: u64, now: DateTime) {
        self.list.retain(|tab| is_recent(tab.at, now));
        for closing in closings {
            self.list.push(ClosedTab {
                id: self.next_id,
                closing,
                window,
                at: now,
            });
            self.next_id += 1;
        }
    }

    /// Those of the last 24 hours, the last closed first.
    pub fn recent(&self, now: DateTime) -> Vec<&ClosedTab> {
        let tabs = self.list.iter().rev();
        tabs.filter(|tab| is_recent(tab.at, now)).collect()
    }

    /// Takes a tab out of the list to open it again.
    pub fn take(&mut self, id: u64) -> Option<ClosedTab> {
        let at = self.list.iter().position(|tab| tab.id == id)?;
        Some(self.list.remove(at))
    }

    /// Goes with the history: a closed tab is a trace of a visit too.
    pub fn clear(&mut self, span: Span, now: DateTime) {
        self.list.retain(|tab| !span.reaches(tab.at, now));
    }

    pub fn forget_site(&mut self, site: &str) {
        let address = |tab: &ClosedTab| tab.closing.tab.address.clone().unwrap_or_default();
        self.list.retain(|tab| host(&address(tab)) != site);
    }
}

fn is_recent(at: DateTime, now: DateTime) -> bool {
    now.checked_sub(24.hours()).is_ok_and(|from| at >= from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::tabs::Tabs;
    use jiff::civil::datetime;

    const NOON: DateTime = datetime(2026, 12, 21, 12, 0, 0, 0);

    /// Closes a tab with a site named `name` at `at`.
    fn close(closed: &mut ClosedTabs, name: &str, at: DateTime) {
        let mut tabs = Tabs::default();
        let id = tabs.open(Some(&format!("https://{name}.example/")));
        closed.add(tabs.close(id).into_iter().collect(), 1, at);
    }

    fn names(closed: &ClosedTabs, now: DateTime) -> Vec<&str> {
        let tabs = closed.recent(now).into_iter();
        tabs.map(|tab| &*tab.closing.tab.title).collect()
    }

    #[test]
    fn the_last_closed_is_the_first_and_none_is_older_than_a_day() {
        let mut closed = ClosedTabs::default();
        assert!(closed.recent(NOON).is_empty());
        close(&mut closed, "old", datetime(2026, 12, 20, 11, 59, 0, 0));
        close(&mut closed, "edge", datetime(2026, 12, 20, 12, 0, 0, 0));
        close(&mut closed, "new", datetime(2026, 12, 21, 9, 0, 0, 0));
        assert_eq!(names(&closed, NOON), ["new.example", "edge.example"]);
        let evening = datetime(2026, 12, 21, 18, 0, 0, 0);
        assert_eq!(names(&closed, evening), ["new.example"]);
        close(&mut closed, "last", evening);
        assert_eq!(closed.list.len(), 2, "the old ones are forgotten for good");
    }

    #[test]
    fn a_tab_is_taken_once() {
        let mut closed = ClosedTabs::default();
        for name in ["one", "two", "three"] {
            close(&mut closed, name, NOON);
        }
        let id = closed.recent(NOON)[1].id;
        assert_eq!(closed.take(id).unwrap().closing.tab.title, "two.example");
        assert!(closed.take(id).is_none());
        assert_eq!(names(&closed, NOON), ["three.example", "one.example"]);
    }

    #[test]
    fn it_is_cleared_with_the_history() {
        let mut closed = ClosedTabs::default();
        close(&mut closed, "early", datetime(2026, 12, 21, 9, 0, 0, 0));
        close(&mut closed, "late", datetime(2026, 12, 21, 11, 30, 0, 0));
        closed.clear(Span::LastHour, NOON);
        assert_eq!(names(&closed, NOON), ["early.example"]);
        closed.clear(Span::Everything, NOON);
        assert!(closed.recent(NOON).is_empty());
    }
}
