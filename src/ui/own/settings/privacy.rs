//! The privacy section and its dialog "Clear browsing data".

use super::setting_row;
use crate::model::history::Span;
use crate::model::sections::Item;
use crate::ui::dialog::{Content, Dialog};
use crate::ui::theme::palette;
use crate::ui::{Browser, check_row, choice_row, text_button};
use gpui_kit::*;

/// What the dialog is set to clear.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) struct ClearChoice {
    pub span: Span,
    pub history: bool,
    pub cookies: bool,
    pub cache: bool,
}

impl Default for ClearChoice {
    fn default() -> ClearChoice {
        ClearChoice {
            span: Span::LastHour,
            history: true,
            cookies: true,
            cache: true,
        }
    }
}

impl ClearChoice {
    pub fn any(self) -> bool {
        self.history || self.cookies || self.cache
    }
}

impl Browser {
    pub(super) fn clear_data_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let item = Item::ClearData;
        let button = text_button("clear-data", "Clear data", cx)
            .on_click(cx.listener(|this, _, window, cx| {
                this.show_dialog(Dialog::ClearData(ClearChoice::default()), window, cx);
            }))
            .into_any_element();
        setting_row(
            item,
            item.caption(&self.data(cx).settings),
            Some(button),
            cx,
        )
        .into_any_element()
    }

    /// The dialog: what to clear, then how far back.
    pub(in crate::ui) fn clear_data_content(
        &self,
        choice: ClearChoice,
        cx: &mut Context<Self>,
    ) -> Content {
        let p = palette(cx);
        let tick =
            |id: &'static str, label: &'static str, on: bool, change: fn(&mut ClearChoice)| {
                check_row(id, label, on, p).on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(Dialog::ClearData(choice)) = &mut this.dialog {
                        change(choice);
                    }
                    cx.notify();
                }))
            };
        let spans = Span::ALL.map(|span| {
            choice_row(
                format!("clear-span-{}", span.id()),
                span.label(),
                span == choice.span,
                p,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                if let Some(Dialog::ClearData(choice)) = &mut this.dialog {
                    choice.span = span;
                }
                cx.notify();
            }))
        });
        let body = div()
            .mx(px(-6.))
            .flex()
            .flex_col()
            .child(tick("clear-history", "History", choice.history, |c| {
                c.history = !c.history;
            }))
            .child(tick(
                "clear-cookies",
                "Cookies and site data",
                choice.cookies,
                |c| c.cookies = !c.cookies,
            ))
            .child(tick("clear-cache", "Cache", choice.cache, |c| {
                c.cache = !c.cache;
            }))
            .child(div().h(px(12.)))
            .children(spans);
        Content {
            heading: "Clear browsing data".into(),
            body: body.into_any_element(),
            accept: "Clear data",
            danger: true,
            enabled: choice.any(),
        }
    }

    /// Forgets what the dialog was set to. The span reaches the history; the
    /// prototype keeps no times for the data of sites and no cache.
    pub(in crate::ui) fn clear_browsing_data(
        &mut self,
        choice: ClearChoice,
        cx: &mut Context<Self>,
    ) {
        self.edit(cx, |store| {
            if choice.history {
                let now = store.clock.now();
                store.forget_visits(choice.span, now);
            }
            if choice.cookies {
                store.sites.clear_all();
            }
        });
    }
}
