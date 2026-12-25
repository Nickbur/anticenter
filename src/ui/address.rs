//! The address field and the list under it (spec 9.1).

use super::motion::{From, appear};
use super::over::{MARGIN, Over, Side, TOP};
use super::relief::{Lift, Relief};
use super::theme::{CORNER, hsla, palette};
use super::{Browser, Cut, LINE, carved, disc, drawing, field_input, measured};
use crate::model::page::Page;
use crate::model::suggest::{self, Kind, OpenTab, Row};
use crate::model::tabs::{Tab, first_letter, host};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::ops::Range;

const HEIGHT: Pixels = px(34.);
const ROW: Pixels = px(36.);
/// The field is never narrower than this.
const NARROWEST: f32 = 160.;
/// Under this width of the field the star and the zoom chip give way.
const ROOMY: f32 = 240.;
/// The list of suggestions is at least this wide.
const LIST_WIDTH: f32 = 320.;

pub(super) struct Suggestions {
    pub rows: Vec<Row>,
    pub chosen: usize,
}

impl Browser {
    /// Puts the caret in the field with the whole address selected.
    pub(super) fn focus_address(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let address = self.tabs.active().address.clone().unwrap_or_default();
        self.address.update(cx, |input, cx| {
            input.set_value(address, window, cx);
            input.select_all(window, cx);
            input.focus(window, cx);
        });
        self.list = None;
        cx.notify();
    }

    /// Types `text` into the field as the user would.
    pub(super) fn type_address(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.address.update(cx, |input, cx| {
            input.set_value(text, window, cx);
            input.focus(window, cx);
        });
        self.typed(cx);
    }

    /// The field reports a change also when its text is committed as it loses
    /// the focus; only what is typed into it opens the list.
    pub(super) fn changed(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.address.read(cx).focus_handle(cx).is_focused(window) {
            self.typed(cx);
        }
    }

    /// The text changed: the list shows what it matches.
    fn typed(&mut self, cx: &mut Context<Self>) {
        let text = self.address.read(cx).value();
        let data = self.data(cx);
        let active = self.tabs.active().id;
        let open: Vec<OpenTab> = self
            .tabs
            .list()
            .iter()
            .filter(|tab| tab.id != active)
            .filter_map(|tab| {
                Some(OpenTab {
                    id: tab.id,
                    title: tab.name(),
                    address: tab.address.as_deref()?,
                })
            })
            .collect();
        let mut rows = suggest::rows(
            &text,
            data.settings.engine,
            &open,
            &data.history,
            &data.bookmarks,
        );
        // Without matches the list is its first row alone.
        if !data.settings.show_matches {
            rows.truncate(1);
        }
        // The engine sees what is typed only where the owner let it.
        let asks = data.settings.suggestions && !self.private && !rows.is_empty();
        if let Some(engine) = data.settings.engine.filter(|_| asks) {
            rows.splice(1..1, suggest::suggested(&text, engine));
        }
        self.list = (!rows.is_empty()).then_some(Suggestions { rows, chosen: 0 });
        cx.notify();
    }

    pub(super) fn close_list(&mut self, cx: &mut Context<Self>) {
        if self.list.take().is_some() {
            cx.notify();
        }
    }

