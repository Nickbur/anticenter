//! What the right button opens in the tab column: the menu of a tab and the
//! editor of a group (AC34).

use super::{Over, frame};
use crate::model::tabs::Sound;
use crate::model::tabs::groups::GroupColour;
use crate::ui::command::{Command, MAIN};
use crate::ui::theme::{hsla, palette};
use crate::ui::windows::{self, Kind};
use crate::ui::{Browser, drawing, hint, text_field};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Item {
    NewBelow,
    Reload,
    Duplicate,
    NewGroup,
    Join(u64),
    Leave,
    NewWindow,
    Sleep,
    /// Silences the tab, or, when it is silenced, lets it be heard.
    Mute {
        muted: bool,
    },
    Close,
    CloseBelow,
    CloseOthers,
    Reopen,
}

/// What the editor of a group does besides its name and its colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum GroupItem {
    NewTab,
    Ungroup,
    Close,
}

impl GroupItem {
    const ALL: [GroupItem; 3] = [GroupItem::NewTab, GroupItem::Ungroup, GroupItem::Close];

    fn words(self) -> (&'static str, &'static str) {
        match self {
            GroupItem::NewTab => ("group-new-tab", "New tab in this group"),
            GroupItem::Ungroup => ("group-ungroup", "Ungroup"),
            GroupItem::Close => ("group-close", "Close group"),
        }
    }
}

impl Browser {
    /// Opens a popover of the tab column with its corner at `at`.
    pub(in crate::ui) fn open_at(
        &mut self,
        over: Over,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.over_at = at;
        if let Over::Group(id) = over {
            self.edit_group(id, at, window, cx);
        } else {
            self.open_over(over, window, cx);
        }
    }

