//! Groups of tabs and the order of the column (spec 9.1). The tabs of a group
//! always stand together, and a group without tabs is gone.

use super::{Tab, Tabs};
use std::ops::Range;

/// The colour of a group; what each looks like is in the theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroupColour {
    Blue,
    Teal,
    Green,
    Yellow,
    Orange,
    Red,
    Pink,
    Violet,
}

impl GroupColour {
    pub const ALL: [GroupColour; 8] = [
        GroupColour::Blue,
        GroupColour::Teal,
        GroupColour::Green,
        GroupColour::Yellow,
        GroupColour::Orange,
        GroupColour::Red,
        GroupColour::Pink,
        GroupColour::Violet,
    ];

    pub fn name(self) -> &'static str {
        match self {
            GroupColour::Blue => "Blue",
            GroupColour::Teal => "Teal",
            GroupColour::Green => "Green",
            GroupColour::Yellow => "Yellow",
            GroupColour::Orange => "Orange",
            GroupColour::Red => "Red",
            GroupColour::Pink => "Pink",
            GroupColour::Violet => "Violet",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub id: u64,
    /// Empty until the user names it.
    pub name: String,
    pub colour: GroupColour,
    /// Its tabs are not shown, except the active one.
    pub folded: bool,
}

/// A row of the column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    /// The heading of a group.
    Group(u64),
    Tab(u64),
}

/// Where a dragged row goes when it is let go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    Before(Row),
    After(Row),
    /// On a tab: both make a group. On a heading: into its group.
    Onto(Row),
}

impl Spot {
    pub fn row(self) -> Row {
        let (Spot::Before(row) | Spot::After(row) | Spot::Onto(row)) = self;
        row
    }
}

impl Tabs {
    pub fn group(&self, id: u64) -> Option<&Group> {
        self.groups.iter().find(|group| group.id == id)
    }

    pub fn group_mut(&mut self, id: u64) -> Option<&mut Group> {
        self.groups.iter_mut().find(|group| group.id == id)
    }

    /// The groups in the order of the column.
    pub fn groups(&self) -> impl Iterator<Item = &Group> {
        self.rows().into_iter().filter_map(|row| match row {
            Row::Group(id) => self.group(id),
            Row::Tab(_) => None,
        })
    }

    pub fn group_of(&self, tab: u64) -> Option<u64> {
        self.list[self.position(tab)?].group
    }

    /// The tabs of a group, top to bottom.
    pub fn members(&self, group: u64) -> Vec<u64> {
        self.ids(|tab| tab.group == Some(group))
    }

    /// Where the tabs of a group stand in the list.
    pub(super) fn span(&self, group: u64) -> Option<Range<usize>> {
        let inside = |tab: &Tab| tab.group == Some(group);
        let first = self.list.iter().position(inside)?;
        let last = self.list.iter().rposition(inside)?;
        Some(first..last + 1)
    }

    /// The rows of the column, top to bottom.
    pub fn rows(&self) -> Vec<Row> {
        let mut rows = Vec::new();
        let mut above = None;
        for (at, tab) in self.list.iter().enumerate() {
            if let Some(group) = tab.group.filter(|_| tab.group != above) {
                rows.push(Row::Group(group));
            }
            above = tab.group;
            if self.is_shown(at) {
                rows.push(Row::Tab(tab.id));
            }
        }
        rows
    }

    /// A folded group shows only the active tab.
    fn is_shown(&self, at: usize) -> bool {
        at == self.active || !self.is_folded_away(at)
    }

    pub(super) fn is_folded_away(&self, at: usize) -> bool {
        self.list[at]
            .group
            .and_then(|group| self.group(group))
            .is_some_and(|group| group.folded)
    }

    /// The positions of the tabs that are shown.
    pub(super) fn shown(&self) -> Vec<usize> {
        (0..self.list.len())
            .filter(|at| self.is_shown(*at))
            .collect()
    }

    /// Makes a group of one tab, with the first colour no other group of the
    /// window has.
    pub fn group_alone(&mut self, tab: u64) -> Option<u64> {
        self.leave_group(tab);
        let at = self.position(tab)?;
        let group = self.new_group();
        self.list[at].group = Some(group);
        Some(group)
    }

    /// The tab becomes the last of `group`.
    pub fn join_group(&mut self, tab: u64, group: u64) {
        if self.group_of(tab) != Some(group) {
            self.replace(tab, |tabs| (tabs.span(group).map(|s| s.end), Some(group)));
        }
    }

    /// The tab stands right after the group it was in.
    pub fn leave_group(&mut self, tab: u64) {
        if let Some(group) = self.group_of(tab) {
            self.replace(tab, |tabs| (tabs.span(group).map(|s| s.end), None));
        }
    }

