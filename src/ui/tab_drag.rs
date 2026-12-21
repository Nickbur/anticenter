//! Tabs and groups dragged through the column (AC34). The upper and the lower
//! part of a row mean "before" and "after" it; the middle of a tab makes a
//! group with it, and the rest of a heading leads into its group.

use super::Browser;
use super::tab_rows::BETWEEN;
use super::theme::{CORNER, Palette, hsla, palette};
use crate::model::tabs::groups::{Row, Spot};
use gpui_kit::*;

/// The share of a row, at its top and at its bottom, that means a place beside
/// it.
const EDGE: f32 = 0.3;
/// Closer than this to an end of the list, a dragged row scrolls it.
const NEAR: Pixels = px(24.);
/// How far the list scrolls in one frame.
const STEP: Pixels = px(5.);

/// What is dragged. The rows of another window mean nothing here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct DraggedRow {
    pub row: Row,
    /// The number of the window.
    pub window: u64,
}

/// A drag in progress, as of the last move of the pointer.
#[derive(Clone, Copy, Debug)]
pub(super) struct Moving {
    row: Row,
    /// Where it goes if it is let go now.
    spot: Option<Spot>,
    /// The list scrolls under the pointer.
    scrolls: bool,
}

/// How a row shows that something would land at it.
#[derive(Clone, Copy, Debug)]
pub(super) enum Landing {
    /// A line at the top or at the bottom, in the colour of the group the tab
    /// would be in.
    Beside {
        below: bool,
        group: Option<u32>,
    },
    Onto,
}

impl Landing {
    pub(super) fn mark(self, p: Palette) -> Div {
        let mark = div()
            .debug_selector(|| "landing".into())
            .absolute()
            .rounded(CORNER);
        match self {
            Landing::Onto => mark.size_full().top_0().left_0().bg(hsla(p.select)),
            Landing::Beside { below, group } => {
                let line = mark
                    .left(px(6.))
                    .right(px(6.))
                    .h(px(2.))
                    .bg(hsla(group.unwrap_or(p.text)));
                if below { line.bottom_0() } else { line.top_0() }
            }
        }
    }
}

impl Browser {
    /// The drag in progress. The state of one that ended elsewhere stays until
    /// the next begins, and means nothing.
    fn moving(&self, cx: &App) -> Option<Moving> {
        self.moving.filter(|_| cx.has_active_drag())
    }

    pub(super) fn is_dragged(&self, row: Row, cx: &App) -> bool {
        self.moving(cx).is_some_and(|moving| moving.row == row)
    }

    /// What `row` shows of the place the dragged row would land at.
    pub(super) fn landing(&self, row: Row, cx: &App) -> Option<Landing> {
        let spot = self.moving(cx)?.spot?;
        // After a group is under the last of its rows.
        let at = match spot {
            Spot::After(Row::Group(group)) => self.last_row_of(group),
            _ => spot.row(),
        };
        if at != row {
            return None;
        }
        let group = match spot.row() {
            Row::Tab(tab) => self.tabs.group_of(tab),
            Row::Group(_) => None,
        };
        let group = group.and_then(|group| self.group_colour(group, palette(cx)));
        Some(match spot {
            Spot::Onto(_) => Landing::Onto,
            Spot::Before(_) => Landing::Beside {
                below: false,
                group,
            },
            Spot::After(_) => Landing::Beside { below: true, group },
        })
    }

    /// The dragged row would go into this one, not beside it.
    pub(super) fn takes(&self, row: Row, cx: &App) -> bool {
        matches!(self.landing(row, cx), Some(Landing::Onto))
    }

    fn last_row_of(&self, group: u64) -> Row {
        let tabs = self.tabs.rows().into_iter().rev();
        tabs.filter(|row| matches!(row, Row::Tab(_)))
            .find(|row| matches!(row, Row::Tab(tab) if self.tabs.group_of(*tab) == Some(group)))
            .unwrap_or(Row::Group(group))
    }

