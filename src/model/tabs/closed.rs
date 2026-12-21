//! Closing tabs, bringing them back, and taking one to another window.

use super::groups::Group;
use super::{Tab, Tabs};

/// A tab that was closed, with the place it had.
#[derive(Clone, Debug)]
pub struct Closing {
    pub tab: Tab,
    at: usize,
    group: Option<Group>,
}

impl Tabs {
    /// Closes a tab. The tab after it is shown in its place, or the one before
    /// when it was the last. Returns what can come back: an empty tab has
    /// nothing to come back to.
    pub fn close(&mut self, id: u64) -> Option<Closing> {
        let closing = self.closing(self.position(id)?);
        self.remove(id);
        if self.list.is_empty() {
            self.open(None);
        }
        closing
    }

    /// Closes many, the lowest first: they come back from the top.
    pub fn close_all(&mut self, ids: &[u64]) -> Vec<Closing> {
        let ids = ids.iter().rev();
        ids.filter_map(|id| self.close(*id)).collect()
    }

    /// What goes with the window when it is closed, in the same order.
    pub fn closings(&self) -> Vec<Closing> {
        let places = (0..self.list.len()).rev();
        places.filter_map(|at| self.closing(at)).collect()
    }

    fn closing(&self, at: usize) -> Option<Closing> {
        let mut tab = self.list[at].clone();
        tab.finish_load();
        let group = tab.group.and_then(|group| self.group(group)).cloned();
        let worth = tab.address.is_some() || tab.can_go_back();
        worth.then_some(Closing { tab, at, group })
    }

    pub fn others(&self, id: u64) -> Vec<u64> {
        self.ids(|tab| tab.id != id)
    }

    pub fn below(&self, id: u64) -> Vec<u64> {
        let from = self.position(id).map_or(self.list.len(), |at| at + 1);
        self.list[from..].iter().map(|tab| tab.id).collect()
    }

    pub(super) fn ids(&self, wanted: impl Fn(&Tab) -> bool) -> Vec<u64> {
        let tabs = self.list.iter().filter(|tab| wanted(tab));
        tabs.map(|tab| tab.id).collect()
    }

    /// A tab of this window comes back where it was, in the group it was in.
    pub fn reopen(&mut self, closing: Closing) {
        let Closing { mut tab, at, group } = closing;
        let at = at.min(self.list.len());
        tab.group = group.as_ref().map(|group| group.id);
        let at = match tab.group.and_then(|group| self.span(group)) {
            Some(span) => at.clamp(span.start, span.end),
            None => self.outside(at),
        };
        if let Some(group) = group.filter(|group| self.group(group.id).is_none()) {
            self.groups.push(group);
        }
        self.list.insert(at, tab);
        self.active = at;
    }

    /// A tab closed in another window opens next to the active one.
    pub fn adopt(&mut self, closing: Closing) {
        let mut tab = closing.tab;
        tab.id = self.next_id;
        self.insert(self.outside(self.active + 1), tab, None);
    }

    /// Takes a tab out for another window; the only tab stays.
    pub fn take(&mut self, id: u64) -> Option<Tab> {
        if self.list.len() == 1 {
            return None;
        }
        let mut tab = self.remove(id)?;
        tab.finish_load();
        Some(tab)
    }

    /// The tabs of a window that opens with a tab of another one.
    pub fn with(mut tab: Tab) -> Tabs {
        let mut tabs = Tabs::empty();
        tab.id = tabs.next_id;
        tabs.insert(0, tab, None);
        tabs
    }

    /// Takes a tab out of the list, which may be left empty, and shows another
    /// if it was the active one.
    fn remove(&mut self, id: u64) -> Option<Tab> {
        let at = self.position(id)?;
        let tab = self.list.remove(at);
        self.forget_empty_groups();
        if at < self.active {
            self.active -= 1;
        } else if at == self.active {
            // A tab folded away is shown only when there is no other.
            let seen = |at: &usize| !self.is_folded_away(*at);
            self.active = (at..self.list.len())
                .find(seen)
                .or_else(|| (0..at).rev().find(seen))
                .unwrap_or(at.min(self.list.len().saturating_sub(1)));
        }
        Some(tab)
    }