    /// The group is gone and its tabs stay where they are.
    pub fn ungroup(&mut self, group: u64) {
        for tab in &mut self.list {
            if tab.group == Some(group) {
                tab.group = None;
            }
        }
        self.forget_empty_groups();
    }

    /// Moves a tab to `spot`. Returns the group this made, if it made one.
    pub fn move_tab(&mut self, tab: u64, spot: Spot) -> Option<u64> {
        match (spot, spot.row()) {
            (_, Row::Tab(other)) if other == tab => None,
            (Spot::Onto(_), Row::Tab(other)) if self.group_of(other).is_none() => {
                let group = self.group_alone(other)?;
                self.join_group(tab, group);
                Some(group)
            }
            (_, Row::Tab(other)) => {
                let below = usize::from(!matches!(spot, Spot::Before(_)));
                self.replace(tab, |tabs| match tabs.position(other) {
                    Some(at) => (Some(at + below), tabs.list[at].group),
                    None => (None, None),
                });
                None
            }
            (_, Row::Group(group)) => {
                // The tabs of a folded group are not seen: a new one is the last.
                let folded = self.group(group)?.folded;
                self.replace(tab, |tabs| {
                    let span = tabs.span(group);
                    match spot {
                        Spot::Before(_) => (span.map(|s| s.start), None),
                        Spot::After(_) => (span.map(|s| s.end), None),
                        Spot::Onto(_) => {
                            let at = span.map(|s| if folded { s.end } else { s.start });
                            (at, Some(group))
                        }
                    }
                });
                None
            }
        }
    }

    /// Moves a whole group to `spot`; it never lands inside another group.
    pub fn move_group(&mut self, group: u64, spot: Spot) {
        let row = spot.row();
        let other = match row {
            Row::Group(other) => Some(other),
            Row::Tab(tab) => self.group_of(tab),
        };
        if other == Some(group) {
            return;
        }
        let active = self.active().id;
        let (moved, rest): (Vec<Tab>, Vec<Tab>) = std::mem::take(&mut self.list)
            .into_iter()
            .partition(|tab| tab.group == Some(group));
        self.list = rest;
        let target = match (other, row) {
            (Some(other), _) => self.span(other),
            (None, Row::Tab(tab)) => self.position(tab).map(|at| at..at + 1),
            (None, Row::Group(_)) => None,
        };
        let at = match (target, spot) {
            (Some(target), Spot::Before(_)) => target.start,
            (Some(target), _) => target.end,
            (None, _) => self.list.len(),
        };
        self.list.splice(at..at, moved);
        self.activate(active);
    }

    /// Takes a tab out and puts it where `to` says, asked about the list
    /// without it; `None` is where it was.
    fn replace(&mut self, id: u64, to: impl FnOnce(&Tabs) -> (Option<usize>, Option<u64>)) {
        let active = self.active().id;
        let Some(from) = self.position(id) else {
            return;
        };
        let mut tab = self.list.remove(from);
        let (at, group) = to(self);
        tab.group = group;
        self.list.insert(at.unwrap_or(from), tab);
        self.forget_empty_groups();
        self.activate(active);
    }

    fn new_group(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        let taken = |colour: &GroupColour| self.groups.iter().any(|group| group.colour == *colour);
        let colour = GroupColour::ALL
            .into_iter()
            .find(|colour| !taken(colour))
            .unwrap_or(GroupColour::ALL[self.groups.len() % GroupColour::ALL.len()]);
        self.groups.push(Group {
            id,
            name: String::new(),
            colour,
            folded: false,
        });
        id
    }

