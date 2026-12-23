//! What opens over the page: one popover at a time, hung under its button
//! (spec 9.1). A popover closes by Escape, by a press outside it, by a second
//! press on its button and when the tab or the page changes.

mod asks;
mod blocking;
mod closed_tabs;
mod downloads;
mod menu;
mod page_size;
mod site_info;
mod star;
mod tab_menu;

use super::menus::has_menu_bar;
use super::motion::{From, appear};
use super::relief::{CUT_INSET, Lift, Relief};
use super::theme::{CORNER, hsla, palette};
use super::{Answers, Browser};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub(super) use downloads::{bar, shortened};
pub(super) use star::Star;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Over {
    SiteInfo,
    /// What the page in front asks for.
    Asks,
    Blocking,
    Downloads,
    ClosedTabs,
    /// Over the size of the page in the status bar.
    PageSize,
    Menu,
    Star,
    /// The menu of a tab, by its id.
    Tab(u64),
    /// The editor of a group of tabs, by its id.
    Group(u64),
}

/// Which edge of its button a popover lines up with, and that it opens upwards
/// from the status bar.
#[derive(Clone, Copy)]
pub(super) enum Side {
    Left,
    Right,
    /// Over the button, at its right edge.
    Above,
}

/// The toolbar's buttons are 34 px high; the popover hangs 6 px under them.
const BELOW: Pixels = px(40.);
/// A popover keeps this far from the edges of the window.
pub(super) const MARGIN: f32 = 8.;
/// Where a popover starts, from the top of the window: the toolbar, then the
/// 6 px under its buttons.
pub(super) const TOP: f32 = 47.;

impl Browser {
    pub(super) fn is_open(&self, over: Over) -> bool {
        self.over == Some(over)
    }

    pub(super) fn open_over(&mut self, over: Over, window: &mut Window, cx: &mut Context<Self>) {
        // With the commands in the menu bar the window has no menu to open.
        if over == Over::Menu && has_menu_bar(cx) {
            return;
        }
        self.over = Some(over);
        self.press_closed = None;
        self.menu_row = None;
        self.cleared = None;
        self.list = None;
        // The column that lies over the page stays under a popover of its own.
        self.unfolded_over &= matches!(over, Over::Tab(_) | Over::Group(_));
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Closes the popover and gives the keys back to the window: a field
    /// inside it may have held them.
    pub(super) fn close_over(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(over) = self.over.take() {
            if over == Over::Asks {
                self.tabs.active_mut().asks = None;
            }
            window.focus(&self.focus, cx);
            cx.notify();
        }
    }

    /// The press of a button: opens its popover, or closes it when it is open.
    pub(super) fn toggle_over(&mut self, over: Over, window: &mut Window, cx: &mut Context<Self>) {
        // A press outside a popover closes it before the press reaches the
        // button; on its own button that must not open it again.
        if self.press_closed == Some(over) {
            self.press_closed = None;
        } else if self.is_open(over) {
            self.close_over(window, cx);
        } else if over == Over::Star {
            self.bookmark_page(window, cx);
        } else {
            self.open_over(over, window, cx);
        }
    }

    /// Escape: a dialog closes first, then the popover, then the find bar.
    pub(super) fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.dialog.is_some() {
            self.close_dialog(window, cx);
        } else if self.over.is_some() {
            self.close_over(window, cx);
        } else {
            self.close_find(window, cx);
        }
    }

    /// The popover of `over` under the button it hangs from, while it is open.
    /// `content` draws what is in it. However the window is sized, the popover
    /// keeps `MARGIN` from its edges: the invisible margin around it is what
    /// the window's edge is held away by.
    pub(super) fn popover(
        &self,
        over: Over,
        side: Side,
        content: impl FnOnce() -> Stateful<Div>,
    ) -> Option<Deferred> {
        if !self.is_open(over) {
            return None;
        }
        // The star and the shield stand in the field, under its border of 2 px
        // and the inset of the cut.
        let top = if matches!(over, Over::Star | Over::Blocking) {
            BELOW - px(2.) - CUT_INSET
        } else {
            BELOW
        };
        let (corner, aside) = match side {
            Side::Right => (Anchor::TopRight, px(MARGIN)),
            Side::Left => (Anchor::TopLeft, px(-MARGIN)),
            Side::Above => (Anchor::BottomRight, px(MARGIN)),
        };
        let above = matches!(side, Side::Above);
        let from = if above { From::Below } else { From::Above };
        let held = div()
            .px(px(MARGIN))
            .when(!above, |held| held.pb(px(MARGIN)))
            .when(above, |held| held.pt(px(MARGIN)))
            .child(appear(content(), appear_id(over), from));
        let placed = anchored()
            .anchor(corner)
            .offset(point(aside, px(0.)))
            .snap_to_window()
            .child(held);
        let anchor = div()
            .absolute()
            .top(if above { px(-6.) } else { top })
            .when(!matches!(side, Side::Left), |anchor| anchor.right_0())
            .when(matches!(side, Side::Left), |anchor| anchor.left_0())
            .child(placed);
        Some(deferred(anchor).with_priority(1))
    }

