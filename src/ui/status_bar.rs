//! The bar under the page (AC37): on the left where a link leads, or how far the
//! page has loaded; on the right what the page weighs and its zoom.

use super::address::address_line;
use super::command::{Command, key_hint};
use super::over::{Over, Side, bar};
use super::theme::{CORNER, hsla, palette, tabular_numbers};
use super::{Browser, GAP, hint, measured};
use crate::model::downloads::{size_text, speed_text};
use crate::model::tabs::{Tab, zoom_at, zoom_share};
use crate::model::text::counted;
use crate::model::weight::scaled;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub(super) const HEIGHT: Pixels = px(30.);
/// The buttons in the bar.
const BUTTON: Pixels = px(22.);
/// The size of a page has the same width from "9 KB" to "100.0 MB".
const SIZE: Pixels = px(68.);
/// The line of the zoom, from the least to the most.
const TRACK: f32 = 120.;
const KNOB: f32 = 12.;
/// The levels with a mark under the line; 100% has the longer one.
const MARKS: [u16; 5] = [25, 50, 100, 200, 500];

impl Browser {
    pub(super) fn status_bar(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let p = palette(cx);
        let tab = self.tabs.active();
        let left = if tab.is_loading() {
            Some(self.load_progress(tab, cx))
        } else {
            self.link
                .as_deref()
                .map(|link| address_line(link, cx).debug_selector(|| "link-target".into()))
        };
        div()
            .debug_selector(|| "status-bar".into())
            .h(HEIGHT)
            .pl(px(10.))
            .pr(GAP)
            .flex()
            .flex_none()
            .items_center()
            .gap(px(14.))
            .text_size(px(12.))
            .text_color(hsla(p.muted))
            .child(div().flex_1().min_w_0().children(left))
            .children(self.page_size_button(tab, window, cx))
            .children(self.zoom_slider(tab, cx))
    }

    /// The bar that fills all the free room, and how many requests are done.
    fn load_progress(&self, tab: &Tab, cx: &mut Context<Self>) -> Div {
        let share = self.load_share(tab.id, cx);
        let text = tab.weight.as_ref().map(|weight| {
            let all = weight.requests();
            let done = scaled(all.into(), share);
            let rest = format!(
                "of {}, {}",
                counted(all, "request", "requests"),
                speed_text(weight.speed())
            );
            (format!("{done} {rest}"), format!("{all} {rest}"))
        });
        div()
            .debug_selector(|| "load-progress".into())
            .flex()
            .items_center()
            .gap(px(14.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(bar("load-bar".into(), share, cx)),
            )
            .children(text.map(|(now, last)| {
                // As wide as it will be at the end: the bar must not shrink when
                // the number gets another digit.
                div()
                    .relative()
                    .flex_none()
                    .font_features(tabular_numbers())
                    .child(div().invisible().child(last))
                    .child(div().absolute().top_0().right_0().child(now))
            }))
    }

    /// How much was loaded for the page, or has come by now. It stands in the
    /// same place while the page loads and after. A press shows from where the
    /// page came and of what it is.
    fn page_size_button(&self, tab: &Tab, window: &Window, cx: &mut Context<Self>) -> Option<Div> {
        let p = palette(cx);
        let mut weight = tab.weight.clone()?;
        if tab.is_loading() {
            weight = weight.stopped_at(self.load_share(tab.id, cx));
        }
        let button = div()
            .id("page-size")
            .debug_selector(|| "page-size".into())
            .h(BUTTON)
            .min_w(SIZE)
            .px(px(8.))
            .flex()
            .items_center()
            .justify_end()
            .rounded(CORNER)
            .cursor_pointer()
            .font_features(tabular_numbers())
            .when(self.is_open(Over::PageSize), |button| {
                button.bg(hsla(p.line))
            })
            .hover(move |style| style.bg(hsla(p.line)))
            .when(!self.is_open(Over::PageSize), |button| {
                button.tooltip(hint("Page size"))
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| this.toggle_over(Over::PageSize, window, cx)),
            )
            .child(size_text(weight.total()));
        Some(
            div()
                .relative()
                .flex_none()
                .child(button)
                .children(self.popover(Over::PageSize, Side::Above, || {
                    self.page_size_popover(&weight, window, cx)
                })),
        )
    }

    /// The line with a knob, and the level in percent, which sets it back.
    /// Pages of the browser and an empty tab have no zoom.
    fn zoom_slider(&self, tab: &Tab, cx: &mut Context<Self>) -> Option<Div> {
        tab.site_address()?;
        let p = palette(cx);
        let marks = MARKS.map(|zoom| {
            let height = if zoom == 100 { 5. } else { 3. };
            div()
                .absolute()
                .left(px(zoom_share(zoom) * TRACK + KNOB / 2. - 0.5))
                .top(px(14.))
                .w(px(1.))
                .h(px(height))
                .bg(hsla(p.input))
        });
        let knob = div()
            .debug_selector(|| "zoom-knob".into())
            .absolute()
            .left(px(zoom_share(tab.zoom) * TRACK))
            .top(px((f32::from(BUTTON) - KNOB) / 2.))
            .size(px(KNOB))
            .rounded_full()
            .bg(hsla(if self.sliding { p.text } else { p.muted }))
            .group_hover("zoom-slider", move |style| style.bg(hsla(p.text)));
        let slider = div()
            .id("zoom-slider")
            .debug_selector(|| "zoom-slider".into())
            .group("zoom-slider")
            .relative()
            .w(px(TRACK + KNOB))
            .h(BUTTON)
            .flex_none()
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    if event.click_count == 2 {
                        this.run(Command::ZoomReset, window, cx);
                    } else {
                        this.sliding = true;
                        this.slide_zoom(event.position.x, cx);
                    }
                }),
            )
            .child(measured(&self.zoom_bounds))
            .child(
                div()
                    .absolute()
                    .left(px(KNOB / 2.))
                    .top(px(10.))
                    .w(px(TRACK))
                    .h(px(2.))
                    .bg(hsla(p.input)),
            )
            .children(marks)
            .child(knob);
        let level = div()
            .id("zoom-percent")
            .debug_selector(|| "zoom-percent".into())
            .w(px(44.))
            .h(BUTTON)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .rounded(CORNER)
            .cursor_pointer()
            .font_features(tabular_numbers())
            .hover(move |style| style.bg(hsla(p.line)))
            .tooltip(hint(key_hint("Reset zoom", "0")))
            .on_click(cx.listener(|this, _, window, cx| {
                this.run(Command::ZoomReset, window, cx);
            }))
            .child(format!("{}%", tab.zoom));
        Some(
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(4.))
                .child(slider)
                .child(level),
        )
    }

    /// While the knob is held, the zoom follows the pointer.
    pub(super) fn slide_zoom(&mut self, pointer: Pixels, cx: &mut Context<Self>) {
        let Some(slider) = self.zoom_bounds.get().filter(|_| self.sliding) else {
            return;
        };
        let along = f32::from(pointer - slider.left()) - KNOB / 2.;
        let zoom = zoom_at(along / TRACK);
        let tab = self.tabs.active_mut();
        if tab.zoom != zoom {
            tab.zoom = zoom;
            self.keep_zoom(cx);
        }
        cx.notify();
    }

    /// The pointer is over a link that leads to `address`, or has left it.
    pub(super) fn point_at(&mut self, address: &str, over: bool, cx: &mut Context<Self>) {
        let link = over.then(|| address.to_string());
        // Another link may have the pointer already when this one loses it.
        if over || self.link.as_deref() == Some(address) {
            self.link = link;
            cx.notify();
        }
    }
}
