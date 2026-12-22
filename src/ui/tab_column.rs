//! The tabs, one under another (passport "Layout").

use super::command::Command;
use super::menus::has_menu_bar;
use super::motion::{From, appear};
use super::relief::{Lift, Relief};
use super::tab_rows::{BETWEEN, ROW};
use super::theme::{CORNER, hsla, palette};
use super::{
    Browser, GAP, carved, drag_area, has_traffic_lights, hint, small_icon_button, status_bar,
    toolbar,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// The width of the column until it is dragged, and how far it can go.
pub(super) const WIDTH: f32 = 252.;
pub(super) const NARROWEST: f32 = 200.;
pub(super) const WIDEST: f32 = 400.;
/// The strip at the right edge of the column that takes the drag.
const EDGE: f32 = 8.;
/// Under this width of the window the column shows only the discs of the tabs.
pub(super) const NARROW_BELOW: f32 = 860.;
/// The width of the column of discs: a row, with `DISC_LEFT` on each side.
pub(super) const DISCS: f32 = 60.;
/// Where a row of discs starts, from the left of the window.
pub(super) const DISC_LEFT: f32 = 13.;
/// The column keeps this far from the left of the window.
const PADDING: f32 = 10.;
const PRIVATE_HINT: &str = "Private window. Nothing is kept after you close it.";

/// A drag of the column's edge.
#[derive(Clone, Copy, Debug)]
pub(super) struct Drag {
    /// Where the pointer was when it went down, from the left of the window.
    from: f32,
    /// The width then.
    width: f32,
}

/// `width` as a column can be: the default when it was never set, else
/// between the narrowest and the widest.
pub(super) fn fit(width: f32) -> f32 {
    if width.is_finite() && width > 0. {
        width.clamp(NARROWEST, WIDEST)
    } else {
        WIDTH
    }
}

impl Browser {
    /// The window is too narrow for the titles of the tabs.
    pub(super) fn narrow(window: &Window) -> bool {
        f32::from(window.viewport_size().width) < NARROW_BELOW
    }

    /// The column shows only the discs of the tabs: folded by the user, or for
    /// want of room.
    pub(super) fn shows_discs(&self, window: &Window) -> bool {
        if Self::narrow(window) {
            !self.unfolded_over
        } else {
            self.folded
        }
    }

    /// The width the tab column takes from the page; its own width is kept
    /// while it shows only discs.
    pub(super) fn column_width(&self, window: &Window) -> f32 {
        if self.is_folded(window) {
            DISCS
        } else {
            self.column
        }
    }

    /// The place of the column beside the page has room only for the discs.
    pub(super) fn is_folded(&self, window: &Window) -> bool {
        self.folded || Self::narrow(window)
    }

    /// The button under the tabs. A narrow window has no room for the column
    /// beside the page: there it opens over the page, and that is not kept.
    pub(super) fn toggle_column(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if Self::narrow(window) {
            self.unfolded_over = !self.unfolded_over;
        } else {
            self.folded = !self.folded;
            self.window_moved(window, cx);
        }
        self.reveal_active_tab(window, cx);
        cx.notify();
    }

    /// Over the tabs, as high as the toolbar: the menu and the part of the
    /// window to drag it by. On macOS the commands are in the menu bar, and
    /// the buttons of the window stand here alone.
    fn column_top(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let row = div().h(toolbar::HEIGHT).flex().flex_none().items_center();
        let drag = drag_area("drag-column").flex_1().h_full();
        if has_menu_bar(cx) {
            return row.child(drag);
        }
        if !self.shows_discs(window) {
            return row
                .pl(px(toolbar::controls_left(window) - PADDING))
                .child(self.menu_button(window, cx))
                .child(drag);
        }
        // The buttons of a macOS window take the whole row.
        if has_traffic_lights(window) {
            row.child(drag)
        } else {
            row.child(self.menu_button(window, cx))
        }
    }

    /// In the bottom left corner of the window, in line with the status bar: the
    /// button that folds the column. Its icon stands under the discs of the tabs, folded or not.
    fn column_bottom(&self, discs: bool, cx: &mut Context<Self>) -> Div {
        let text = if discs {
            "Expand tabs"
        } else {
            "Collapse tabs"
        };
        let button = small_icon_button("fold-column", "panel", cx)
            .tooltip(hint(text))
            .on_click(cx.listener(|this, _, window, cx| this.toggle_column(window, cx)));
        let place = div().w(ROW).flex().flex_none().justify_center();
        div()
            .h(status_bar::HEIGHT)
            .flex()
            .flex_none()
            .items_center()
            .when(!discs, |row| row.pl(px(DISC_LEFT - PADDING)))
            .child(place.child(button))
            .when(!discs, |row| {
                row.child(drag_area("drag-beside-fold").flex_1().h_full())
            })
    }

    /// The width of the page sheet as drawn now.
    pub(super) fn sheet_width(&self, window: &Window) -> f32 {
        f32::from(window.viewport_size().width) - self.column_width(window) - f32::from(GAP)
    }

    /// The press on the edge of the column starts the drag.
    fn start_drag(&mut self, pointer: Pixels) {
        self.dragging = Some(Drag {
            from: pointer.into(),
            width: self.column,
        });
    }

    /// The pointer moved while the edge is held: the column follows it.
    pub(super) fn drag_column(&mut self, pointer: Pixels, cx: &mut Context<Self>) {
        let Some(drag) = self.dragging else {
            return;
        };
        let moved: f32 = f32::from(pointer) - drag.from;
        self.column = fit(drag.width + moved);
        cx.notify();
    }

    /// What is dragged is let go; the width of the column is kept with the place
    /// of the window.
    pub(super) fn end_drag(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.sliding) {
            cx.notify();
        }
        if self.dragging.take().is_some() {
            self.window_moved(window, cx);
            cx.notify();
        }
    }

    /// The lines of a private window over the tabs; in the folded column only
    /// the mask, with the lines as its tooltip.
    fn private_mark(discs: bool, cx: &App) -> AnyElement {
        let p = palette(cx);
        if discs {
            return div()
                .debug_selector(|| "private-mark".into())
                .id("private-mask")
                .h(ROW)
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .tooltip(hint(PRIVATE_HINT))
                .child(carved("mask", 16., hsla(p.text), p))
                .into_any_element();
        }
        div()
            .debug_selector(|| "private-mark".into())
            .px(px(12.))
            .pb(px(8.))
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(carved("mask", 16., hsla(p.text), p))
                    .child("Private window"),
            )
            .child(
                div()
                    .debug_selector(|| "private-note".into())
                    .pl(px(26.))
                    .text_size(px(12.))
                    .text_color(hsla(p.muted))
                    .child("Nothing is kept after you close it"),
            )
            .into_any_element()
    }

    /// The column in its place beside the page; opened in a narrow window it
    /// lies over the page and leaves the place of the discs behind it.
    pub(super) fn tab_column(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let place = div()
            .relative()
            .w(px(self.column_width(window)))
            .h_full()
            .flex_none();
        if !self.unfolded_over {
            return place.child(self.column_body(window, cx).size_full());
        }
        let p = palette(cx);
        let body = self
            .column_body(window, cx)
            .id("column-over")
            .debug_selector(|| "column-over".into())
            .absolute()
            .top_0()
            .left_0()
            .w(px(self.column))
            .h_full()
            .occlude()
            .border_r_1()
            .border_color(hsla(p.line))
            .floating(p.ground, p, Lift::Dialog)
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.unfolded_over = false;
                cx.notify();
            }));
        place.child(deferred(appear(body, "appear-column", From::Left)).with_priority(1))
    }

    fn column_body(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let discs = self.shows_discs(window);
        let rows = self.tab_rows(discs, cx);
        let column = div()
            .debug_selector(|| "column".into())
            .flex()
            .flex_col()
            .when(discs, |column| column.px(px(DISC_LEFT)))
            .when(!discs, |column| column.pl(px(PADDING)).pr(px(8.)))
            .child(self.column_top(window, cx))
            .when(self.private, |column| {
                column.child(Self::private_mark(discs, cx))
            })
            // Many tabs scroll; the row of the new tab stays in view under them.
            .child(
                div()
                    .id("tabs")
                    .debug_selector(|| "tabs".into())
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .gap(px(BETWEEN))
                    .overflow_y_scroll()
                    .track_scroll(&self.tab_scroll)
                    .children(rows),
            )
            .child(Self::new_tab_row(discs, cx))
            .child(drag_area("drag-under-tabs").flex_1().min_h(px(8.)))
            .child(self.column_bottom(discs, cx))
            // A folded column has no width of its own to drag.
            .when(!discs && !Self::narrow(window), |column| {
                column.child(Self::column_edge(cx))
            });
        self.takes_rows(column, cx)
    }

    fn new_tab_row(discs: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = palette(cx);
        div()
            .id("new-tab")
            .debug_selector(|| "new-tab".into())
            .h(ROW)
            .mt(px(BETWEEN))
            .flex()
            .flex_none()
            .items_center()
            .rounded(CORNER)
            .cursor_pointer()
            .text_color(hsla(p.muted))
            .hover(move |style| style.bg(hsla(p.hover)))
            .tooltip(hint(Command::NewTab.hint()))
            .on_click(cx.listener(|this, _, window, cx| this.open_tab(window, cx)))
            .when(discs, |row| row.w(ROW).justify_center())
            .when(!discs, |row| row.px(px(12.)).gap(px(10.)))
            .child(carved("plus", 16., hsla(p.muted), p))
            .when(!discs, |row| row.child("New tab"))
    }

    /// The strip at the right of the column that changes its width.
    fn column_edge(cx: &mut Context<Self>) -> Stateful<Div> {
        div()
            .id("column-edge")
            .debug_selector(|| "column-edge".into())
            .absolute()
            .top_0()
            .right_0()
            .bottom_0()
            .w(px(EDGE))
            .cursor_col_resize()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, _, cx| {
                    this.start_drag(event.position.x);
                    cx.stop_propagation();
                }),
            )
    }
}
