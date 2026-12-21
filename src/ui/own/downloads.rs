//! The page of the downloads: the list of the popover, by day.

use super::{Head, action, day_heading, empty, list, nothing_found, on_hover, row};
use crate::model::downloads::{Download, State};
use crate::ui::over::{bar, shortened};
use crate::ui::theme::{hsla, palette};
use crate::ui::{Browser, Cut, hint, small_icon_button};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// The most characters of a name a row shows, cut in its middle.
const NAME_CHARS: usize = 56;
const ADDRESS_WIDTH: f32 = 220.;

impl Browser {
    pub(super) fn downloads_page(&self, window: &Window, cx: &Context<Self>) -> Stateful<Div> {
        let p = palette(cx);
        let narrow = self.list_narrow(window);
        let query = self.own.downloads_search.read(cx).value().to_string();
        let data = self.data(cx);
        let today = data.clock.today();
        let days = data.downloads.days(&query);
        let body = if data.downloads.list().is_empty() {
            empty(
                "downloads-page-empty",
                "Nothing downloaded yet",
                "Files you save from pages are listed here, PDF files as well.",
                None,
                cx,
            )
        } else if days.is_empty() {
            nothing_found(
                "downloads-nothing-found",
                "downloads-clear-search",
                &query,
                &self.own.downloads_search,
                cx,
            )
        } else {
            let mut column = div().flex().flex_col();
            for (at, day) in days.iter().enumerate() {
                let rows = day
                    .items
                    .iter()
                    .map(|download| self.download_page_row(download, narrow, cx))
                    .collect();
                column = column
                    .child(day_heading(day.date, today, at == 0))
                    .child(list(rows, p));
            }
            column
        };
        let finished = data.downloads.any_finished();
        let clear = action("downloads-clear-finished", "Clear finished", finished, cx).when(
            finished,
            |button| {
                button.on_click(cx.listener(|this, _, _, cx| {
                    this.edit(cx, |store| store.downloads.clear_finished());
                }))
            },
        );
        self.frame(
            Head {
                id: "downloads-page",
                heading: "Downloads",
                search: ("downloads-search", &self.own.downloads_search),
                scroll: None,
            },
            vec![clear.into_any_element()],
            body.into_any_element(),
            window,
            cx,
        )
    }

    fn download_page_row(
        &self,
        download: &Download,
        narrow: bool,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let p = palette(cx);
        let id = download.id;
        let tone = match download.state {
            State::Failed(_) => p.danger,
            _ => p.muted,
        };
        let text = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(
                div()
                    .cut_middle()
                    .child(shortened(&download.name, NAME_CHARS)),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .cut()
                    .text_color(hsla(tone))
                    .child(download.page_status()),
            )
            .when_some(self.running_share(download), |text, share| {
                text.child(bar(format!("download-bar-{id}"), share, cx))
            });
        let source = download
            .address
            .split_once("://")
            .map_or(download.address.as_str(), |(_, rest)| rest)
            .to_string();
        let remove = small_icon_button(format!("download-remove-{id}"), "close", cx)
            .tooltip(hint("Remove from list"))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.edit(cx, |store| store.downloads.remove(id));
            }));
        row(("download-row", id), format!("download-row-{id}"), cx)
            .child(text)
            .when(!narrow, |row| {
                row.child(
                    div()
                        .w(px(ADDRESS_WIDTH))
                        .flex_none()
                        .cut()
                        .text_size(px(12.))
                        .text_color(hsla(p.muted))
                        .child(source),
                )
            })
            .child(self.download_button(download, cx))
            // A running download is cancelled, not removed.
            .child(
                div()
                    .size(px(34.))
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .when(!download.is_running(), |slot| slot.child(on_hover(remove))),
            )
    }
}
