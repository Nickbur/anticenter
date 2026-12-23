//! Opening, loading and moving between pages and tabs.

use super::Browser;
use super::over::Over;
use crate::model::page::{Page, Trouble, page_for};
use crate::model::suggest;
use crate::model::tabs::groups::Row;
use crate::model::tabs::host;
use crate::model::weight::weight_of;
use gpui_kit::*;
use std::time::{Duration, Instant};

/// How long a page of the prototype takes to arrive.
pub(super) const LOAD_TIME: Duration = Duration::from_millis(1200);
/// How often a page that loads shows how far it is.
const LOAD_STEP: Duration = Duration::from_millis(16);
/// Where a load stands that has no clock: a picture of the window needs one.
const LOAD_STILL: f32 = 0.38;

/// A page on its way.
pub(super) struct Load {
    started: Instant,
    /// Moves it on; dropping it stops the load.
    _clock: Task<()>,
}

impl Browser {
    /// The tabs changed: the field and the list under it let go, and the
    /// column shows the active tab.
    pub(super) fn tabs_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.list = None;
        self.link = None;
        self.over = None;
        self.unfolded_over = false;
        self.find = None;
        self.dialog = None;
        self.own.hide_all();
        self.wake_active(cx);
        if self.tabs.active().asks.is_some() {
            self.over = Some(Over::Asks);
        }
        window.focus(&self.focus, cx);
        self.reveal_active_tab(window, cx);
        cx.notify();
    }

    /// Scrolls the column to the active tab. The column learns the place of a
    /// new row only when it has drawn it, so one more frame follows.
    pub(super) fn reveal_active_tab(&self, window: &mut Window, cx: &mut Context<Self>) {
        let active = Row::Tab(self.tabs.active().id);
        let at = self.tabs.rows().iter().position(|row| *row == active);
        self.tab_scroll.scroll_to_item(at.unwrap_or_default());
        cx.on_next_frame(window, |_, _, cx| cx.notify());
    }

    pub(super) fn open_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.tabs.open(None);
        self.tabs_changed(window, cx);
        self.focus_address(window, cx);
    }

    pub(super) fn show_tab(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        self.tabs.activate(id);
        self.tabs_changed(window, cx);
    }

    pub(super) fn close_tab(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        self.close_tabs(&[id], window, cx);
    }

    pub(super) fn close_tabs(&mut self, ids: &[u64], window: &mut Window, cx: &mut Context<Self>) {
        for id in ids {
            self.loads.remove(id);
        }
        let closed = self.tabs.close_all(ids);
        self.remember_closed(closed, cx);
        self.tabs_changed(window, cx);
    }

    pub(super) fn close_active_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.tabs.active().id;
        self.close_tab(id, window, cx);
    }

    pub(super) fn next_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.tabs.activate_next();
        self.tabs_changed(window, cx);
    }

    pub(super) fn previous_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.tabs.activate_previous();
        self.tabs_changed(window, cx);
    }

    pub(super) fn tab_number(
        &mut self,
        number: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.tabs.activate_number(number);
        self.tabs_changed(window, cx);
    }

    pub(super) fn last_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.tabs.activate_last();
        self.tabs_changed(window, cx);
    }

    /// Opens `address` in the active tab.
    pub(super) fn open_address(
        &mut self,
        address: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.tabs.active_mut().go(address);
        self.start_loading(cx);
        self.tabs_changed(window, cx);
    }

    /// Opens `address` in a tab of its own next to the active one.
    pub(super) fn open_address_in_new_tab(
        &mut self,
        address: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.tabs.open(Some(address));
        self.start_loading(cx);
        self.tabs_changed(window, cx);
    }

    /// Loads the address of the active tab again, from the start.
    pub(super) fn reload(&mut self, cx: &mut Context<Self>) {
        self.start_loading(cx);
    }

    pub(super) fn go_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.tabs.active_mut().back() {
            self.start_loading(cx);
            self.tabs_changed(window, cx);
        }
    }

    pub(super) fn go_forward(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.tabs.active_mut().forward() {
            self.start_loading(cx);
            self.tabs_changed(window, cx);
        }
    }

    /// What a page of trouble offers: back, or the new tab page when the tab
    /// has nowhere to go back to.
    pub(super) fn go_back_or_new_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.tabs.active().can_go_back() {
            self.go_back(window, cx);
            return;
        }
        let tab = self.tabs.active_mut();
        self.loads.remove(&tab.id);
        tab.show_new_tab();
        self.tabs_changed(window, cx);
        self.focus_address(window, cx);
    }

    /// The user takes the risk the page of trouble warned about.
    pub(super) fn open_anyway(&mut self, cx: &mut Context<Self>) {
        self.tabs.active_mut().page = Page::NoPicture;
        self.find = None;
        cx.notify();
    }

    /// Ends the loading of the active tab and shows what has arrived.
    pub(super) fn stop(&mut self, cx: &mut Context<Self>) {
        let id = self.tabs.active().id;
        let share = self.load_share(id, cx);
        let tab = self.tabs.active_mut();
        tab.weight = tab.weight.as_ref().map(|weight| weight.stopped_at(share));
        self.end_loading(id, cx);
    }

    /// How far a tab has loaded, from 0 to 1: fast at first, then slower.
    pub(super) fn load_share(&self, id: u64, cx: &App) -> f32 {
        self.loads.get(&id).map_or(LOAD_STILL, |load| {
            let passed = cx.background_executor().now() - load.started;
            let left = 1. - (passed.as_secs_f32() / LOAD_TIME.as_secs_f32()).min(1.);
            1. - left * left
        })
    }

    pub(super) fn search_from_new_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.new_tab_search.read(cx).value();
        let Some(row) = suggest::first_row(&text, self.data(cx).settings.engine) else {
            return;
        };
        self.new_tab_search
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.open_address(&row.address, window, cx);
    }

    pub(super) fn start_loading(&mut self, cx: &mut Context<Self>) {
        self.load(self.tabs.active().id, cx);
    }

    /// Loads the page of a tab, the active one or not.
    pub(super) fn load(&mut self, id: u64, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get_mut(id) else {
            return;
        };
        let Some(address) = tab.address.clone() else {
            return;
        };
        let site = host(&address).to_string();
        let store = self.store.read(cx);
        let page = match page_for(&address) {
            Page::Trouble(Trouble::NotEncrypted) if !store.settings.ask_unencrypted => {
                Page::NoPicture
            }
            Page::Trouble(Trouble::Dangerous) if !store.settings.block_dangerous => Page::NoPicture,
            page => page,
        };
        // Another site has a zoom of its own.
        if tab.zoomed_site != site {
            tab.zoom = store.sites.zoom(&site).unwrap_or(store.settings.zoom);
            tab.zoomed_site = site;
        }
        // The pages of the browser are there at once.
        if matches!(page, Page::Own(_)) {
            self.loads.remove(&id);
            cx.notify();
            return;
        }
        tab.weight = weight_of(&address);
        tab.begin_load(page);
        let started = cx.background_executor().now();
        let clock = cx.spawn(async move |this, cx| {
            loop {
                let passed = cx.background_executor().now() - started;
                let left = LOAD_TIME.saturating_sub(passed);
                if left.is_zero() {
                    break;
                }
                cx.background_executor().timer(left.min(LOAD_STEP)).await;
                if this.update(cx, |this, cx| this.show_load(id, cx)).is_err() {
                    // The window has closed: nothing is left to show.
                    return;
                }
            }
            this.update(cx, |this, cx| this.end_loading(id, cx)).ok();
        });
        // A load already running for this tab is dropped, and with it its clock.
        self.loads.insert(
            id,
            Load {
                started,
                _clock: clock,
            },
        );
        cx.notify();
    }

    /// Only the tab in front shows how far it is.
    fn show_load(&self, id: u64, cx: &mut Context<Self>) {
        if self.tabs.is_active(id) {
            cx.notify();
        }
    }

    fn end_loading(&mut self, id: u64, cx: &mut Context<Self>) {
        self.loads.remove(&id);
        let Some(tab) = self.tabs.get_mut(id) else {
            return;
        };
        tab.finish_load();
        let arrived = tab.address.clone();
        let arrived = arrived.filter(|_| !matches!(tab.page, Page::Trouble(_)));
        if let Some(address) = &arrived {
            let data = self.store.read(cx);
            let title = data
                .history
                .title_of(address)
                .unwrap_or_else(|| host(address))
                .to_string();
            tab.title.clone_from(&title);
            // A private window leaves no trace of its pages, nor a count.
            if !self.private {
                let (address, now) = (address.clone(), data.clock.now());
                self.edit(cx, |store| {
                    store.history.visit(&title, &address, now);
                    let today = now.date();
                    store.blocking.record(host(&address), today);
                    store.blocking.trim(today);
                });
            }
        }
        if let Some(address) = arrived {
            self.let_page_ask(id, &address, cx);
        }
        cx.notify();
    }
}
