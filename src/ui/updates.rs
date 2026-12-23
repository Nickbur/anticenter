//! The question about a newer version and the way to it, for all windows (AC40).
//! The work with GitHub, the signature and the files is in `crate::update`.

use super::command::Command;
use super::dialog::Dialog;
use super::frame;
use super::menus::has_menu_bar;
use super::store::Store;
use super::theme::{CORNER, hsla, palette};
use super::{Answers, Browser, over, text_button};
use crate::model::updates::Updates;
use crate::update;
use gpui_kit::*;
use jiff::ToSpan as _;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// How often it is looked whether a day has passed since the last answer. A
/// computer that slept through the moment asks soon after.
const LOOK: Duration = Duration::from_secs(15 * 60);

/// How often the share of the download is shown anew.
const TELL: Duration = Duration::from_millis(200);

impl Store {
    /// Asks once a day for as long as the program runs, with "Update
    /// automatically" on.
    pub fn watch_updates(store: Entity<Store>, cx: &mut App) {
        cx.spawn(async move |cx| {
            loop {
                store.update(cx, |this, cx| {
                    if this.is_due() {
                        this.ask(true, cx);
                    }
                });
                cx.background_executor().timer(LOOK).await;
            }
        })
        .detach();
    }

    /// Whether a day has passed since the last answer. A clock that was set
    /// back would put the question off for good, so it asks then too.
    pub(super) fn is_due(&self) -> bool {
        let now = self.clock.now();
        self.settings.auto_update
            && self
                .asked
                .is_none_or(|at| now < at || at.checked_add(1.day()).is_ok_and(|next| next <= now))
    }

    /// "Check now".
    pub fn check_updates(&mut self, cx: &mut Context<Self>) {
        self.ask(false, cx);
    }

    /// Ask for a newer version. When nobody waits for the answer (`quiet`),
    /// only a newer version is worth a word; what goes wrong goes to the log.
    /// A version that waits for the restart is not asked about again.
    fn ask(&mut self, quiet: bool, cx: &mut Context<Self>) {
        if self.updates.is_busy() || matches!(self.updates, Updates::Ready(_)) {
            return;
        }
        let before = self.updates.clone();
        self.updates = Updates::Asking;
        let feed = self.feed.clone();
        let answer = cx.background_spawn(async move { update::check(&feed, VERSION) });
        self.update_clock = Some(cx.spawn(async move |this, cx| {
            let answer = answer.await;
            this.update(cx, |this, cx| {
                let now = this.clock.now();
                if answer.is_ok() {
                    this.asked = Some(now);
                }
                this.updates = match answer {
                    Ok(Some(found)) => {
                        let version = found.version.clone();
                        this.available = Some(found);
                        Updates::Found(version)
                    }
                    Ok(None) => Updates::Latest(Some(now)),
                    Err(e) => {
                        log::warn!("no answer about updates: {e}");
                        if quiet { before } else { Updates::Failed(e) }
                    }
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

    /// Download the version that was found, check it against our key and put
    /// it where it starts from. A copy the installer didn't put here is updated
    /// the way it came, so it only says that the version is out.
    pub fn install_update(&mut self, cx: &mut Context<Self>) {
        let Updates::Found(version) = self.updates.clone() else {
            return;
        };
        let Some(found) = self.available.clone().filter(|_| self.installs) else {
            return;
        };
        self.updates = Updates::Loading(version.clone(), 0);
        let share = Arc::new(AtomicU64::new(0));
        let stage = self.stage;
        let work = cx.background_spawn({
            let share = share.clone();
            async move {
                let bytes = update::download(&found, |done, of| {
                    share.store(done * 100 / of.max(1), Ordering::Relaxed);
                })?;
                stage(&found, bytes)
            }
        });
        cx.spawn({
            let version = version.clone();
            async move |this, cx| {
                loop {
                    cx.background_executor().timer(TELL).await;
                    let loading = this.update(cx, |this, cx| {
                        let loading = matches!(this.updates, Updates::Loading(..));
                        if loading {
                            let part = share.load(Ordering::Relaxed).min(100);
                            let part = u8::try_from(part).unwrap_or(100);
                            this.updates = Updates::Loading(version.clone(), part);
                            cx.notify();
                        }
                        loading
                    });
                    if loading.ok() != Some(true) {
                        break;
                    }
                }
            }
        })
        .detach();
        self.update_clock = Some(cx.spawn(async move |this, cx| {
            let outcome = work.await;
            this.update(cx, |this, cx| {
                this.updates = match outcome {
                    Ok(staged) => {
                        this.staged = Some(staged);
                        Updates::Ready(version)
                    }
                    Err(e) => {
                        log::warn!("the update was not installed: {e}");
                        Updates::Failed(e)
                    }
                };
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    /// "Restart now": the version that waits takes over at once and opens.
    pub fn restart_into_update(&mut self, cx: &mut Context<Self>) {
        let Some(staged) = self.staged.take() else {
            return;
        };
        match (self.finish)(&staged, true) {
            Ok(()) => {
                // The place of the windows is written before the program ends.
                frame::write(cx);
                cx.quit();
            }
            Err(e) => {
                log::warn!("the update could not take over: {e}");
                self.updates = Updates::Failed(e);
                cx.notify();
            }
        }
    }

    /// The version that waits takes this one's place as the program quits.
    pub fn finish_update(&mut self) {
        if let Some(staged) = self.staged.take()
            && let Err(e) = (self.finish)(&staged, false)
        {
            log::warn!("the update could not take over: {e}");
        }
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
        let page = update::release_page(version);
        let news = super::link("update-news", "What's new").on_click(
            cx.listener(move |this, _, window, cx| this.open_address_in_new_tab(&page, window, cx)),
        );
        let next = if ready {
            Some(text_button("update-restart", "Restart now", cx).on_click(
                cx.listener(|this, _, window, cx| this.show_dialog(Dialog::Restart, window, cx)),
            ))
        } else if self.store.read(cx).installs {
            Some(
                text_button("update-install", "Install", cx).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.store.update(cx, |store, cx| store.install_update(cx));
                    },
                )),
            )
        } else {
            None
        };
        let buttons = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(16.))
            .child(news)
            .children(next);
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
