//! Tabs that nobody has looked at for a while give their memory back (AC38).

use super::Browser;
use gpui_kit::*;
use std::time::Duration;

/// How often the tabs are looked over.
pub(super) const CHECK: Duration = Duration::from_secs(60);

impl Browser {
    pub(super) fn sleep_clock(cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(CHECK).await;
                if this.update(cx, |this, cx| this.sleep_unseen(cx)).is_err() {
                    break;
                }
            }
        })
    }

    /// Puts to sleep the tabs that were in front longer ago than the settings
    /// say.
    fn sleep_unseen(&mut self, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        let settings = &self.data(cx).settings;
        let (sleep, after) = (settings.sleep, settings.sleep_after.time());
        let ids: Vec<u64> = self.tabs.list().iter().map(|tab| tab.id).collect();
        self.seen.retain(|id, _| ids.contains(id));
        self.seen.insert(self.tabs.active().id, now);
        for id in ids {
            let seen = *self.seen.entry(id).or_insert(now);
            if sleep && now - seen >= after && self.can_sleep(id, cx) {
                self.put_to_sleep(id, cx);
            }
        }
    }

    /// A site in the background that is not loading and that the owner has not
    /// told to stay awake.
    fn can_sleep(&self, id: u64, cx: &App) -> bool {
        self.can_be_put_to_sleep(id) && {
            let tab = self.tabs.list().iter().find(|tab| tab.id == id);
            let site = tab.and_then(|tab| tab.site_address()).unwrap_or_default();
            !self.data(cx).sites.is_awake(crate::model::tabs::host(site))
        }
    }

    /// A tab that plays sound stays awake: sleep would silence it.
    pub(super) fn can_be_put_to_sleep(&self, id: u64) -> bool {
        let tab = self.tabs.list().iter().find(|tab| tab.id == id);
        !self.tabs.is_active(id)
            && tab.is_some_and(|tab| {
                tab.site_address().is_some() && !tab.asleep && !tab.is_loading() && !tab.audible
            })
    }

    pub(super) fn put_to_sleep(&mut self, id: u64, cx: &mut Context<Self>) {
        if let Some(tab) = self.tabs.get_mut(id) {
            tab.asleep = true;
            cx.notify();
        }
    }

    /// A tab that comes to the front loads its page again.
    pub(super) fn wake_active(&mut self, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.tabs.active_mut().asleep) {
            self.start_loading(cx);
        }
    }
}
