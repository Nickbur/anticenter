//! The page of the history: the visits by day, with search and clearing.

use super::{Head, ROW, action, day_heading, empty, heading_height, nothing_found, on_hover, row};
use crate::model::clock;
use crate::model::history::{Day, Span, Visit};
use crate::model::tabs::{first_letter, host};
use crate::ui::dialog::{Content, Dialog};
use crate::ui::theme::{hsla, palette, tabular_numbers};
use crate::ui::{Browser, Cut, choice_row, disc, hint, small_icon_button};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use jiff::civil::Date;

const TIME_WIDTH: f32 = 44.;
/// The host stands after the title and gives way to it.
const HOST_WIDTH: f32 = 180.;
/// A history of more visits than this draws only the rows in view.
const WINDOWED_FROM: usize = 300;
/// Where the first day starts in the page: the space over the heading, the
/// heading, the search row and the gaps. It only has to be about right, as
/// the rows drawn reach well beyond the view.
const LIST_TOP: f32 = 160.;
/// How far beyond the view rows are drawn.
const OVERDRAW: f32 = 600.;

impl Browser {
    pub(super) fn history_page(&self, window: &Window, cx: &Context<Self>) -> Stateful<Div> {
        let query = self.own.history_search.read(cx).value().to_string();
        let data = self.data(cx);
        let today = data.clock.today();
        let days = data.history.days(&query);
        let empty_history = data.history.is_empty();
        let body = if empty_history {
            empty(
                "history-empty",
                "No history yet",
                "Pages you visit are listed here. Private windows leave nothing.",
                None,
                cx,
            )
        } else if days.is_empty() {
            nothing_found(
                "history-nothing-found",
                "history-clear-search",
                &query,
                &self.own.history_search,
                cx,
            )
        } else {
            self.day_blocks(&days, today, window, cx)
        };
        let clear = action("history-clear", "Clear history", !empty_history, cx).when(
            !empty_history,
            |button| {
                button.on_click(cx.listener(|this, _, window, cx| {
                    this.show_dialog(Dialog::ClearHistory(Span::LastHour), window, cx);
                }))
            },
        );
        self.frame(
            Head {
                id: "history-page",
                heading: "History",
                search: ("history-search", &self.own.history_search),
                scroll: Some(&self.own.history_scroll),
            },
            vec![clear.into_any_element()],
            body.into_any_element(),
            window,
            cx,
        )
    }

    /// The days with their rows. A long history draws only the rows that are
    /// in view and a little beyond; the others are spaces of the height they
    /// would have, so that the scroll bar and the places of the rows stay what
    /// they are.
    fn day_blocks(
        &self,
        days: &[Day<'_>],
        today: Date,
        window: &Window,
        cx: &Context<Self>,
    ) -> Div {
        let p = palette(cx);
        let total: usize = days.iter().map(|day| day.visits.len()).sum();
        let (from, to) = if total > WINDOWED_FROM {
            self.visible_span(window)
        } else {
            (f32::MIN, f32::MAX)
        };
        let row = f32::from(ROW);
        let mut column = div().flex().flex_col();
        let mut top = 0.;
        for (at, day) in days.iter().enumerate() {
            let heading = heading_height(at == 0);
            let rows = day.visits.len();
            // The line over the rows is 1 px.
            let end = top + heading + 1. + row * rows as f32;
            let first = (((from - (top + heading + 1.)) / row).floor().max(0.) as usize).min(rows);
            let last = (((to - (top + heading + 1.)) / row).ceil().max(0.) as usize).min(rows);
            top = end;
            let space = |count: usize| div().flex_none().h(px(row * count as f32));
            let visible = if first >= last {
                Vec::new()
            } else {
                day.visits[first..last]
                    .iter()
                    .map(|visit| self.visit_row(visit, cx))
                    .collect()
            };
            column = column.child(day_heading(day.date, today, at == 0)).child(
                div()
                    .flex()
                    .flex_col()
                    .border_t_1()
                    .border_color(hsla(p.line))
                    .child(space(first))
                    .children(visible)
                    .child(space(rows - last.max(first))),
            );
        }
        column
    }

    /// The part of the list that is in view, with room on both sides, as
    /// distances from the first day's top.
    fn visible_span(&self, window: &Window) -> (f32, f32) {
        let scroll = &self.own.history_scroll;
        let height = f32::from(scroll.bounds().size.height);
        let height = if height > 0. {
            height
        } else {
            f32::from(window.viewport_size().height)
        };
        let scrolled = (-f32::from(scroll.offset().y)).max(0.);
        (
            scrolled - LIST_TOP - OVERDRAW,
            scrolled + height - LIST_TOP + OVERDRAW,
        )
    }

    fn visit_row(&self, visit: &Visit, cx: &Context<Self>) -> Stateful<Div> {
        let p = palette(cx);
        let id = visit.id;
        let address = visit.entry.address.clone();
        let pointed = address.clone();
        let remove = small_icon_button(format!("history-remove-{id}"), "close", cx)
            .tooltip(hint("Remove from history"))
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.edit(cx, |store| store.history.remove(id));
            }));
        row(("history-row", id), format!("history-row-{id}"), cx)
            .cursor_pointer()
            .on_hover(cx.listener(move |this, over: &bool, _, cx| {
                this.point_at(&pointed, *over, cx);
            }))
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                if event.modifiers().secondary(cx) {
                    this.open_address_in_new_tab(&address, window, cx);
                } else {
                    this.open_address(&address, window, cx);
                }
            }))
            .child(
                div()
                    .w(px(TIME_WIDTH))
                    .flex_none()
                    .flex()
                    .justify_end()
                    .text_color(hsla(p.muted))
                    .font_features(tabular_numbers())
                    .child(clock::time_text(visit.at)),
            )
            .child(disc(first_letter(host(&visit.entry.address)), cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .cut()
                    .child(visit.entry.title.clone()),
            )
            .child(
                div()
                    .max_w(px(HOST_WIDTH))
                    .min_w_0()
                    .cut()
                    .text_color(hsla(p.muted))
                    .child(host(&visit.entry.address).to_string()),
            )
            .child(on_hover(remove))
    }

    /// The dialog that asks how far back to forget.
    pub(in crate::ui) fn clear_history_content(
        &self,
        chosen: Span,
        cx: &mut Context<Self>,
    ) -> Content {
        let p = palette(cx);
        let choices = Span::ALL.map(|span| {
            choice_row(
                format!("clear-span-{}", span.id()),
                span.label(),
                span == chosen,
                p,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.dialog = Some(Dialog::ClearHistory(span));
                cx.notify();
            }))
        });
        Content {
            heading: "Clear history".into(),
            // The marks stand under the heading; the pills of the rows reach out.
            body: div()
                .mx(px(-6.))
                .flex()
                .flex_col()
                .children(choices)
                .into_any_element(),
            accept: "Clear history",
            danger: true,
            enabled: true,
        }
    }
}