    /// Escape: the list closes first; with no list the address comes back.
    pub(super) fn cancel_typing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.list.is_some() {
            self.close_list(cx);
        } else {
            self.focus_address(window, cx);
        }
    }

    /// Up and Down: the chosen row moves and wraps around.
    pub(super) fn choose_next(&mut self, step: isize, cx: &mut Context<Self>) {
        let Some(list) = &mut self.list else {
            return;
        };
        let count = list.rows.len() as isize;
        list.chosen = (list.chosen as isize + step).rem_euclid(count) as usize;
        cx.notify();
    }

    /// Enter: the chosen row, or what was typed when no list is open.
    pub(super) fn open_chosen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let row = match &self.list {
            Some(list) => list.rows.get(list.chosen).cloned(),
            None => {
                let text = self.address.read(cx).value();
                suggest::first_row(&text, self.data(cx).settings.engine)
            }
        };
        if let Some(row) = row {
            self.follow_row(&row, window, cx);
        }
    }

    fn open_row(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(row) = self
            .list
            .as_ref()
            .and_then(|list| list.rows.get(at))
            .cloned()
        else {
            return;
        };
        self.follow_row(&row, window, cx);
    }

    /// A row opens its address, or brings the tab it names to the front.
    fn follow_row(&mut self, row: &Row, window: &mut Window, cx: &mut Context<Self>) {
        match row.kind {
            Kind::Tab(id) => self.show_tab(id, window, cx),
            _ => self.open_address(&row.address, window, cx),
        }
    }

    pub(super) fn address_field(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let p = palette(cx);
        let focused = self.address.read(cx).focus_handle(cx).is_focused(window);
        let tab = self.tabs.active();
        // The focus alone keeps the address in the field, selected; typing
        // replaces it.
        let typed =
            focused && self.address.read(cx).value() != tab.address.as_deref().unwrap_or("");
        // A narrow field keeps its address: the star and the zoom chip give way.
        let room = self
            .address_bounds
            .get()
            .is_none_or(|bounds| bounds.size.width >= px(ROOMY));
        let field = div()
            .id("address")
            .debug_selector(|| "address".into())
            .h(HEIGHT)
            .px(px(14.))
            .flex()
            .items_center()
            .gap(px(10.))
            .rounded(CORNER)
            .border_2()
            .border_color(hsla(if focused { p.accent } else { p.field }))
            // The field is cut into the toolbar, as in the browsers of old.
            .recessed_field(p.field, p)
            .child(self.connection_button(tab, typed, cx));
        let field = if focused {
            field.child(field_input(&self.address, px(13.)).key_context("Address"))
        } else {
            field
                .cursor(CursorStyle::IBeam)
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| {
                        window.prevent_default();
                        this.focus_address(window, cx);
                    }),
                )
                .child(
                    div()
                        .debug_selector(|| "address-text".into())
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        // The line of the input that takes its place.
                        .line_height(LINE)
                        .child(address_text(tab, cx)),
                )
                .children(self.zoom_chip(tab, cx).filter(|_| room))
                .children(self.shield(window, cx).map(|shield| {
                    // One group at the end of the field, whose right edge holds the
                    // last button as closely as the top and the bottom do.
                    div()
                        .h_full()
                        .mr(px(-12.))
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap(px(2.))
                        .children(self.star(window, cx).filter(|_| room))
                        .child(shield)
                }))
        };
        div()
            .relative()
            .flex_1()
            .min_w(px(NARROWEST))
            .child(field)
            .child(measured(&self.address_bounds))
            // A list outlives its field only until the next typing: it is not shown
            // once the field has lost the focus.
            .children(self.suggestion_list(focused, window, cx))
            .children(self.popover(Over::SiteInfo, Side::Left, || self.site_info(window, cx)))
            .children(
                self.asks_popover(window, cx)
                    .and_then(|asks| self.popover(Over::Asks, Side::Left, || asks)),
            )
    }

    fn suggestion_list(
        &self,
        focused: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<Deferred> {
        let list = self.list.as_ref().filter(|_| focused)?;
        let p = palette(cx);
        let rows = list
            .rows
            .iter()
            .enumerate()
            .map(|(at, row)| self.suggestion_row(at, row, at == list.chosen, cx))
            .collect::<Vec<_>>();
        let (width, shift, room) = self.list_place(window);
        let popup = div()
            .id("suggestions")
            .debug_selector(|| "suggestions".into())
            .absolute()
            .top(HEIGHT + px(4.))
            .left(px(shift))
            .w(px(width))
            .max_h(px(room))
            .py(px(4.))
            .occlude()
            .rounded(CORNER)
            .overflow_hidden()
            .border_1()
            .border_color(hsla(p.line))
            .floating(p.surface, p, Lift::Popover)
            .children(rows);
        Some(deferred(appear(popup, "appear-suggestions", From::Above)).with_priority(1))
    }

    /// The width of the list of suggestions, how far it moves to the left of
    /// the field to stay in the window, and how high it can be.
    fn list_place(&self, window: &Window) -> (f32, f32, f32) {
        let viewport = window.viewport_size();
        let (field, edge) = self
            .address_bounds
            .get()
            .map_or((LIST_WIDTH, 0.), |bounds| {
                (f32::from(bounds.size.width), f32::from(bounds.origin.x))
            });
        let width = field
            .max(LIST_WIDTH)
            .min(f32::from(viewport.width) - 2. * MARGIN);
        let shift = (f32::from(viewport.width) - MARGIN - (edge + width)).min(0.);
        let room = f32::from(viewport.height) - TOP - MARGIN;
        (width, shift, room)
    }

    fn suggestion_row(
        &self,
        at: usize,
        row: &Row,
        chosen: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = palette(cx);
        let icon = match row.kind {
            Kind::Search | Kind::Suggested => {
                carved("search", 16., hsla(p.muted), p).into_any_element()
            }
            Kind::Bookmark => carved("star", 16., hsla(p.muted), p).into_any_element(),
            Kind::Go | Kind::Visited | Kind::Tab(_) => {
                disc(first_letter(host(&row.address)), cx).into_any_element()
            }
        };
        // `muted` is too faint on the ground of the chosen row.
        let quiet = if chosen { p.text } else { p.muted };
        let switch = matches!(row.kind, Kind::Tab(_)).then(|| {
            div()
                .debug_selector(move || format!("suggestion-switch-{at}"))
                .flex_none()
                .text_color(hsla(quiet))
                .child("Switch to tab")
        });
        div()
            .id(("suggestion", at))
            .debug_selector(move || format!("suggestion-{at}"))
            .h(ROW)
            .px(px(14.))
            .flex()
            .items_center()
            .gap(px(10.))
            .cursor_pointer()
            .bg(hsla(if chosen { p.select } else { p.surface }))
            .when(!chosen, |row| {
                row.hover(move |style| style.bg(hsla(p.hover)))
            })
            // On press, not on click: the press would otherwise take the focus
            // from the field and close the list before the click arrives.
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    window.prevent_default();
                    this.open_row(at, window, cx);
                }),
            )
            .child(icon)
            .child(
                div()
                    .min_w_0()
                    .cut()
                    .text_color(hsla(p.text))
                    .child(row.title.clone()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .cut()
                    .text_color(hsla(quiet))
                    .child(row.detail.clone()),
            )
            .children(switch)
    }
}

