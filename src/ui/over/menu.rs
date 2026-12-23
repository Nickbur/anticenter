//! The menu: the commands that have no button of their own.

use super::{Over, frame};
use crate::ui::command::Command;
use crate::ui::relief::Relief;
use crate::ui::theme::{CORNER, Palette, hsla, palette, tabular_numbers};
use crate::ui::{Browser, Cut, hint, small_icon_button};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

const ROW: Pixels = px(32.);

#[derive(Clone, Copy)]
enum Item {
    Go(Command),
    /// Minus, the level, plus: the menu stays open while it is used.
    Zoom,
}

/// The groups, split by a line.
const GROUPS: [&[Item]; 4] = [
    &[
        Item::Go(Command::NewTab),
        Item::Go(Command::NewWindow),
        Item::Go(Command::NewPrivateWindow),
    ],
    &[
        Item::Go(Command::History),
        Item::Go(Command::Bookmarks),
        Item::Go(Command::Downloads),
        Item::Go(Command::Passwords),
    ],
    &[
        Item::Go(Command::Find),
        Item::Zoom,
        Item::Go(Command::Print),
    ],
    &[
        Item::Go(Command::Settings),
        Item::Go(Command::ReportPage),
        Item::Go(Command::About),
        Item::Go(Command::Quit),
    ],
];

/// The groups the menu has now: a version that is out stands over them.
fn groups(update: bool) -> impl Iterator<Item = &'static [Item]> {
    const UPDATE: &[Item] = &[Item::Go(Command::Update)];
    update.then_some(UPDATE).into_iter().chain(GROUPS)
}

/// The commands the Up and Down keys walk through, top to bottom.
fn commands(update: bool) -> impl Iterator<Item = Command> {
    groups(update)
        .flat_map(|group| group.iter())
        .filter_map(|item| match item {
            Item::Go(command) => Some(*command),
            Item::Zoom => None,
        })
}

impl Browser {
    pub(in crate::ui) fn menu(&self, window: &Window, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = palette(cx);
        let mut panel = frame("menu-popover", 270., 6., window, cx);
        let mut at = 0;
        for (number, group) in groups(self.has_update(cx)).enumerate() {
            if number > 0 {
                panel = panel.child(line(p));
            }
            for item in group {
                panel = match item {
                    Item::Go(command) => {
                        let row = self.menu_item(at, *command, cx);
                        at += 1;
                        panel.child(row)
                    }
                    Item::Zoom => panel.child(self.zoom_row(cx)),
                };
            }
        }
        panel
    }

    fn menu_item(&self, at: usize, command: Command, cx: &mut Context<Self>) -> Stateful<Div> {
        let name = format!("menu-{}", command.id());
        let keys = command.chord().map(|chord| chord.text());
        self.menu_row(at, name, command.label().into(), keys, None, cx)
            .on_click(cx.listener(move |this, _, window, cx| this.run(command, window, cx)))
    }

    /// The row `at` of any menu: a dot in the colour of a group, if it is about
    /// one, the words and the keys that do the same.
    pub(super) fn menu_row(
        &self,
        at: usize,
        name: String,
        label: String,
        keys: Option<String>,
        dot: Option<u32>,
        cx: &App,
    ) -> Stateful<Div> {
        let p = palette(cx);
        let chosen = self.menu_row == Some(at);
        div()
            .id(("menu-item", at))
            .debug_selector(move || name)
            .h(ROW)
            .px(px(6.))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .rounded(CORNER)
            .cursor_pointer()
            .when(chosen, |row| row.bg(hsla(p.select)))
            .when(!chosen, |row| {
                row.hover(move |style| style.bg(hsla(p.hover)))
            })
            .children(dot.map(|colour| {
                div()
                    .size(px(10.))
                    .flex_none()
                    .rounded_full()
                    .bg(hsla(colour))
            }))
            .child(div().flex_1().min_w_0().cut().child(label))
            .when_some(keys, |row, keys| {
                // `muted` is too faint on the ground of the chosen row.
                row.child(
                    div()
                        .text_color(hsla(if chosen { p.text } else { p.muted }))
                        .child(keys),
                )
            })
    }

    fn zoom_row(&self, cx: &mut Context<Self>) -> Div {
        let p = palette(cx);
        let level = self.tabs.active().zoom;
        div()
            .h(ROW)
            .px(px(6.))
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .child("Zoom")
            .child(
                div()
                    .flex()
                    .items_center()
                    .child(
                        small_icon_button("zoom-out", "minus", cx)
                            .tooltip(hint(Command::ZoomOut.hint()))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.run(Command::ZoomOut, window, cx);
                            })),
                    )
                    .child(
                        div()
                            .debug_selector(|| "zoom-level".into())
                            .w(px(52.))
                            .flex()
                            .justify_center()
                            .font_features(tabular_numbers())
                            .text_color(hsla(p.text))
                            .child(format!("{level}%")),
                    )
                    .child(
                        small_icon_button("zoom-in", "plus", cx)
                            .tooltip(hint(Command::ZoomIn.hint()))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.run(Command::ZoomIn, window, cx);
                            })),
                    ),
            )
    }

    /// Up and Down walk through the commands and wrap around.
    pub(in crate::ui) fn menu_move(&mut self, step: isize, cx: &mut Context<Self>) {
        let count = match self.over {
            Some(Over::Tab(id)) => self.tab_menu_length(id, cx),
            _ => commands(self.has_update(cx)).count(),
        } as isize;
        let start = match (self.menu_row, step > 0) {
            (Some(at), _) => at as isize,
            (None, true) => -1,
            (None, false) => count,
        };
        self.menu_row = Some((start + step).rem_euclid(count) as usize);
        cx.notify();
    }

    /// Enter runs the chosen command.
    pub(in crate::ui) fn menu_choose(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(at) = self.menu_row else {
            return;
        };
        if let Some(Over::Tab(id)) = self.over {
            self.tab_menu_choose(id, at, window, cx);
        } else if let Some(command) = commands(self.has_update(cx)).nth(at) {
            self.run(command, window, cx);
        }
    }
}

/// Between the groups of a menu: a cut, with its lit lip.
pub(super) fn line(p: Palette) -> Div {
    div().flex_none().h(px(1.)).my(px(4.)).cut_line(p)
}

#[cfg(test)]
mod tests {
    use super::{GROUPS, Item, commands};
    use crate::ui::command::{Command, MAIN};

    #[test]
    fn the_keys_walk_through_every_command_but_the_zoom() {
        let all: Vec<_> = commands(false).collect();
        assert_eq!(all.len(), 13);
        assert_eq!(all[0], Command::NewTab);
        assert_eq!(all[10], Command::ReportPage);
        assert_eq!(all[12], Command::Quit);
        assert!(all.iter().all(|command| !command.is_zoom()));
        let zoom_rows = GROUPS
            .iter()
            .flat_map(|group| group.iter())
            .filter(|item| matches!(item, Item::Zoom))
            .count();
        assert_eq!(zoom_rows, 1);
    }

    #[test]
    fn the_shortcuts_the_menu_shows_are_the_ones_of_the_keys() {
        let shown: Vec<String> = commands(false)
            .filter_map(|command| command.chord())
            .map(|chord| chord.text())
            .collect();
        assert!(shown.contains(&format!("{MAIN}+T")));
        assert!(shown.contains(&format!("{MAIN}+Shift+N")));
        assert!(shown.contains(&format!("{MAIN}+,")));
    }
}
