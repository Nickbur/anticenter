//! The rows of the tab column: the tabs and the headings of their groups
//! (AC34). A line in the colour of the group goes from its heading through the
//! discs of its tabs, as between the stars of a constellation.

use super::command::key_hint;
use super::relief::Relief;
use super::tab_drag::DraggedRow;
use super::theme::{CORNER, Palette, hsla, palette};
use super::{Answers, Browser, Cut, DragPreview, carved, disc, drawing, hint};
use crate::model::tabs::groups::{Group, Row};
use crate::model::tabs::{Sound, Tab};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::time::Duration;

pub(super) const ROW: Pixels = px(34.);
/// The rows of the list stand this far from each other.
pub(super) const BETWEEN: f32 = 3.;
/// The text of a row starts with a disc, this far from the left of the row.
const PADDING: f32 = 12.;
/// Between a disc and the line of its group.
const CLEAR: f32 = 2.;
/// The disc of a site, and the heading of a folded group.
const DISC: f32 = 16.;
/// The heading of a group that is not folded.
const DOT: f32 = 10.;
/// One turn of the loading ring.
const TURN: Duration = Duration::from_millis(900);

impl Browser {
    pub(super) fn tab_rows(&self, discs: bool, cx: &mut Context<Self>) -> Vec<Stateful<Div>> {
        let rows = self.tabs.rows();
        let mut drawn = Vec::new();
        for (at, row) in rows.iter().enumerate() {
            let below = match rows.get(at + 1) {
                Some(Row::Tab(next)) => self.tabs.group_of(*next),
                _ => None,
            };
            match row {
                Row::Group(id) => {
                    let group = self.tabs.group(*id).expect("a row of a group that exists");
                    drawn.push(self.group_row(group, below == Some(*id), discs, cx));
                }
                Row::Tab(id) => {
                    let at = self.tabs.position(*id).expect("a row of a tab that exists");
                    let goes_on = below.is_some() && below == self.tabs.group_of(*id);
                    drawn.push(self.tab_row(at, goes_on, discs, cx));
                }
            }
        }
        drawn
    }

