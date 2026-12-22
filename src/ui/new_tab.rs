//! The page of a new tab: the logo and a field to search from.

use super::carved;
use super::relief::Relief;
use super::theme::{CORNER, hsla, palette};
use crate::assets::LOGO;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub(super) fn page(search: &Entity<InputState>, private: bool, cx: &App) -> Div {
    let p = palette(cx);
    div()
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(28.))
        // The middle of a page looks centered a little above the real middle.
        .pb(px(80.))
        .child(img(LOGO).size(px(72.)))
        .child(
            div()
                .id("new-tab-search")
                .debug_selector(|| "new-tab-search".into())
                .w(px(520.))
                .max_w(relative(0.8))
                .h(px(44.))
                .px(px(20.))
                .flex()
                .items_center()
                .gap(px(12.))
                .rounded(CORNER)
                .border_1()
                .border_color(hsla(p.line))
                .recessed(p.field, p)
                .text_size(px(15.))
                .child(carved("search", 18., hsla(p.muted), p))
                .child(
                    div().flex_1().min_w_0().child(
                        Input::new(search)
                            .appearance(false)
                            .bordered(false)
                            .focus_bordered(false)
                            .px_0()
                            .text_size(px(15.)),
                    ),
                ),
        )
        .when(private, |page| {
            page.child(
                div()
                    .debug_selector(|| "private-reminder".into())
                    .max_w(px(520.))
                    .text_color(hsla(p.muted))
                    .child(
                        "Your internet provider and the sites themselves still see that you visit them.",
                    ),
            )
        })
}
