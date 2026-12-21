//! What every window of the program shares: a change in one shows in the
//! others. Each window keeps only its tabs and what is open over its page.

use super::blocking::Blocking;
use super::bookmarks::Bookmarks;
use super::clock::Clock;
use super::closed::ClosedTabs;
use super::downloads::Downloads;
use super::filters::Filters;
use super::history::{History, Span};
use super::import::Source;
use super::passwords::Passwords;
use super::settings::Settings;
use super::site::Sites;
use super::sync::Account;
use super::updates::Updates;
use jiff::civil::DateTime;

pub struct Shared {
    pub history: History,
    /// The tabs of the last 24 hours that can come back.
    pub closed: ClosedTabs,
    pub bookmarks: Bookmarks,
    pub downloads: Downloads,
    pub passwords: Passwords,
    pub blocking: Blocking,
    pub sites: Sites,
    pub settings: Settings,
    pub filters: Filters,
    /// The browsers found on this computer, which can be imported from.
    pub browsers: Vec<Source>,
    /// The sync account, once signed in.
    pub account: Option<Account>,
    /// Whether a newer version of the browser is out.
    pub updates: Updates,
    pub clock: Clock,
}

impl Shared {
    /// Forgets the visits inside `span`, and the tabs closed in it with them.
    pub fn forget_visits(&mut self, span: Span, now: DateTime) {
        self.history.clear(span, now);
        self.closed.clear(span, now);
    }

    /// Forgets the visits older than the settings keep.
    pub fn trim_history(&mut self) {
        if let Some(from) = self.settings.keep_history.from(self.clock.now()) {
            self.history.trim(from);
        }
    }

    /// Forgets that `site` was ever opened: its visits, its data and what was
    /// set for it. Bookmarks and passwords stay.
    pub fn forget_site(&mut self, site: &str) {
        self.sites.forget(site);
        self.blocking.set_off(site, false);
        self.history.forget_site(site);
        self.closed.forget_site(site);
    }

    /// The last window is closed: what the settings do not keep goes.
    pub fn clear_on_close(&mut self) {
        let clear = self.settings.clear_on_close;
        if clear.history {
            self.forget_visits(Span::Everything, self.clock.now());
        }
        if clear.cookies {
            self.sites.clear_all();
        }
    }

    /// The sites that have something of their own, in alphabetical order.
    pub fn known_sites(&self) -> Vec<String> {
        let own = self.sites.hosts().into_iter();
        let mut sites: Vec<String> = own
            .chain(self.blocking.off_hosts())
            .map(String::from)
            .collect();
        sites.sort_unstable();
        sites.dedup();
        sites
    }
}