    /// The popover of the tab column that is open.
    pub(in crate::ui) fn column_popover(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<Deferred> {
        let over = self.over?;
        let content = match over {
            Over::Tab(id) => self.tab_menu(id, window, cx),
            Over::Group(id) => self.group_editor(id, window, cx)?,
            _ => return None,
        };
        Some(self.held_at(over, self.over_at, content))
    }

    /// The items the menu of a tab has now, in groups split by a line.
    fn tab_items(&self, id: u64, cx: &App) -> Vec<Vec<Item>> {
        let tabs = &self.tabs;
        let now = self.data(cx).clock.now();
        let closed = !self.closed(cx).recent(now).is_empty();
        let own = tabs.group_of(id);
        let page = tabs
            .list()
            .iter()
            .any(|tab| tab.id == id && tab.address.is_some());
        let sound = tabs
            .list()
            .iter()
            .find(|tab| tab.id == id)
            .map_or(Sound::Silent, |tab| tab.sound());
        let many = tabs.list().len() > 1;
        let when = |wanted: bool, item: Item| wanted.then_some(item);
        let alone = own.is_some_and(|group| tabs.members(group).len() == 1);
        let mut grouping: Vec<Item> = when(!alone, Item::NewGroup).into_iter().collect();
        let others = tabs.groups().filter(|group| Some(group.id) != own);
        grouping.extend(others.map(|group| Item::Join(group.id)));
        grouping.extend(when(own.is_some(), Item::Leave));
        let first = [
            Some(Item::NewBelow),
            when(page, Item::Reload),
            when(page, Item::Duplicate),
            when(many, Item::NewWindow),
            when(self.can_be_put_to_sleep(id), Item::Sleep),
            when(
                sound != Sound::Silent,
                Item::Mute {
                    muted: sound == Sound::Muted,
                },
            ),
        ];
        let closing = [
            Some(Item::Close),
            when(!tabs.below(id).is_empty(), Item::CloseBelow),
            when(many, Item::CloseOthers),
            when(closed, Item::Reopen),
        ];
        vec![
            first.into_iter().flatten().collect(),
            grouping,
            closing.into_iter().flatten().collect(),
        ]
    }

    /// How many items the keys walk through.
    pub(super) fn tab_menu_length(&self, id: u64, cx: &App) -> usize {
        self.tab_items(id, cx).iter().map(Vec::len).sum()
    }

    fn tab_menu(&self, id: u64, window: &Window, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = palette(cx);
        let active = self.tabs.is_active(id);
        let mut panel = frame("tab-menu", 250., 6., window, cx);
        let mut at = 0;
        for (number, items) in self.tab_items(id, cx).into_iter().enumerate() {
            if number > 0 {
                panel = panel.child(super::menu::line(p));
            }
            for item in items {
                let (name, label) = self.tab_item_words(item);
                // The keys act on the tab in front.
                let keys = match item {
                    Item::Close if active => Some(format!("{MAIN}+W")),
                    Item::Reload if active => Some(format!("{MAIN}+R")),
                    Item::Reopen => Command::ReopenTab.chord().map(|chord| chord.text()),
                    _ => None,
                };
                let dot = match item {
                    Item::Join(group) => self.group_colour(group, p),
                    _ => None,
                };
                panel = panel.child(self.menu_row(at, name, label, keys, dot, cx).on_click(
                    cx.listener(move |this, _, window, cx| {
                        this.run_on_tab(item, id, window, cx);
                    }),
                ));
                at += 1;
            }
        }
        panel
    }

    /// The name tests know an item by, and what it says.
    fn tab_item_words(&self, item: Item) -> (String, String) {
        let (name, label) = match item {
            Item::Join(id) => {
                let groups: Vec<_> = self.tabs.groups().collect();
                let at = groups.iter().position(|group| group.id == id);
                let at = at.expect("an item for a group that exists");
                let name = &groups[at].name;
                let label = if name.is_empty() {
                    "Move to the unnamed group".to_string()
                } else {
                    format!("Move to {name}")
                };
                return (format!("tab-join-{at}"), label);
            }
            Item::NewBelow => ("tab-new-below", "New tab below"),
            Item::Reload => ("tab-reload", "Reload"),
            Item::Duplicate => ("tab-duplicate", "Duplicate"),
            Item::NewGroup => ("tab-new-group", "Move to a new group"),
            Item::Leave => ("tab-leave", "Remove from the group"),
            Item::NewWindow => ("tab-new-window", "Move to a new window"),
            Item::Sleep => ("tab-sleep", "Put to sleep"),
            Item::Mute { muted: false } => ("tab-mute", "Mute tab"),
            Item::Mute { muted: true } => ("tab-unmute", "Unmute tab"),
            Item::Close => ("tab-close", "Close"),
            Item::CloseBelow => ("tab-close-below", "Close tabs below"),
            Item::CloseOthers => ("tab-close-others", "Close other tabs"),
            Item::Reopen => ("tab-reopen", "Reopen closed tab"),
        };
        (name.into(), label.into())
    }

    /// Enter runs the item the keys have chosen.
    pub(super) fn tab_menu_choose(
        &mut self,
        id: u64,
        at: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(item) = self.tab_items(id, cx).concat().get(at) {
            self.run_on_tab(*item, id, window, cx);
        }
    }

    fn run_on_tab(&mut self, item: Item, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        self.close_over(window, cx);
        match item {
            Item::NewBelow => {
                self.tabs.open_below(id);
                self.tabs_changed(window, cx);
                self.focus_address(window, cx);
            }
            Item::Reload => self.load(id, cx),
            Item::Duplicate => {
                self.tabs.duplicate(id);
                self.tabs_changed(window, cx);
            }
            Item::NewGroup => {
                if let Some(group) = self.tabs.group_alone(id) {
                    self.edit_group(group, self.over_at, window, cx);
                }
            }
            Item::Join(group) => self.tabs.join_group(id, group),
            Item::Leave => self.tabs.leave_group(id),
            Item::NewWindow => {
                self.loads.remove(&id);
                if let Some(tab) = self.tabs.take(id) {
                    let private = self.private;
                    let kind = if private { Kind::Private } else { Kind::Usual };
                    // After this window is drawn: the new one takes the keys.
                    cx.defer(move |cx| windows::open_with(tab, kind, cx));
                    self.tabs_changed(window, cx);
                }
            }
            Item::Sleep => self.put_to_sleep(id, cx),
            Item::Mute { .. } => self.toggle_mute(id, cx),
            Item::Close => self.close_tab(id, window, cx),
            Item::CloseBelow => self.ask_to_close_tabs(self.tabs.below(id), window, cx),
            Item::CloseOthers => self.ask_to_close_tabs(self.tabs.others(id), window, cx),
            Item::Reopen => self.reopen_tab(None, window, cx),
        }
        self.reveal_active_tab(window, cx);
        cx.notify();
    }

    /// Opens the editor of a group with the caret in its name.
    pub(in crate::ui) fn edit_group(
        &mut self,
        id: u64,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(name) = self.tabs.group(id).map(|group| group.name.clone()) else {
            return;
        };
        self.over_at = at;
        self.open_over(Over::Group(id), window, cx);
        self.group_name.update(cx, |input, cx| {
            input.set_value(name, window, cx);
            input.select_all(window, cx);
            input.focus(window, cx);
        });
    }

    /// The name is the group's as it is typed.
    pub(in crate::ui) fn name_group(&mut self, cx: &mut Context<Self>) {
        let typed = self.group_name.read(cx).value().trim().to_string();
        if let Some(Over::Group(id)) = self.over
            && let Some(group) = self.tabs.group_mut(id)
        {
            group.name = typed;
            cx.notify();
        }
    }

    fn group_editor(
        &self,
        id: u64,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<Stateful<Div>> {
        let p = palette(cx);
        let chosen = self.tabs.group(id)?.colour;
        let colours = GroupColour::ALL.map(|colour| {
            let name = colour.name();
            div()
                .id(name)
                .debug_selector(move || format!("group-colour-{}", name.to_lowercase()))
                .size(px(24.))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .cursor_pointer()
                .hover(move |style| style.bg(hsla(p.hover)))
                .tooltip(hint(name))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(group) = this.tabs.group_mut(id) {
                        group.colour = colour;
                    }
                    cx.notify();
                }))
                .child(
                    div()
                        .size(px(18.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .bg(hsla(p.group(colour)))
                        .when(colour == chosen, |fill| {
                            fill.child(drawing("check", 12., hsla(p.on_fill())))
                        }),
                )
        });
        let items = GroupItem::ALL.into_iter().enumerate().map(|(at, item)| {
            let (name, label) = item.words();
            self.menu_row(at, name.into(), label.into(), None, None, cx)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.run_on_group(item, id, window, cx);
                }))
        });
        let items = items.collect::<Vec<_>>();
        let editor = frame("group-editor", 250., 6., window, cx)
            .key_context("Editor")
            .child(
                div()
                    .px(px(6.))
                    .pt(px(6.))
                    .flex()
                    .flex_none()
                    .flex_col()
                    .gap(px(10.))
                    .child(text_field(&self.group_name, window, cx))
                    .child(div().flex().justify_between().children(colours)),
            )
            .child(super::menu::line(p).mt(px(10.)))
            .children(items);
        Some(editor)
    }

    fn run_on_group(
        &mut self,
        item: GroupItem,
        id: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_over(window, cx);
        match item {
            GroupItem::NewTab => {
                self.tabs.open_in(id);
                self.tabs_changed(window, cx);
                self.focus_address(window, cx);
            }
            GroupItem::Ungroup => {
                self.tabs.ungroup(id);
                self.reveal_active_tab(window, cx);
                cx.notify();
            }
            GroupItem::Close => self.ask_to_close_tabs(self.tabs.members(id), window, cx),
        }
    }
}
