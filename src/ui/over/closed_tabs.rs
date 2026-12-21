//! The popover of the tabs closed in the last 24 hours (AC36).

use super::{Over, Side, frame, heading};
use crate::model::clock::ago_text;
use crate::model::closed::{ClosedTab, ClosedTabs};
use crate::model::tabs::closed::Closing;
use crate::model::tabs::host;
use crate::ui::theme::{CORNER, hsla, palette};
use crate::ui::{Browser, Cut, disc, hint, icon_button};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use jiff::civil::DateTime;

/// The list scrolls past this height.
const LIST_HEIGHT: Pixels = px(392.);

impl Browser {
    /// The button after the downloads, with the list under it.
    pub(in crate::ui) fn closed_tabs_button(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let p = palette(cx);
        let button = icon_button("closed-tabs", "recent", true, cx)
            .when(self.is_open(Over::ClosedTabs), |button| {
                button.bg(hsla(p.hover))
            })
            .when(!self.is_open(Over::ClosedTabs), |button| {
                button.tooltip(hint("Recently closed tabs"))
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| this.toggle_over(Over::ClosedTabs, window, cx)),
            );
        self.hung(Over::ClosedTabs, Side::Right, button, |this| {
            this.closed_tabs_popover(window, cx)
        })
    }

    fn closed_tabs_popover(&self, window: &Window, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = palette(cx);
        let now = self.data(cx).clock.now();
        let tabs: Vec<ClosedTab> = self.closed(cx).recent(now).into_iter().cloned().collect();
        let body = if tabs.is_empty() {
            div()
                .debug_selector(|| "closed-tabs-empty".into())
                .px(px(6.))
                .text_color(hsla(p.muted))
                .child("No tab was closed in the last 24 hours")
                .into_any_element()
        } else {
            div()
                .id("closed-tabs-list")
                .max_h(LIST_HEIGHT)
                .flex()
                .flex_col()
                .overflow_y_scroll()
                .children(tabs.iter().enumerate().map(|(at, tab)| {
                    // A list, not a flex column that would squeeze its rows.
                    self.closed_tab_row(at, tab, now, cx).flex_none()
                }))
                .into_any_element()
        };
        frame("closed-tabs-popover", 360., 6., window, cx)
            .pt(px(12.))
            .when(tabs.is_empty(), |panel| panel.pb(px(12.)))
            .gap(px(8.))
            .child(div().px(px(6.)).child(heading("Recently closed")))
            .child(body)
    }

    fn closed_tab_row(
        &self,
        at: usize,
        closed: &ClosedTab,
        now: DateTime,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = palette(cx);
        let id = closed.id;
        let tab = &closed.closing.tab;
        let address = tab.address.clone().unwrap_or_default();
        let detail = format!("{}, {}", host(&address), ago_text(closed.at, now));
        div()
            .id(("closed-tab", id))
            .debug_selector(move || format!("closed-tab-{at}"))
            .px(px(6.))
            .py(px(6.))
            .flex()
            .items_center()
            .gap(px(10.))
            .rounded(CORNER)
            .cursor_pointer()
            .hover(move |style| style.bg(hsla(p.hover)))
            .on_hover(cx.listener(move |this, over: &bool, _, cx| {
                this.point_at(&address, *over, cx);
            }))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.reopen_tab(Some(id), window, cx);
            }))
            .child(disc(tab.letter(), cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .child(div().cut().child(tab.title.clone()))
                    .child(
                        div()
                            .cut()
                            .text_size(px(12.))
                            .text_color(hsla(p.muted))
                            .child(detail),
                    ),
            )
    }

    /// The closed tabs this window can open again: a private window has only
    /// its own, and no other window has them.
    pub(in crate::ui) fn closed<'a>(&'a self, cx: &'a App) -> &'a ClosedTabs {
        if self.private {
            &self.private_closed
        } else {
            &self.data(cx).closed
        }
    }

    pub(in crate::ui) fn remember_closed(
        &mut self,
        closings: Vec<Closing>,
        cx: &mut Context<Self>,
    ) {
        let (number, now) = (self.number, self.data(cx).clock.now());
        if self.private {
            self.private_closed.add(closings, number, now);
        } else {
            self.edit(cx, |store| store.closed.add(closings, number, now));
        }
    }

    /// Opens a closed tab again and loads its page: the one with this id, or
    /// the last closed. Nothing happens when there is none.
    pub(in crate::ui) fn reopen_tab(
        &mut self,
        id: Option<u64>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let now = self.data(cx).clock.now();
        let last = self.closed(cx).recent(now).first().map(|tab| tab.id);
        let Some(id) = id.or(last) else {
            return;
        };
        let taken = if self.private {
            self.private_closed.take(id)
        } else {
            self.edit(cx, |store| store.closed.take(id))
        };
        let Some(closed) = taken else {
            return;
        };
        if closed.window == self.number {
            self.tabs.reopen(closed.closing);
        } else {
            self.tabs.adopt(closed.closing);
        }
        self.start_loading(cx);
        self.tabs_changed(window, cx);
    }
}
