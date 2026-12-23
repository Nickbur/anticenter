//! The rows of the blocking section.

use super::{setting_row, stacked_row};
use crate::model::blocking::Kind;
use crate::model::sections::Item;
use crate::model::text::counted;
use crate::ui::theme::{hsla, palette, tabular_numbers};
use crate::ui::{Browser, Cut, hint, small_icon_button, text_button};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

impl Browser {
    /// What the blocker stopped this week: the count of the days, nothing about
    /// the sites (AC46).
    pub(super) fn blocked_week_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let data = self.data(cx);
        let count = data.blocking.week(data.clock.today());
        let value = div()
            .debug_selector(|| "blocked-week-count".into())
            .flex_none()
            .font_features(tabular_numbers())
            .child(counted(count, "request", "requests"))
            .into_any_element();
        setting_row(Item::BlockedWeek, None, Some(value), cx).into_any_element()
    }

    pub(super) fn block_row(&self, item: Item, cx: &mut Context<Self>) -> AnyElement {
        match item {
            Item::BlockAds => self.switch_row(
                item,
                "switch-ads",
                self.data(cx).blocking.blocks(Kind::Ad),
                |store| {
                    let on = store.blocking.blocks(Kind::Ad);
                    store.blocking.set_blocks(Kind::Ad, !on);
                },
                cx,
            ),
            Item::BlockTrackers => self.switch_row(
                item,
                "switch-trackers",
                self.data(cx).blocking.blocks(Kind::Tracker),
                |store| {
                    let on = store.blocking.blocks(Kind::Tracker);
                    store.blocking.set_blocks(Kind::Tracker, !on);
                },
                cx,
            ),
            Item::BlockDangerous => self.switch_row(
                item,
                "switch-dangerous",
                self.data(cx).settings.block_dangerous,
                |store| store.settings.block_dangerous ^= true,
                cx,
            ),
            _ => self.switch_row(
                item,
                "switch-cookies",
                self.data(cx).settings.block_other_cookies,
                |store| {
                    store.settings.block_other_cookies = !store.settings.block_other_cookies;
                },
                cx,
            ),
        }
    }

    pub(super) fn filter_lists_row(&self, compact: bool, cx: &mut Context<Self>) -> AnyElement {
        let p = palette(cx);
        let data = self.data(cx);
        let today = data.clock.today();
        let update = text_button("update-lists", "Update lists", cx).on_click(cx.listener(
            |this, _, _, cx| {
                this.edit(cx, |store| {
                    let now = store.clock.now();
                    store.filters.update_all(now);
                });
            },
        ));
        let lists = data.filters.lists().iter().enumerate().map(|(at, list)| {
            let rules = counted(list.rules, "rule", "rules");
            // A narrow row has no column for the count: it joins the caption.
            let caption = if compact {
                format!("{}, {rules}", list.updated_text(today))
            } else {
                list.updated_text(today)
            };
            div()
                .debug_selector(move || format!("filter-list-{at}"))
                .min_h(px(44.))
                .px(px(6.))
                .py(px(6.))
                .flex()
                .items_center()
                .gap(px(16.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(div().cut().child(list.name.clone()))
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(hsla(p.muted))
                                .font_features(tabular_numbers())
                                .child(caption),
                        ),
                )
                .when(!compact, |row| {
                    row.child(
                        div()
                            .flex_none()
                            .font_features(tabular_numbers())
                            .text_color(hsla(p.muted))
                            .child(rules),
                    )
                })
        });
        let body = div()
            .flex()
            .flex_col()
            .children(lists)
            .child(div().pt(px(8.)).pl(px(6.)).flex().child(update))
            .into_any_element();
        stacked_row(Item::FilterLists, None, body, cx).into_any_element()
    }

    pub(super) fn blocking_off_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = palette(cx);
        let hosts = self.data(cx).blocking.off_hosts();
        let body = if hosts.is_empty() {
            div()
                .debug_selector(|| "blocking-off-none".into())
                .px(px(6.))
                .text_color(hsla(p.muted))
                .child("Blocking works on every site")
                .into_any_element()
        } else {
            let rows = hosts.into_iter().map(|host| {
                let name = host.to_string();
                let remove = small_icon_button(format!("blocking-on-{host}"), "close", cx)
                    .tooltip(hint("Block on this site again"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.edit(cx, |store| store.blocking.set_off(&name, false));
                    }));
                div()
                    .debug_selector(move || format!("blocking-off-{host}"))
                    .h(px(36.))
                    .px(px(6.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(host.to_string())
                    .child(remove)
            });
            div().flex().flex_col().children(rows).into_any_element()
        };
        stacked_row(Item::BlockingOff, None, body, cx).into_any_element()
    }
}
