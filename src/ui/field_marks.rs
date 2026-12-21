//! What stands inside the address field besides the address: the lock, the
//! zoom chip.

use super::address::connection_icon;
use super::command::{Command, key_hint};
use super::over::Over;
use super::theme::{CORNER, hsla, palette, tabular_numbers};
use super::{Browser, hint};
use crate::model::tabs::Tab;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

impl Browser {
    /// The lock or the warning. A press on it opens the site info; a page
    /// without an address has nothing to say about.
    pub(super) fn connection_button(&self, tab: &Tab, cx: &mut Context<Self>) -> Stateful<Div> {
        let button = div()
            .id("connection")
            .debug_selector(|| "connection".into())
            .size(px(24.))
            .mx(px(-4.))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .child(connection_icon(tab, cx));
        if tab.site_address().is_none() {
            return button;
        }
        let p = palette(cx);
        button
            .rounded(CORNER)
            .cursor_pointer()
            .when(self.is_open(Over::SiteInfo), |button| {
                button.bg(hsla(p.line))
            })
            .hover(move |style| style.bg(hsla(p.line)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    cx.stop_propagation();
                    this.toggle_over(Over::SiteInfo, window, cx);
                }),
            )
    }

    /// "110%" when the page is zoomed; a press sets it back to 100%.
    pub(super) fn zoom_chip(&self, tab: &Tab, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let p = palette(cx);
        (tab.site_address().is_some() && tab.zoom != 100).then(|| {
            div()
                .id("zoom-chip")
                .debug_selector(|| "zoom-chip".into())
                .h(px(22.))
                .px(px(8.))
                .flex()
                .flex_none()
                .items_center()
                .rounded(CORNER)
                .cursor_pointer()
                .text_size(px(12.))
                .font_features(tabular_numbers())
                .text_color(hsla(p.muted))
                .hover(move |style| style.bg(hsla(p.line)))
                .tooltip(hint(key_hint("Reset zoom", "0")))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| {
                        cx.stop_propagation();
                        this.run(Command::ZoomReset, window, cx);
                    }),
                )
                .child(format!("{}%", tab.zoom))
        })
    }
}
