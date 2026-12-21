//! The sync section: the sign-in, and what an account shows.

use super::stacked_row;
use crate::model::clock::ago_text;
use crate::model::sections::Item;
use crate::model::sync::Data;
use crate::ui::dialog::Dialog;
use crate::ui::theme::{hsla, palette};
use crate::ui::{Browser, hint, small_icon_button, switch, text_button};
use gpui_kit::*;

impl Browser {
    pub(super) fn sync_account_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = palette(cx);
        let data = self.data(cx);
        let Some(account) = &data.account else {
            let button = text_button("sync-sign-in", "Sign in with a burakov account", cx)
                .on_click(cx.listener(|this, _, window, cx| this.start_sign_in(window, cx)));
            let body = div().pl(px(6.)).flex().child(button).into_any_element();
            return stacked_row(
                Item::SyncAccount,
                Item::SyncAccount.caption(&data.settings),
                body,
                cx,
            )
            .into_any_element();
        };
        let synced = account.synced.map_or_else(
            || "Not synced yet".to_string(),
            |at| format!("Synced {}", ago_text(at, data.clock.now())),
        );
        let controls = div()
            .flex()
            .flex_none()
            .gap(px(8.))
            .child(
                text_button("sync-now", "Sync now", cx).on_click(cx.listener(|this, _, _, cx| {
                    this.edit(cx, |store| {
                        let now = store.clock.now();
                        if let Some(account) = &mut store.account {
                            account.sync_now(now);
                        }
                    });
                })),
            )
            .child(text_button("sync-sign-out", "Sign out", cx).on_click(
                cx.listener(|this, _, window, cx| this.show_dialog(Dialog::SignOut, window, cx)),
            ))
            .into_any_element();
        let mut row = div()
            .debug_selector(|| "row-sync-account".into())
            .w_full()
            .min_h(px(64.))
            .py(px(10.))
            .flex()
            .items_center()
            .gap(px(16.))
            .border_b_1()
            .border_color(hsla(p.line));
        let mut lines = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(
                div()
                    .debug_selector(|| "sync-email".into())
                    .child(account.email.clone()),
            )
            .child(
                div()
                    .debug_selector(|| "sync-status".into())
                    .text_size(px(12.))
                    .text_color(hsla(p.muted))
                    .child(synced),
            );
        if account.failed {
            lines = lines.child(
                div()
                    .debug_selector(|| "sync-failed".into())
                    .text_size(px(12.))
                    .text_color(hsla(p.danger))
                    .child("Couldn't sync: no connection. It tries again when you're back online."),
            );
        }
        row = row.child(lines).child(controls);
        row.into_any_element()
    }

    pub(super) fn sync_what_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = palette(cx);
        let Some(account) = &self.data(cx).account else {
            return div().into_any_element();
        };
        let rows = Data::ALL.map(|data| {
            let on = account.syncs(data);
            let id = format!("switch-sync-{}", data.id());
            let switch = switch(Box::leak(id.into_boxed_str()), on, p).on_click(cx.listener(
                move |this, _, _, cx| {
                    this.edit(cx, |store| {
                        if let Some(account) = &mut store.account {
                            account.toggle(data);
                        }
                    });
                },
            ));
            div()
                .h(px(36.))
                .px(px(6.))
                .flex()
                .items_center()
                .justify_between()
                .child(data.label())
                .child(switch)
        });
        let body = div().flex().flex_col().children(rows).into_any_element();
        stacked_row(Item::SyncWhat, None, body, cx).into_any_element()
    }

    pub(super) fn sync_computers_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let data = self.data(cx);
        let Some(account) = &data.account else {
            return div().into_any_element();
        };
        let now = data.clock.now();
        let rows = account.computers.iter().map(|computer| {
            let id = computer.id;
            let line = match computer.seen {
                None => format!("This computer: {}", computer.name),
                Some(at) => format!("{}, {}", computer.name, ago_text(at, now)),
            };
            let remove = computer.seen.map(|_| {
                small_icon_button(format!("computer-remove-{id}"), "close", cx)
                    .tooltip(hint("Remove this computer"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.edit(cx, |store| {
                            if let Some(account) = &mut store.account {
                                account.remove_computer(id);
                            }
                        });
                    }))
            });
            div()
                .debug_selector(move || format!("computer-{id}"))
                .h(px(36.))
                .px(px(6.))
                .flex()
                .items_center()
                .justify_between()
                .child(line)
                .children(remove)
        });
        let body = div().flex().flex_col().children(rows).into_any_element();
        stacked_row(Item::SyncComputers, None, body, cx).into_any_element()
    }

    /// The dialog "Sign out of sync?" and what it does.
    pub(in crate::ui) fn sign_out_content(&self, cx: &App) -> crate::ui::dialog::Content {
        crate::ui::dialog::Content {
            heading: "Sign out of sync?".into(),
            body: crate::ui::dialog::note(
                "Your data stays on this computer and stops syncing.",
                cx,
            )
            .into_any_element(),
            accept: "Sign out",
            danger: true,
            enabled: true,
        }
    }

    pub(in crate::ui) fn sign_out(&mut self, cx: &mut Context<Self>) {
        self.edit(cx, |store| store.account = None);
    }
}
