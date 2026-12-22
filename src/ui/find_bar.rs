//! Find in page: a bar at the top right of the sheet. Matches are only
//! counted; a picture of a page cannot show them.

use super::motion::{From, appear};
use super::relief::{Lift, Relief};
use super::theme::{CORNER, hsla, palette, tabular_numbers};
use super::{Browser, hint, small_icon_button, text_field};
use crate::model::find::Find;
use crate::model::page::text_of;
use gpui_kit::*;

/// The bar keeps this far from the edges of the sheet.
const EDGE: Pixels = px(12.);

impl Browser {
    pub(super) fn find_bar(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        let p = palette(cx);
        let label = self.find.as_ref()?.label();
        let bar = Some(
            div()
                .debug_selector(|| "find-bar".into())
                .key_context("Find")
                .absolute()
                .top(EDGE)
                .right(EDGE)
                .p(px(6.))
                .flex()
                .items_center()
                .gap(px(4.))
                .occlude()
                .rounded(CORNER)
                .border_1()
                .border_color(hsla(p.line))
                .floating(p.surface, p, Lift::Popover)
                .child(
                    div()
                        .debug_selector(|| "find-field".into())
                        .w(px(200.))
                        .child(text_field(&self.find_input, window, cx)),
                )
                .child(
                    div()
                        .debug_selector(|| "find-count".into())
                        .min_w(px(72.))
                        .px(px(6.))
                        .text_size(px(12.))
                        .text_color(hsla(p.muted))
                        .font_features(tabular_numbers())
                        .child(label),
                )
                .child(
                    small_icon_button("find-previous", "chevron-up", cx)
                        .tooltip(hint("Previous match (Shift+F3)"))
                        .on_click(cx.listener(|this, _, _, cx| this.find_step(-1, cx))),
                )
                .child(
                    small_icon_button("find-next", "chevron-down", cx)
                        .tooltip(hint("Next match (F3)"))
                        .on_click(cx.listener(|this, _, _, cx| this.find_step(1, cx))),
                )
                .child(
                    small_icon_button("find-close", "close", cx)
                        .tooltip(hint("Close (Esc)"))
                        .on_click(cx.listener(|this, _, window, cx| this.close_find(window, cx))),
                ),
        );
        bar.map(|bar| appear(bar, "appear-find", From::Above))
    }

    /// Opens the bar with the caret in its field; an open bar takes the
    /// caret back and selects what is typed.
    pub(super) fn open_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.find.is_none() {
            self.find = Some(Find::default());
            self.find_input
                .update(cx, |input, cx| input.set_value("", window, cx));
        }
        self.find_input.update(cx, |input, cx| {
            input.select_all(window, cx);
            input.focus(window, cx);
        });
        cx.notify();
    }

    /// The bar is open with `text` typed into it.
    pub(super) fn find_for(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.open_find(window, cx);
        self.find_input
            .update(cx, |input, cx| input.set_value(text, window, cx));
        self.search_page(cx);
    }

    pub(super) fn close_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.find.take().is_some() {
            window.focus(&self.focus, cx);
            cx.notify();
        }
    }

    /// The text of the field changed: count it again in the page.
    pub(super) fn search_page(&mut self, cx: &mut Context<Self>) {
        let query = self.find_input.read(cx).value().to_string();
        let text = self.tabs.active().address.as_deref().map_or("", text_of);
        if let Some(find) = &mut self.find {
            find.search(&query, text);
            cx.notify();
        }
    }

    /// Next match (`1`) or previous (`-1`), around the ends.
    pub(super) fn find_step(&mut self, step: i32, cx: &mut Context<Self>) {
        let Some(find) = &mut self.find else {
            return;
        };
        if step > 0 {
            find.next();
        } else {
            find.previous();
        }
        cx.notify();
    }
}
