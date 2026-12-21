//! What a window starts from: the owner's tabs, history and bookmarks.

use super::blocking::Blocking;
use super::bookmarks::Bookmarks;
use super::clock::Clock;
use super::closed::ClosedTabs;
use super::downloads::Downloads;
use super::filters::Filters;
use super::history::History;
use super::import::Source;
use super::passwords::Passwords;
use super::settings::Settings;
use super::shared::Shared;
use super::site::Sites;
use super::sync::Account;
use super::tabs::Tabs;
use super::updates::Updates;

pub struct Profile {
    pub tabs: Tabs,
    pub history: History,
    /// The tabs of the last 24 hours that can come back.
    pub closed: ClosedTabs,
    pub bookmarks: Bookmarks,
    pub downloads: Downloads,
    pub blocking: Blocking,
    pub sites: Sites,
    pub passwords: Passwords,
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

impl Profile {
    /// The tabs of a window, and the rest, which all windows share.
    pub fn split(self) -> (Tabs, Shared) {
        let shared = Shared {
            history: self.history,
            closed: self.closed,
            bookmarks: self.bookmarks,
            downloads: self.downloads,
            passwords: self.passwords,
            blocking: self.blocking,
            sites: self.sites,
            settings: self.settings,
            filters: self.filters,
            browsers: self.browsers,
            account: self.account,
            updates: self.updates,
            clock: self.clock,
        };
        (self.tabs, shared)
    }

    /// One new tab and nothing remembered.
    pub fn empty() -> Profile {
        Profile {
            tabs: Tabs::default(),
            history: History::default(),
            closed: ClosedTabs::default(),
            bookmarks: Bookmarks::default(),
            downloads: Downloads::default(),
            blocking: Blocking::default(),
            sites: Sites::default(),
            passwords: Passwords::default(),
            settings: Settings::default(),
            filters: Filters::undownloaded(),
            browsers: Vec::new(),
            account: None,
            updates: Updates::default(),
            clock: Clock::system(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_profile_has_chosen_no_engine() {
        assert_eq!(Profile::empty().settings.engine, None);
    }

    #[test]
    fn a_profile_splits_into_the_tabs_of_a_window_and_what_all_windows_share() {
        let mut profile = Profile::empty();
        profile.history.visit(
            "Tides",
            "https://tides.example/",
            jiff::civil::datetime(2026, 12, 21, 9, 0, 0, 0),
        );
        profile.bookmarks.add(
            "Tides",
            "https://tides.example/",
            jiff::civil::date(2026, 12, 21),
        );
        let (tabs, shared) = profile.split();
        assert_eq!(tabs.list().len(), 1);
        assert_eq!(shared.history.visits().len(), 1);
        assert_eq!(shared.bookmarks.total(), 1);
        assert!(shared.account.is_none());
    }
}
