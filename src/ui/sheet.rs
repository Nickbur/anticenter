//! The page as a sheet inside the window (passport "Layout").

use super::Cut;
use super::relief::Relief;
use super::theme::{self, hsla, palette};
use super::{Browser, GAP, new_tab};
use crate::model::page::{Link, Page, links_on};
use crate::model::tabs::host;
use gpui_kit::*;

impl Browser {
    pub(super) fn sheet(&self, window: &Window, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = palette(cx);
        let tab = self.tabs.active();
        let name = tab.address.as_deref().map_or("", host);
        let page = match &tab.page {
            Page::NewTab => {
                new_tab::page(&self.new_tab_search, self.private, cx).into_any_element()
            }
            // Nothing to show yet: the sheet stays empty until the page arrives.
            Page::Loading => div().size_full().into_any_element(),
            Page::Picture(path) => {
                let width = self.sheet_width(window) * f32::from(tab.zoom) / 100.;
                Self::picture(path, width, cx).into_any_element()
            }
            Page::NoPicture => no_picture(name, cx).into_any_element(),
            Page::Own(own) => self.own_page(*own, window, cx).into_any_element(),
            Page::Trouble(trouble) => self.trouble_page(*trouble, name, cx).into_any_element(),
        };
        div()
            .id("sheet")
            .debug_selector(|| "sheet".into())
            .relative()
            .flex_1()
            .min_h_0()
            .mr(GAP)
            // Set into the window like a picture into a frame: a line over it
            // and a lit one under it, both outside the page.
            .rounded(theme::CORNER)
            .set_in(p.surface, p)
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, event: &MouseDownEvent, _, cx| {
                    this.begin_gesture(event.position, cx);
                }),
            )
            .child(
                div()
                    .size_full()
                    .rounded(theme::CORNER)
                    .overflow_hidden()
                    .bg(hsla(p.surface))
                    .child(page),
            )
            .child(corners(p.ground))
            .children(self.find_bar(window, cx))
    }
}

/// GPUI clips to a rectangle, so a picture sticks out of the round corners. A
/// frame in the colour of the window lies over them. Only what is inside the
/// sheet is drawn: outside it stand the buttons of the window.
pub(super) fn corners(ground: u32) -> Div {
    const FRAME: Pixels = px(6.);
    let frame = div()
        .absolute()
        .top(-FRAME)
        .right(-FRAME)
        .bottom(-FRAME)
        .left(-FRAME)
        .border(FRAME)
        .border_color(hsla(ground))
        .rounded(theme::CORNER + FRAME);
    div()
        .debug_selector(|| "sheet-corners".into())
        .absolute()
        .inset_0()
        .overflow_hidden()
        .child(frame)
}

/// How wide the pictures of the demo pages are in their own pixels.
const PICTURE_WIDTH: f32 = 1018.;

impl Browser {
    /// The picture is as wide as the sheet at 100% and scrolls down; zoomed in,
    /// it is wider and scrolls sideways too. Its width is given in pixels: the
    /// image takes its height from a width in pixels only, from a share of the
    /// parent it would keep its own height and be centered in it.
    fn picture(path: &'static str, width: f32, cx: &mut Context<Self>) -> Stateful<Div> {
        let links = links_on(path).iter().enumerate();
        let scale = width / PICTURE_WIDTH;
        let links = links.map(|(at, link)| Self::link_on_picture(at, link, scale, cx));
        let links = links.collect::<Vec<_>>();
        div()
            .id("picture")
            .debug_selector(|| "picture".into())
            .size_full()
            .overflow_scroll()
            .child(
                div()
                    .debug_selector(|| "picture-image".into())
                    .relative()
                    .w(px(width))
                    .mx_auto()
                    .child(img(path).w(px(width)))
                    .children(links),
            )
    }

    /// The place of a link: a press opens it, with the main key or the middle
    /// button in a tab of its own.
    fn link_on_picture(
        at: usize,
        link: &'static Link,
        scale: f32,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let address = link.address;
        let [left, top, width, height] = link.place.map(|length| px(length * scale));
        div()
            .id(("link", at))
            .debug_selector(move || format!("link-{at}"))
            .absolute()
            .left(left)
            .top(top)
            .w(width)
            .h(height)
            .cursor_pointer()
            .on_hover(cx.listener(move |this, over: &bool, _, cx| {
                this.point_at(address, *over, cx);
            }))
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                if event.modifiers().secondary(cx) {
                    this.open_address_in_new_tab(address, window, cx);
                } else {
                    this.open_address(address, window, cx);
                }
            }))
            .on_mouse_up(
                MouseButton::Middle,
                cx.listener(move |this, _, window, cx| {
                    this.open_address_in_new_tab(address, window, cx);
                }),
            )
    }
}

fn no_picture(host: &str, cx: &App) -> Div {
    let p = palette(cx);
    div()
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(8.))
        .child(
            div()
                .max_w_full()
                .px(px(24.))
                .cut()
                .text_size(px(22.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(host.to_string()),
        )
        .child(
            div()
                .text_size(px(15.))
                .text_color(hsla(p.muted))
                .child("This page has no picture: the engine isn't written yet."),
        )
}
