//! The rows of the tabs, the privacy and the text sizes, and the shapes rows of
//! the settings share.

use super::general::stepper;
use super::{setting_row, stacked_row};
use crate::model::choices::Choice;
use crate::model::sections::Item;
use crate::model::settings::{FONT_SIZES, LEAST_SIZES, size_step};
use crate::ui::store::Store;
use crate::ui::theme::palette;
use crate::ui::{Browser, check_row, choice_row, switch};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// The choices of a setting, one under another.
pub(super) fn choice_rows<C: Choice>(
    current: C,
    set: fn(&mut Store, C),
    cx: &mut Context<Browser>,
) -> Vec<Stateful<Div>> {
    let p = palette(cx);
    let rows = C::ALL.iter().map(|choice| {
        let choice = *choice;
        let id = format!("{}-{}", C::PREFIX, choice.id());
        choice_row(id, choice.label(), choice == current, p).on_click(cx.listener(
            move |this, _, _, cx| {
                this.edit(cx, |store| set(store, choice));
            },
        ))
    });
    rows.collect()
}

/// A switch with what it opens under it: `body` shows while it is on.
pub(super) fn switch_over(
    item: Item,
    id: &'static str,
    on: bool,
    toggle: fn(&mut Store),
    body: Div,
    browser: &Browser,
    cx: &mut Context<Browser>,
) -> AnyElement {
    let p = palette(cx);
    let control = switch(id, on, p).on_click(cx.listener(move |this, _, _, cx| {
        this.edit(cx, toggle);
    }));
    let caption = item.caption(&browser.data(cx).settings);
    let row = setting_row(item, caption, Some(control.into_any_element()), cx);
    if !on {
        return row.into_any_element();
    }
    // The line under the row goes under what the switch opens.
    div()
        .border_b_1()
        .border_color(crate::ui::theme::hsla(p.line))
        .child(row.border_b_0().pb(px(4.)))
        .child(body.mx(px(-6.)).pb(px(10.)))
        .into_any_element()
}

impl Browser {
    pub(super) fn choices_row<C: Choice>(
        &self,
        item: Item,
        current: C,
        set: fn(&mut Store, C),
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let caption = item.caption(&self.data(cx).settings);
        let choices = choice_rows(current, set, cx);
        let body = div().flex().flex_col().children(choices).into_any_element();
        stacked_row(item, caption, body, cx).into_any_element()
    }

    pub(super) fn sleep_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let settings = &self.data(cx).settings;
        let (on, after) = (settings.sleep, settings.sleep_after);
        let choices = choice_rows(after, |store, after| store.settings.sleep_after = after, cx);
        switch_over(
            Item::Sleep,
            "switch-sleep",
            on,
            |store| store.settings.sleep = !store.settings.sleep,
            div().flex().flex_col().children(choices),
            self,
            cx,
        )
    }

    pub(super) fn keep_history_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let set = |store: &mut Store, keep| {
            store.settings.keep_history = keep;
            store.trim_history();
        };
        self.choices_row(
            Item::KeepHistory,
            self.data(cx).settings.keep_history,
            set,
            cx,
        )
    }

    pub(super) fn dns_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let set = |store: &mut Store, dns| store.settings.dns = dns;
        self.choices_row(Item::Dns, self.data(cx).settings.dns, set, cx)
    }

    pub(super) fn clear_on_close_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = palette(cx);
        let clear = self.data(cx).settings.clear_on_close;
        let tick = |id: &'static str, label: &'static str, on: bool, change: fn(&mut Store)| {
            check_row(id, label, on, p).on_click(cx.listener(move |this, _, _, cx| {
                this.edit(cx, change);
            }))
        };
        let rows = [
            tick("close-history", "History", clear.history, |store| {
                store.settings.clear_on_close.history ^= true;
            }),
            tick(
                "close-cookies",
                "Cookies and site data",
                clear.cookies,
                |store| {
                    store.settings.clear_on_close.cookies ^= true;
                },
            ),
            tick("close-cache", "Cache", clear.cache, |store| {
                store.settings.clear_on_close.cache ^= true;
            }),
        ];
        let body = div().flex().flex_col().children(rows).into_any_element();
        stacked_row(Item::ClearOnClose, None, body, cx).into_any_element()
    }

    pub(super) fn size_row(&self, item: Item, cx: &mut Context<Self>) -> AnyElement {
        let settings = &self.data(cx).settings;
        let caption = item.caption(settings);
        let (usual, least) = (settings.font_size, settings.least_size);
        if item == Item::LeastSize {
            let text = match least {
                0 => "Any".into(),
                size => format!("{size} px"),
            };
            let step = |store: &mut Store, by| {
                let size = &mut store.settings.least_size;
                *size = size_step(&LEAST_SIZES, *size, by);
            };
            let control = stepper("least-size", text, step, cx);
            return setting_row(item, caption, Some(control), cx).into_any_element();
        }
        let step = |store: &mut Store, by| {
            let size = &mut store.settings.font_size;
            *size = size_step(&FONT_SIZES, *size, by);
        };
        let control = stepper("font-size", format!("{usual} px"), step, cx);
        let row = setting_row(item, caption, Some(control), cx);
        div()
            .border_b_1()
            .border_color(crate::ui::theme::hsla(palette(cx).line))
            .child(row.border_b_0().pb(px(0.)))
            .child(
                Self::size_sample(usual.max(least))
                    .mx(px(-6.))
                    .when(usual < 20, |sample| sample.pb(px(6.))),
            )
            .into_any_element()
    }
}