    /// The heading: a dot in the colour of the group and its name. Folded, the
    /// dot swells to a disc with the number of the tabs.
    fn group_row(
        &self,
        group: &Group,
        goes_on: bool,
        discs: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = palette(cx);
        let (id, folded) = (group.id, group.folded);
        let colour = p.group(group.colour);
        let count = self.tabs.members(id).len();
        let at = self.tabs.groups().position(|other| other.id == id);
        let name = group_name(group);
        let size = if folded { DISC } else { DOT };
        let dot = div()
            .size(px(DISC))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .child(
                div()
                    .size(px(size))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .bg(hsla(colour))
                    .when(folded, |dot| {
                        dot.text_size(px(9.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(hsla(p.on_fill()))
                            .child(count.min(99).to_string())
                    }),
            );
        let row = self.row(Row::Group(id), name.clone(), discs, cx);
        row.debug_selector(move || format!("group-{}", at.unwrap_or_default()))
            .text_color(hsla(if group.name.is_empty() {
                p.muted
            } else {
                p.text
            }))
            .hover(move |style| style.bg(hsla(p.hover)))
            .on_click(cx.listener(move |this, _, window, cx| this.fold_group(id, window, cx)))
            .when(goes_on, |row| {
                row.child(group_line(colour, discs, LinePart::Below(size)))
            })
            .child(dot)
            .map(|row| {
                if discs {
                    row.tooltip(hint(format!("{name}, {}", tabs_text(count))))
                } else {
                    let chevron = if folded {
                        "chevron-right"
                    } else {
                        "chevron-down"
                    };
                    row.child(div().flex_1().min_w_0().cut().child(name))
                        // As wide as the button that closes a tab, under it.
                        .child(
                            div()
                                .size(px(18.))
                                .flex()
                                .flex_none()
                                .items_center()
                                .justify_center()
                                .child(carved(chevron, 12., hsla(p.muted), p)),
                        )
                }
            })
    }

    fn tab_row(
        &self,
        at: usize,
        goes_on: bool,
        discs: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = palette(cx);
        let tab = &self.tabs.list()[at];
        let id = tab.id;
        let active = self.tabs.is_active(id);
        let colour = tab.group.and_then(|group| self.group_colour(group, p));
        let close = div()
            .id(("close-tab", id))
            .debug_selector(move || format!("close-tab-{at}"))
            .size(px(18.))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .rounded(CORNER)
            .cursor_pointer()
            .answers(p.line, false, p)
            .tooltip(hint(key_hint("Close tab", "W")))
            .on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                this.close_tab(id, window, cx);
            }))
            .child(carved("close", 12., hsla(p.muted), p));
        let mark = if tab.is_loading() {
            loading_ring(at, cx).into_any_element()
        } else {
            disc(tab.letter(), cx)
                .when(tab.asleep, |disc| disc.opacity(0.4))
                .into_any_element()
        };
        self.row(Row::Tab(id), tab_name(tab), discs, cx)
            .debug_selector(move || format!("tab-{at}"))
            .group("tab")
            // `muted` is too faint on the ground of a row that takes another in.
            .text_color(hsla(if active || self.takes(Row::Tab(id), cx) {
                p.text
            } else {
                p.muted
            }))
            // The tab in front is a plate standing on the column.
            .when(active, |row| row.raised(p.surface, p))
            .when(!active, |row| {
                row.hover(move |style| style.bg(hsla(p.hover)))
            })
            .on_click(cx.listener(move |this, _, window, cx| this.show_tab(id, window, cx)))
            // The middle press closes a tab, as in other browsers.
            .on_mouse_up(
                MouseButton::Middle,
                cx.listener(move |this, _, window, cx| this.close_tab(id, window, cx)),
            )
            .when_some(colour, |row, colour| {
                row.child(group_line(colour, discs, LinePart::Above))
                    .when(goes_on, |row| {
                        row.child(group_line(colour, discs, LinePart::Below(DISC)))
                    })
            })
            .child(mark)
            .map(|row| {
                if discs {
                    // Only the disc: the title is the tooltip.
                    let asleep = if tab.asleep { " (asleep)" } else { "" };
                    let sound = match tab.sound() {
                        Sound::Playing => " (playing sound)",
                        Sound::Muted => " (muted)",
                        Sound::Silent => "",
                    };
                    row.tooltip(hint(format!("{}{asleep}{sound}", tab_name(tab))))
                } else {
                    // The moon gives its place to the button under the pointer.
                    let moon = tab.asleep.then(|| {
                        div()
                            .debug_selector(move || format!("tab-moon-{at}"))
                            .absolute()
                            .right(px(11.))
                            .group_hover("tab", |style| style.invisible())
                            .child(carved("moon", 12., hsla(p.muted), p))
                    });
                    row.child(div().flex_1().min_w_0().cut().child(tab.title.clone()))
                        .children(self.sound_button(at, tab, cx))
                        .children(moon)
                        .child(
                            div()
                                .invisible()
                                .when(active, |close| close.visible())
                                .group_hover("tab", |style| style.visible())
                                .child(close),
                        )
                }
            })
    }

    /// The mark of sound on a tab (AC48): a press silences it or lets it be
    /// heard. Sound that plays is live and gives light; a silenced tab is cut
    /// in, like every mark without a state of its own.
    fn sound_button(&self, at: usize, tab: &Tab, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let p = palette(cx);
        let (icon, hint_text) = match tab.sound() {
            Sound::Silent => return None,
            Sound::Playing => (
                drawing("speaker", 12., hsla(p.accent)).into_any_element(),
                "Mute tab",
            ),
            Sound::Muted => (
                carved("speaker-off", 12., hsla(p.muted), p).into_any_element(),
                "Unmute tab",
            ),
        };
        let id = tab.id;
        let button = div()
            .id(("tab-sound", id))
            .debug_selector(move || format!("tab-sound-{at}"))
            .size(px(18.))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .rounded(CORNER)
            .cursor_pointer()
            .answers(p.line, false, p)
            .tooltip(hint(hint_text))
            .on_click(cx.listener(move |this, _, _, cx| {
                // The row under it must not take the press as a choice of tab.
                cx.stop_propagation();
                this.toggle_mute(id, cx);
            }))
            .child(icon);
        Some(button)
    }

    pub(super) fn toggle_mute(&mut self, id: u64, cx: &mut Context<Self>) {
        if let Some(tab) = self.tabs.get_mut(id) {
            tab.toggle_mute();
            cx.notify();
        }
    }

    /// What both kinds of rows are: they can be dragged and have a menu.
    fn row(&self, row: Row, name: String, discs: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = palette(cx);
        let (id, over) = match row {
            Row::Group(id) => (("group", id), super::over::Over::Group(id)),
            Row::Tab(id) => (("tab", id), super::over::Over::Tab(id)),
        };
        let landing = self.landing(row, cx);
        let dragged = DraggedRow {
            row,
            window: self.number,
        };
        div()
            .id(id)
            .relative()
            .h(ROW)
            .flex_none()
            .flex()
            .items_center()
            .rounded(CORNER)
            .cursor_pointer()
            .when(discs, |row| row.w(ROW).justify_center())
            .when(!discs, |row| row.pl(px(PADDING)).pr(px(8.)).gap(px(10.)))
            .when(self.is_dragged(row, cx), |row| row.opacity(0.5))
            .when_some(landing, |row, landing| row.child(landing.mark(p)))
            .on_drag(dragged, move |_, taken_at, _, cx| {
                let title = name.clone();
                cx.new(|_| DragPreview { title, taken_at })
            })
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    // The window would take the keys from the name of a group.
                    cx.stop_propagation();
                    this.open_at(over, event.position, window, cx);
                }),
            )
    }

    pub(super) fn group_colour(&self, group: u64, p: Palette) -> Option<u32> {
        Some(p.group(self.tabs.group(group)?.colour))
    }

    pub(super) fn fold_group(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(group) = self.tabs.group_mut(id) {
            group.folded = !group.folded;
        }
        self.reveal_active_tab(window, cx);
        cx.notify();
    }
}