/// The icon of the connection and whether it is unsafe: the lock of a safe one,
/// the warning of one that is not, the magnifier of a page without an address.
pub(super) fn connection(tab: &Tab) -> (&'static str, bool) {
    let Some(address) = &tab.address else {
        return ("search", false);
    };
    // The logo's ring: this page is the browser's own, there is nothing to trust.
    if tab.own_page().is_some() {
        return ("ring", false);
    }
    match tab.target() {
        // No connection was made, so there is none to vouch for: the field
        // shows the mark of the page itself (AC50).
        Page::Trouble(trouble) if !trouble.reached() => (super::trouble::icon(*trouble), false),
        Page::Trouble(trouble) if trouble.is_unsafe() => ("warning", true),
        _ if address.starts_with("http://") => ("warning", true),
        _ => ("lock", false),
    }
}

/// What stands at the start of the field: while it holds typed text, which is a
/// search or an address and no longer this page, the magnifier (AC49).
pub(super) fn connection_icon(tab: &Tab, typed: bool, cx: &App) -> AnyElement {
    let p = palette(cx);
    let (name, alarm) = if typed {
        ("search", false)
    } else {
        connection(tab)
    };
    // Named by its icon, which a test can't read from the drawing.
    let mark = div().debug_selector(move || format!("connection-{name}"));
    if alarm {
        // Something is wrong: an alarm gives light, it is not cut in.
        mark.child(drawing(name, 16., hsla(p.danger)))
    } else {
        mark.child(carved(name, 16., hsla(p.muted), p))
    }
    .into_any_element()
}

/// The whole address (AC33): the host in `text`, the protocol before it and the
/// path after it in `muted`. It is one text, so that what does not fit is cut at
/// the end of the path first.
fn address_text(tab: &Tab, cx: &App) -> Div {
    let p = palette(cx);
    let Some(address) = &tab.address else {
        return div()
            .cut()
            .text_color(hsla(p.muted))
            .child("Search or enter an address");
    };
    address_line(address, cx)
}

/// An address in one line: the host in `text`, the rest in `muted`.
pub(super) fn address_line(address: &str, cx: &App) -> Div {
    let p = palette(cx);
    let marks = muted_parts(address).map(|part| {
        let style = HighlightStyle {
            color: Some(hsla(p.muted)),
            ..HighlightStyle::default()
        };
        (part, style)
    });
    div()
        .cut()
        .text_color(hsla(p.text))
        .child(StyledText::new(address.to_string()).with_highlights(marks))
}

/// The protocol and the path of an address, those of them it has.
fn muted_parts(address: &str) -> impl Iterator<Item = Range<usize>> {
    let host = address.find("://").map_or(0, |at| at + "://".len());
    let path = address[host..]
        .find('/')
        .map_or(address.len(), |at| host + at);
    [0..host, path..address.len()]
        .into_iter()
        .filter(|part| !part.is_empty())
}

#[cfg(test)]
mod tests {
    use super::muted_parts;

    #[test]
    fn the_protocol_and_the_path_are_muted_and_the_host_is_not() {
        for (address, parts) in [
            (
                "https://night-sky.example/anticenter",
                vec!["https://", "/anticenter"],
            ),
            ("http://old-forum.example", vec!["http://"]),
            ("anticenter://history", vec!["anticenter://"]),
            ("night-sky.example/a", vec!["/a"]),
        ] {
            let muted: Vec<&str> = muted_parts(address).map(|part| &address[part]).collect();
            assert_eq!(muted, parts, "{address}");
        }
    }
}