    pub(super) fn forget_empty_groups(&mut self) {
        let list = &self.list;
        self.groups
            .retain(|group| list.iter().any(|tab| tab.group == Some(group.id)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tabs named by letters: in "ab(cd)e" the tabs "c" and "d" are a group.
    /// The first tab is active.
    fn tabs(text: &str) -> Tabs {
        let mut tabs = Tabs::empty();
        let mut group = None;
        for sign in text.chars() {
            match sign {
                '(' => group = Some(tabs.new_group()),
                ')' => group = None,
                name => {
                    let id = tabs.open(None);
                    let tab = tabs.get_mut(id).unwrap();
                    tab.title = name.to_string();
                    tab.group = group;
                }
            }
        }
        tabs.active = 0;
        tabs
    }

    /// The same, written back.
    fn text(tabs: &Tabs) -> String {
        let mut text = String::new();
        let mut above = None;
        for tab in tabs.list() {
            if tab.group != above {
                text.extend(above.map(|_| ')'));
                text.extend(tab.group.map(|_| '('));
            }
            above = tab.group;
            text.push_str(&tab.title);
        }
        text.extend(above.map(|_| ')'));
        text
    }

    fn id(tabs: &Tabs, name: &str) -> u64 {
        let tab = tabs.list().iter().find(|tab| tab.title == name);
        tab.expect(name).id
    }

    /// The group the tab `name` is in.
    fn around(tabs: &Tabs, name: &str) -> u64 {
        tabs.group_of(id(tabs, name)).expect(name)
    }

    /// `before` with the tab `name` moved to the spot at `other`.
    fn moved(before: &str, name: &str, spot: fn(Row) -> Spot, other: &str) -> String {
        let mut tabs = tabs(before);
        let active = tabs.active().id;
        let row = Row::Tab(id(&tabs, other));
        tabs.move_tab(id(&tabs, name), spot(row));
        assert!(tabs.is_active(active), "the page in front stays");
        text(&tabs)
    }

    /// The same, at the heading of the group that `other` is in.
    fn moved_to_heading(before: &str, name: &str, spot: fn(Row) -> Spot, other: &str) -> String {
        let mut tabs = tabs(before);
        let row = Row::Group(around(&tabs, other));
        tabs.move_tab(id(&tabs, name), spot(row));
        text(&tabs)
    }

    #[test]
    fn a_tab_moves_before_and_after_another() {
        assert_eq!(moved("abcd", "a", Spot::After, "c"), "bcad");
        assert_eq!(moved("abcd", "d", Spot::Before, "a"), "dabc");
        assert_eq!(moved("abcd", "b", Spot::Before, "c"), "abcd");
        assert_eq!(moved("abcd", "b", Spot::Onto, "b"), "abcd");
    }

    #[test]
    fn a_tab_next_to_one_of_a_group_is_in_the_group() {
        assert_eq!(moved("a(bc)d", "a", Spot::After, "b"), "(bac)d");
        assert_eq!(moved("a(bc)d", "d", Spot::Before, "b"), "a(dbc)");
        assert_eq!(moved("a(bc)d", "c", Spot::Before, "b"), "a(cb)d");
        assert_eq!(moved("a(bc)d", "b", Spot::Before, "d"), "a(c)bd");
        assert_eq!(moved("a(b)c", "b", Spot::After, "c"), "acb");
    }

    #[test]
    fn a_tab_on_a_tab_makes_a_group_and_on_a_grouped_one_joins_it() {
        let mut tabs = tabs("abcd");
        let (a, c) = (id(&tabs, "a"), id(&tabs, "c"));
        let made = tabs.move_tab(a, Spot::Onto(Row::Tab(c)));
        assert_eq!(text(&tabs), "b(ca)d");
        assert_eq!(made, tabs.group_of(a));
        assert_eq!(tabs.group(made.unwrap()).unwrap().name, "");
        let d = id(&tabs, "d");
        assert_eq!(tabs.move_tab(d, Spot::Onto(Row::Tab(c))), None);
        assert_eq!(text(&tabs), "b(cda)");
    }

    #[test]
    fn the_heading_takes_a_tab_into_its_group_or_beside_it() {
        assert_eq!(moved_to_heading("a(bc)d", "d", Spot::Onto, "b"), "a(dbc)");
        assert_eq!(moved_to_heading("a(bc)d", "d", Spot::Before, "b"), "ad(bc)");
        assert_eq!(moved_to_heading("a(bc)d", "a", Spot::After, "b"), "(bc)ad");
        assert_eq!(moved_to_heading("a(bc)d", "b", Spot::Before, "c"), "ab(c)d");
        assert_eq!(moved_to_heading("a(b)c", "b", Spot::Before, "b"), "abc");
        assert_eq!(moved_to_heading("a(b)c", "b", Spot::Onto, "b"), "a(b)c");
        let mut tabs = tabs("a(bc)d");
        let group = around(&tabs, "b");
        tabs.group_mut(group).unwrap().folded = true;
        tabs.move_tab(id(&tabs, "a"), Spot::Onto(Row::Group(group)));
        assert_eq!(text(&tabs), "(bca)d", "the last of a folded group");
    }

    #[test]
    fn a_group_moves_whole_and_never_into_another() {
        let moved = |spot: fn(Row) -> Spot, heading: bool, other: &str| {
            let mut tabs = tabs("a(bc)d(ef)g");
            let group = around(&tabs, "b");
            let row = if heading {
                Row::Group(around(&tabs, other))
            } else {
                Row::Tab(id(&tabs, other))
            };
            tabs.move_group(group, spot(row));
            assert_eq!(tabs.active().title, "a");
            text(&tabs)
        };
        assert_eq!(moved(Spot::Before, false, "a"), "(bc)ad(ef)g");
        assert_eq!(moved(Spot::After, false, "g"), "ad(ef)g(bc)");
        assert_eq!(moved(Spot::After, false, "e"), "ad(ef)(bc)g");
        assert_eq!(moved(Spot::Before, true, "e"), "ad(bc)(ef)g");
        assert_eq!(moved(Spot::Before, false, "c"), "a(bc)d(ef)g");
        assert_eq!(moved(Spot::After, true, "b"), "a(bc)d(ef)g");
    }

    #[test]
    fn a_tab_is_grouped_alone_joins_and_leaves() {
        let mut tabs = tabs("a(bcd)e(f)");
        let (c, f) = (id(&tabs, "c"), id(&tabs, "f"));
        let made = tabs.group_alone(c).unwrap();
        assert_eq!(text(&tabs), "a(bd)(c)e(f)");
        assert_eq!(tabs.group(made).unwrap().colour, GroupColour::Green);
        tabs.join_group(f, made);
        assert_eq!(text(&tabs), "a(bd)(cf)e");
        tabs.join_group(c, made);
        assert_eq!(text(&tabs), "a(bd)(cf)e", "it is there already");
        tabs.leave_group(c);
        assert_eq!(text(&tabs), "a(bd)(f)ce");
        tabs.leave_group(f);
        assert_eq!(text(&tabs), "a(bd)fce");
        assert_eq!(tabs.group(made), None, "a group without tabs is gone");
        tabs.ungroup(around(&tabs, "b"));
        assert_eq!(text(&tabs), "abdfce");
        assert_eq!(tabs.groups().count(), 0);
    }

    #[test]
    fn a_new_group_has_a_colour_no_other_has_while_there_are_any() {
        let mut tabs = tabs("abcdefghi");
        for tab in 0..9 {
            tabs.group_alone(tab);
        }
        let colours: Vec<_> = tabs.groups().map(|group| group.colour).collect();
        assert_eq!(colours[..8], GroupColour::ALL);
        assert_eq!(colours[8], GroupColour::Blue);
        let names: std::collections::HashSet<_> =
            GroupColour::ALL.iter().map(|c| c.name()).collect();
        assert_eq!(names.len(), 8);
    }

    #[test]
    fn a_folded_group_shows_its_heading_and_the_active_tab() {
        let mut tabs = tabs("a(bcd)e");
        let group = around(&tabs, "b");
        let (a, c, e) = (id(&tabs, "a"), id(&tabs, "c"), id(&tabs, "e"));
        assert_eq!(tabs.rows().len(), 6);
        tabs.group_mut(group).unwrap().folded = true;
        let heading = Row::Group(group);
        assert_eq!(tabs.rows(), [Row::Tab(a), heading, Row::Tab(e)]);
        tabs.activate_next();
        assert!(tabs.is_active(e), "the keys pass by what is folded");
        tabs.activate_previous();
        assert!(tabs.is_active(a));
        tabs.activate_number(2);
        assert!(tabs.is_active(e));
        tabs.activate(c);
        assert_eq!(
            tabs.rows(),
            [Row::Tab(a), heading, Row::Tab(c), Row::Tab(e)]
        );
    }

    #[test]
    fn a_new_tab_knows_its_group() {
        let mut tabs = tabs("a(bc)d");
        let group = around(&tabs, "b");
        tabs.activate(id(&tabs, "b"));
        tabs.open(Some("https://site.example/"));
        assert_eq!(tabs.active_position(), 2);
        assert_eq!(tabs.active().group, Some(group), "a site joins the group");
        tabs.open(Some("anticenter://history"));
        assert_eq!(tabs.active_position(), 4);
        assert_eq!(tabs.active().group, None, "a page of the browser does not");
        tabs.open_below(id(&tabs, "b"));
        assert_eq!(tabs.active_position(), 2);
        assert_eq!(tabs.active().group, Some(group));
        tabs.group_mut(group).unwrap().folded = true;
        tabs.open_in(group);
        assert_eq!(tabs.active_position(), 5);
        assert_eq!(tabs.active().group, Some(group));
        assert!(!tabs.group(group).unwrap().folded);
        tabs.active_mut().zoom = 150;
        tabs.duplicate(tabs.active().id);
        assert_eq!(tabs.active_position(), 6);
        assert_eq!(
            (tabs.active().zoom, tabs.active().group),
            (150, Some(group))
        );
    }
}