enum LinePart {
    /// From the row above to the disc.
    Above,
    /// From the dot or disc of this size to the end of the row.
    Below(f32),
}

fn group_line(colour: u32, discs: bool, part: LinePart) -> Div {
    let row = f32::from(ROW);
    let centre = if discs { row / 2. } else { PADDING + DISC / 2. };
    let (from, to) = match part {
        LinePart::Above => (-BETWEEN, (row - DISC) / 2. - CLEAR),
        LinePart::Below(size) => ((row + size) / 2. + CLEAR, row),
    };
    div()
        .absolute()
        .left(px(centre - 1.))
        .top(px(from))
        .w(px(2.))
        .h(px(to - from))
        .bg(hsla(colour))
}

/// What a tab is called when its title is empty.
fn tab_name(tab: &Tab) -> String {
    if tab.title.is_empty() {
        tab.address.clone().unwrap_or_else(|| "New tab".into())
    } else {
        tab.title.clone()
    }
}

/// What a group is called until it has a name.
fn group_name(group: &Group) -> String {
    if group.name.is_empty() {
        "Unnamed group".into()
    } else {
        group.name.clone()
    }
}

/// "3 tabs", "1 tab".
fn tabs_text(count: usize) -> String {
    let plural = if count == 1 { "" } else { "s" };
    format!("{count} tab{plural}")
}

/// A ring in place of the letter disc: an `accent` arc turns on a `line` track.
/// Under reduced motion the arc stands still (passport "Motion").
fn loading_ring(at: usize, cx: &App) -> Div {
    let p = palette(cx);
    let arc = drawing("ring-arc", 16., hsla(p.accent));
    let arc = if cx.reduce_motion() {
        arc.into_any_element()
    } else {
        arc.with_animation("ring", Animation::new(TURN).repeat(), |arc, turned| {
            arc.with_transformation(Transformation::rotate(percentage(turned)))
        })
        .into_any_element()
    };
    div()
        .debug_selector(move || format!("tab-ring-{at}"))
        .relative()
        .size(px(16.))
        .flex_none()
        .child(drawing("ring", 16., hsla(p.line)))
        .child(div().absolute().top_0().left_0().child(arc))
}

#[cfg(test)]
mod tests {
    use super::tabs_text;

    #[test]
    fn tabs_are_counted_in_the_right_plural() {
        assert_eq!(tabs_text(1), "1 tab");
        assert_eq!(tabs_text(3), "3 tabs");
    }
}