    /// Makes the column a place where rows can be dropped.
    pub(super) fn takes_rows(&self, column: Div, cx: &mut Context<Self>) -> Div {
        column
            .on_drag_move(
                cx.listener(|this, event: &DragMoveEvent<DraggedRow>, window, cx| {
                    let dragged = *event.drag(cx);
                    if dragged.window != this.number {
                        return;
                    }
                    let pointer = event.event.position;
                    let inside = event.bounds.contains(&pointer);
                    let scrolls = this.moving.is_some_and(|moving| moving.scrolls);
                    this.moving = Some(Moving {
                        row: dragged.row,
                        spot: this.spot_at(pointer, dragged.row).filter(|_| inside),
                        scrolls: scrolls && inside,
                    });
                    if inside && !scrolls {
                        this.scroll_under_drag(window, cx);
                    }
                    cx.notify();
                }),
            )
            .on_drop(cx.listener(|this, dragged: &DraggedRow, window, cx| {
                this.drop_row(*dragged, window, cx);
            }))
    }

    fn drop_row(&mut self, dragged: DraggedRow, window: &mut Window, cx: &mut Context<Self>) {
        let spot = self.moving.take().and_then(|moving| moving.spot);
        let Some(spot) = spot.filter(|_| dragged.window == self.number) else {
            return;
        };
        match dragged.row {
            Row::Tab(tab) => {
                if let Some(group) = self.tabs.move_tab(tab, spot) {
                    self.edit_group(group, window.mouse_position(), window, cx);
                }
            }
            Row::Group(group) => self.tabs.move_group(group, spot),
        }
        self.reveal_active_tab(window, cx);
        cx.notify();
    }

    /// Where a row goes if it is let go at `pointer`; nowhere over itself.
    fn spot_at(&self, pointer: Point<Pixels>, dragged: Row) -> Option<Spot> {
        let rows = self.tabs.rows();
        let y = pointer.y - self.tab_scroll.offset().y;
        let under = |at: usize| {
            let row = self.tab_scroll.bounds_for_item(at)?;
            (y < row.bottom() + px(BETWEEN)).then(|| (y - row.top()) / row.size.height)
        };
        let below_all = pointer.y > self.tab_scroll.bounds().bottom();
        let found = (0..rows.len())
            .find_map(|at| Some((rows[at], under(at)?)))
            .filter(|_| !below_all);
        match found {
            Some((row, share)) => self.spot_on(row, share, dragged),
            // Under the last row: the end of the list, outside its group.
            None => rows.last().map(|row| Spot::After(self.whole(*row))),
        }
    }

    /// The group a row belongs to, as a row; a tab without a group is its own.
    fn whole(&self, row: Row) -> Row {
        match row {
            Row::Tab(tab) => self.tabs.group_of(tab).map_or(row, Row::Group),
            Row::Group(_) => row,
        }
    }

    /// `share` is how far down the row the pointer is, from 0 to 1.
    fn spot_on(&self, row: Row, share: f32, dragged: Row) -> Option<Spot> {
        if row == dragged {
            return None;
        }
        if let Row::Group(_) = dragged {
            // A group stands beside another one, never inside it.
            let whole = self.whole(row);
            let before = share < 0.5 && whole == row;
            let spot = if before { Spot::Before } else { Spot::After };
            return (whole != dragged).then(|| spot(whole));
        }
        Some(match row {
            _ if share < EDGE => Spot::Before(row),
            Row::Tab(_) if share > 1. - EDGE => Spot::After(row),
            _ => Spot::Onto(row),
        })
    }

    /// Scrolls the list frame by frame while the dragged row is near one of its
    /// ends.
    fn scroll_under_drag(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(row) = self.moving(cx).map(|moving| moving.row) else {
            return;
        };
        let (list, pointer) = (self.tab_scroll.bounds(), window.mouse_position());
        let step = if pointer.y < list.top() + NEAR {
            STEP
        } else if pointer.y > list.bottom() - NEAR {
            -STEP
        } else {
            px(0.)
        };
        let offset = self.tab_scroll.offset();
        let y = (offset.y + step).clamp(-self.tab_scroll.max_offset().y, px(0.));
        let scrolls = y != offset.y;
        if scrolls {
            self.tab_scroll.set_offset(point(offset.x, y));
            cx.on_next_frame(window, |this, window, cx| {
                // The pointer may have left the column meanwhile.
                if this.moving.is_some_and(|moving| moving.scrolls) {
                    this.scroll_under_drag(window, cx);
                }
            });
        }
        self.moving = Some(Moving {
            row,
            spot: self.spot_at(pointer, row),
            scrolls,
        });
        cx.notify();
    }
}
