//! The question about a newer version and the way to it, for all windows (AC40).
//! The prototype asks nobody and installs nothing: only the states are real.

use super::command::Command;
use super::dialog::Dialog;
use super::menus::has_menu_bar;
use super::store::Store;
use super::theme::{CORNER, hsla, palette};
use super::{Answers, Browser, over, text_button};
use crate::config::REPOSITORY_ADDRESS;
use crate::model::updates::{Updates, newer_version};
use gpui_kit::*;
use std::time::Duration;

/// How long the answer takes, and one percent of the download.
const ANSWER: Duration = Duration::from_millis(900);
const PERCENT: Duration = Duration::from_millis(30);

impl Store {
    pub fn check_updates(&mut self, cx: &mut Context<Self>) {
        self.updates = Updates::Asking;
        self.update_clock = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(ANSWER).await;
            this.update(cx, |this, cx| {
                this.updates = match newer_version() {
                    Some(version) => Updates::Found(version.into()),
                    None => Updates::Latest(Some(this.clock.now())),
                };
                if this.settings.auto_update {
                    this.install_update(cx);
                }
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    pub fn install_update(&mut self, cx: &mut Context<Self>) {
        let Updates::Found(version) = self.updates.clone() else {
            return;
        };
        self.updates = Updates::Loading(version.clone(), 0);
        self.update_clock = Some(cx.spawn(async move |this, cx| {
            for share in 1..=100 {
                cx.background_executor().timer(PERCENT).await;
                let state = match share {
                    100 => Updates::Ready(version.clone()),
                    _ => Updates::Loading(version.clone(), share),
                };
                let told = this.update(cx, |this, cx| {
                    this.updates = state;
                    cx.notify();
                });
                if told.is_err() {
                    break;
                }
            }
        }));
        cx.notify();
    }
}

impl Store {
    /// Turned on, it takes the version that was found already.
    pub fn toggle_auto_update(&mut self, cx: &mut Context<Self>) {
        self.settings.auto_update ^= true;
        if self.settings.auto_update {
            self.install_update(cx);
        }
        cx.notify();
    }
}

impl Browser {
    pub(super) fn has_update(&self, cx: &App) -> bool {
        self.data(cx).updates.waiting().is_some()
    }

    /// The buttons beside the state: ask now, or what to do with a version that
    /// is out. While something is on its way there is none.
    pub(super) fn update_controls(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let updates = &self.data(cx).updates;
        if let Updates::Loading(_, share) = updates {
            let share = f32::from(*share) / 100.;
            let bar = over::bar("update-bar".into(), share, cx);
            return Some(div().w(px(160.)).flex_none().child(bar).into_any_element());
        }
        if updates.is_busy() {
            return None;
        }
        let ready = matches!(updates, Updates::Ready(_));
        let Some(version) = updates.waiting() else {
            let check = text_button("check-updates", "Check now", cx).on_click(cx.listener(
                |this, _, _, cx| {
                    this.store.update(cx, |store, cx| store.check_updates(cx));
                },
            ));
            return Some(check.into_any_element());
        };
        let page = format!("{REPOSITORY_ADDRESS}/releases/tag/v{version}");
        let news = super::link("update-news", "What's new").on_click(
            cx.listener(move |this, _, window, cx| this.open_address_in_new_tab(&page, window, cx)),
        );
        let next = if ready {
            text_button("update-restart", "Restart now", cx).on_click(
                cx.listener(|this, _, window, cx| this.show_dialog(Dialog::Restart, window, cx)),
            )
        } else {
            text_button("update-install", "Install", cx).on_click(cx.listener(|this, _, _, cx| {
                this.store.update(cx, |store, cx| store.install_update(cx));
            }))
        };
        let buttons = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(16.))
            .child(news)
            .child(next);
        Some(buttons.into_any_element())
    }

    /// On macOS the menu has no button to carry the dot (AC42), so a button at
    /// the end of the toolbar says that a newer version waits. One that is here
    /// restarts the browser, as "Restart now" does; one that is not opens About,
    /// where it is installed.
    pub(super) fn update_button(&self, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        if !has_menu_bar(cx) {
            return None;
        }
        let ready = match self.data(cx).updates {
            Updates::Ready(_) => true,
            Updates::Found(_) => false,
            _ => return None,
        };
        let p = palette(cx);
        let label = if ready {
            "Restart to update"
        } else {
            Command::Update.label()
        };
        // A newer version is live state: it has the accent, and gives light
        // of its own, so it is not carved.
        let button = div()
            .id("update-button")
            .debug_selector(|| "update-button".into())
            .h(px(34.))
            .px(px(10.))
            .flex()
            .flex_none()
            .items_center()
            .rounded(CORNER)
            .cursor_pointer()
            .text_size(px(13.))
            .text_color(hsla(p.accent))
            .answers(p.hover, false, p)
            .on_click(cx.listener(move |this, _, window, cx| {
                if ready {
                    this.show_dialog(Dialog::Restart, window, cx);
                } else {
                    this.run(Command::Update, window, cx);
                }
            }))
            .child(label);
        Some(button)
    }

    /// The sign on the button of the menu that a newer version is out.
    pub(super) fn update_mark(&self, cx: &App) -> Option<Div> {
        self.has_update(cx).then(|| {
            div()
                .debug_selector(|| "update-mark".into())
                .absolute()
                .top(px(6.))
                .right(px(6.))
                .size(px(6.))
                .rounded_full()
                .bg(hsla(palette(cx).accent))
        })
    }
}