    /// A popover with its top left corner at `at`, moved as far as it takes to
    /// stay in the window.
    fn held_at(&self, over: Over, at: Point<Pixels>, content: Stateful<Div>) -> Deferred {
        let held = div()
            .p(px(MARGIN))
            .child(appear(content, appear_id(over), From::Above));
        let placed = anchored()
            .position(at - point(px(MARGIN), px(MARGIN)))
            .snap_to_window()
            .child(held);
        deferred(placed).with_priority(2)
    }

    /// A button at the end of the address field that opens `over`.
    fn field_button(&self, id: &'static str, over: Over, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = palette(cx);
        div()
            .id(id)
            .debug_selector(move || id.to_string())
            .h(px(26.))
            .min_w(px(26.))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .rounded(CORNER)
            .cursor_pointer()
            .answers(p.line, self.is_open(over), p)
            // On press, like the buttons of the toolbar, and not into the field
            // around it, which would take the press for its own.
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.toggle_over(over, window, cx);
                }),
            )
    }

    /// A button of the address field with its popover under it.
    fn hung_in_field(
        &self,
        over: Over,
        button: Stateful<Div>,
        content: impl FnOnce() -> Stateful<Div>,
    ) -> Div {
        div()
            .relative()
            .h_full()
            .flex()
            .flex_none()
            .items_center()
            .child(button)
            .children(self.popover(over, Side::Right, content))
    }
}

/// What the coming in of the popover of `over` is known by: a new popover
/// comes in afresh, one that stays open does not.
fn appear_id(over: Over) -> ElementId {
    ElementId::Name(format!("appear-{over:?}").into())
}

/// The box of a popover: `surface`, round corners, a hairline and a shadow.
/// A press outside it closes it. It is as wide as asked, but not wider than
/// the window less its margins, and as high as the window allows, then its
/// content scrolls.
pub(super) fn frame(
    id: &'static str,
    width: f32,
    padding: f32,
    window: &Window,
    cx: &mut Context<Browser>,
) -> Stateful<Div> {
    let p = palette(cx);
    let viewport = window.viewport_size();
    div()
        .id(id)
        .debug_selector(|| id.to_string())
        .w(px(width))
        .max_w(viewport.width - px(2. * MARGIN))
        .max_h(viewport.height - px(TOP + MARGIN))
        .p(px(padding))
        .flex()
        .flex_col()
        .occlude()
        .overflow_y_scroll()
        .rounded(CORNER)
        .border_1()
        .border_color(hsla(p.line))
        .floating(p.surface, p, Lift::Popover)
        .text_color(hsla(p.text))
        .text_size(px(13.))
        .on_mouse_down_out(cx.listener(|this, _, window, cx| {
            this.press_closed = this.over;
            this.close_over(window, cx);
        }))
}

/// The heading of a popover.
pub(super) fn heading(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(15.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text.into())
}

/// "14 requests blocked", "1 request blocked".
pub(super) fn requests_blocked(count: u32) -> String {
    let plural = if count == 1 { "" } else { "s" };
    format!("{count} request{plural} blocked")
}

#[cfg(test)]
mod tests {
    use super::requests_blocked;

    #[test]
    fn requests_are_counted_in_the_right_plural() {
        assert_eq!(requests_blocked(0), "0 requests blocked");
        assert_eq!(requests_blocked(1), "1 request blocked");
        assert_eq!(requests_blocked(14), "14 requests blocked");
    }
}
