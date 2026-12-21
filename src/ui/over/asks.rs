//! What a site asks for: the camera, the microphone, the location, the right to
//! send notifications (AC39). Closed without an answer, it means "not now".

use super::{Over, frame, heading};
use crate::model::page::request_of;
use crate::model::site::Answer;
use crate::model::tabs::host;
use crate::ui::theme::{hsla, palette};
use crate::ui::{Browser, text_button};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

impl Browser {
    pub(in crate::ui) fn asks_popover(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<Stateful<Div>> {
        let p = palette(cx);
        let tab = self.tabs.active();
        let permission = tab.asks?;
        let name = host(tab.site_address()?).to_string();
        let button = |id, label, answer: Option<Answer>, cx: &mut Context<Self>| {
            text_button(id, label, cx).on_click(cx.listener(move |this, _, window, cx| {
                this.answer_site(answer, window, cx);
            }))
        };
        // A private window keeps nothing, so it has no answer for next time.
        let note = if self.private {
            "This window forgets your answer when it closes."
        } else {
            "You can change this in the settings, under Sites."
        };
        let panel = frame("asks", 340., 12., window, cx)
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(heading(name))
                    .child(permission.request()),
            )
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .when(!self.private, |row| {
                        row.child(button(
                            "asks-always",
                            "Always allow",
                            Some(Answer::Allow),
                            cx,
                        ))
                    })
                    .child(button("asks-once", "Allow once", None, cx))
                    .child(button("asks-block", "Block", Some(Answer::Block), cx)),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(hsla(p.muted))
                    .child(note),
            );
        Some(panel)
    }

    /// The page has arrived: what it asks for is shown, unless the site has an
    /// answer already.
    pub(in crate::ui) fn let_page_ask(&mut self, id: u64, address: &str, cx: &mut Context<Self>) {
        let Some(permission) = request_of(address) else {
            return;
        };
        if self.data(cx).sites.answer(host(address), permission) != Answer::Ask {
            return;
        }
        if let Some(tab) = self.tabs.get_mut(id) {
            tab.asks = Some(permission);
        }
        // Not over something the user has open; it waits for the tab then.
        if self.tabs.is_active(id) && self.over.is_none() && self.dialog.is_none() {
            self.over = Some(Over::Asks);
        }
        cx.notify();
    }

    fn answer_site(&mut self, answer: Option<Answer>, window: &mut Window, cx: &mut Context<Self>) {
        let tab = self.tabs.active();
        let asked = tab
            .asks
            .zip(tab.site_address().map(|address| host(address).to_string()));
        if let (Some((permission, site)), Some(answer), false) = (asked, answer, self.private) {
            self.edit(cx, |store| {
                store.sites.set_answer(&site, permission, answer)
            });
        }
        self.close_over(window, cx);
    }
}