    /// `at`, or the end of the group it is in the middle of.
    pub(super) fn outside(&self, at: usize) -> usize {
        let group = |at: usize| self.list.get(at).and_then(|tab| tab.group);
        match (at.checked_sub(1).and_then(group), group(at)) {
            (Some(above), Some(below)) if above == below => {
                self.span(above).map_or(at, |span| span.end)
            }
            _ => at,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::groups::{Row, Spot};
    use super::super::{NEW_TAB, Page};
    use super::*;

    /// Five sites, the first shown, with the third and the fourth in a group.
    fn sites() -> (Tabs, Vec<u64>, u64) {
        let mut tabs = Tabs::empty();
        let ids: Vec<u64> = ["a", "b", "c", "d", "e"]
            .iter()
            .map(|name| tabs.open(Some(&format!("https://{name}.example/"))))
            .collect();
        let group = tabs.group_alone(ids[2]).unwrap();
        tabs.join_group(ids[3], group);
        tabs.activate(ids[0]);
        (tabs, ids, group)
    }

    fn list(tabs: &Tabs) -> String {
        tabs.list().iter().map(|tab| &tab.title[..1]).collect()
    }

    #[test]
    fn a_closed_tab_comes_back_where_it_was_with_its_history() {
        let (mut tabs, ids, _) = sites();
        tabs.get_mut(ids[1]).unwrap().go("https://b.example/two");
        let closing = tabs.close(ids[1]).unwrap();
        assert_eq!(list(&tabs), "acde");
        assert!(tabs.close(ids[1]).is_none(), "it is closed already");
        tabs.reopen(closing);
        assert_eq!(list(&tabs), "abcde");
        assert!(tabs.is_active(ids[1]));
        assert!(tabs.active().can_go_back());
    }

    #[test]
    fn an_empty_tab_has_nothing_to_come_back_to() {
        let mut tabs = Tabs::default();
        assert!(tabs.closings().is_empty());
        assert!(tabs.close(tabs.active().id).is_none());
        assert_eq!(tabs.active().title, NEW_TAB);
    }

    #[test]
    fn a_closed_group_comes_back_as_it_was() {
        let (mut tabs, _, group) = sites();
        tabs.group_mut(group).unwrap().name = "Boat".into();
        let closed = tabs.close_all(&tabs.members(group));
        assert_eq!(list(&tabs), "abe");
        assert_eq!(tabs.group(group), None);
        for closing in closed.into_iter().rev() {
            tabs.reopen(closing);
        }
        assert_eq!(list(&tabs), "abcde");
        assert_eq!(tabs.group(group).unwrap().name, "Boat");
        assert_eq!(tabs.members(group).len(), 2);
    }

    #[test]
    fn a_tab_without_a_group_does_not_come_back_into_one() {
        let (mut tabs, ids, group) = sites();
        let closing = tabs.close(ids[1]).unwrap();
        // The group stands around the place now.
        tabs.move_group(group, Spot::Before(Row::Tab(ids[0])));
        assert_eq!(list(&tabs), "cdae");
        tabs.reopen(closing);
        assert_eq!(list(&tabs), "cdbae");
        assert_eq!(tabs.group_of(ids[1]), None);
    }

    #[test]
    fn others_and_those_below_are_closed_from_the_bottom() {
        let (mut tabs, ids, _) = sites();
        let below = tabs.close_all(&tabs.below(ids[2]));
        assert_eq!(list(&tabs), "abc");
        let closed: Vec<u64> = below.iter().map(|closing| closing.tab.id).collect();
        assert_eq!(closed, [ids[4], ids[3]]);
        assert_eq!(tabs.close_all(&tabs.others(ids[1])).len(), 2);
        assert_eq!(list(&tabs), "b");
        assert!(tabs.is_active(ids[1]));
        assert!(tabs.below(99).is_empty());
    }

    #[test]
    fn a_closed_window_leaves_its_tabs_to_another() {
        let (tabs, _, _) = sites();
        let mut left = tabs.closings();
        assert_eq!(left.len(), 5);
        let (mut other, ids, group) = sites();
        other.activate(ids[2]);
        other.adopt(left.pop().unwrap());
        assert_eq!(
            list(&other),
            "abcdae",
            "not into the group it opens next to"
        );
        assert_eq!(other.active().group, None);
        assert_eq!(other.members(group).len(), 2);
        let unique: std::collections::HashSet<u64> = other.list().iter().map(|t| t.id).collect();
        assert_eq!(unique.len(), 6);
    }

    #[test]
    fn closing_passes_by_what_is_folded() {
        let (mut tabs, ids, group) = sites();
        tabs.group_mut(group).unwrap().folded = true;
        tabs.activate(ids[1]);
        tabs.close(ids[1]);
        assert!(tabs.is_active(ids[4]));
        tabs.close(ids[4]);
        assert!(tabs.is_active(ids[0]));
        tabs.close(ids[0]);
        assert!(tabs.is_active(ids[2]), "nothing else is left");
    }

    #[test]
    fn a_tab_moves_to_a_window_of_its_own_and_the_only_one_stays() {
        let (mut tabs, ids, group) = sites();
        tabs.get_mut(ids[2]).unwrap().begin_load(Page::NoPicture);
        let tab = tabs.take(ids[2]).unwrap();
        assert_eq!(list(&tabs), "abde");
        assert_eq!(tabs.members(group), [ids[3]]);
        let mut other = Tabs::with(tab);
        assert_eq!(other.active().title, "c.example");
        assert!(!other.active().is_loading());
        assert_eq!(other.group_of(0), None);
        assert_eq!(other.take(0), None);
        assert_eq!(other.open(None), 1);
    }
}
