//! The profile of Olena Marchuk for debug builds (spec 9.1): her tabs, her
//! history and her bookmarks. Every made-up site stands under a reserved
//! `.example` address; real hosts appear only as lines of text.

use crate::model::clock::Clock;
use crate::model::filters::{FilterList, Filters};
use crate::model::history::Entry;
use crate::model::import::{Source, Unreadable};
use crate::model::languages::Languages;
use crate::model::page::{Page, Trouble};
use crate::model::profile::Profile;
use crate::model::settings::{SearchEngine, Settings};
use crate::model::tabs::Tabs;
use crate::model::updates::Updates;
use jiff::civil::{DateTime, datetime};

mod activity;
mod bookmarks;
mod history;
mod passwords;
mod sites;
mod words;

pub use sites::{links_on, request_of, suggestions, weight_of};
pub use words::page_text;

pub use activity::private_download;

/// The demo stands at one moment, so that pictures and tests stay the same:
/// Monday, 21 December 2026, 11:20.
pub const NOW: DateTime = datetime(2026, 12, 21, 11, 20, 0, 0);

pub const NIGHT_SKY: &str = "https://night-sky.example/anticenter";
pub const HARBOR_DOCS: &str = "https://docs.harbor.example/first-ledger";
pub const WPT: &str = "https://wpt.fyi/results";
pub const BALCONY: &str = "https://fix-it-yourself.example/balcony-door";
pub const OLD_FORUM: &str = "http://old-forum.example/swap";
pub const NOT_FOUND: &str = "https://nigth-sky.example/";
pub const OFFLINE: &str = "https://weather.example/lviv";
pub const CERTIFICATE: &str = "https://expired-club.example/";
pub const DANGEROUS: &str = "https://free-telescope.example/";

/// The tabs she has open, the first one shown.
const TABS: [(&str, &str, Page); 5] = [
    (
        "Looking away from the center of the galaxy",
        NIGHT_SKY,
        Page::Picture("demo/night-sky.png"),
    ),
    (
        "Your first ledger - Harbor docs",
        HARBOR_DOCS,
        Page::Picture("demo/harbor-docs.png"),
    ),
    ("web-platform-tests dashboard", WPT, Page::NoPicture),
    (
        "Balcony door won't close: fixing it before the first frost, step by step with pictures",
        BALCONY,
        Page::NoPicture,
    ),
    (
        "Old forum: telescope swap",
        OLD_FORUM,
        Page::Trouble(Trouble::NotEncrypted),
    ),
];

/// The sites the demo has a page for. Anything else has no picture.
const SITES: [(&str, Page); 7] = [
    (NIGHT_SKY, TABS[0].2),
    (HARBOR_DOCS, TABS[1].2),
    (OLD_FORUM, Page::Trouble(Trouble::NotEncrypted)),
    (NOT_FOUND, Page::Trouble(Trouble::NotFound)),
    (OFFLINE, Page::Trouble(Trouble::Offline)),
    (CERTIFICATE, Page::Trouble(Trouble::Certificate)),
    (DANGEROUS, Page::Trouble(Trouble::Dangerous)),
];

/// Her whole profile, the first tab shown.
pub fn profile() -> Profile {
    let mut tabs = Tabs::default();
    let placeholder = tabs.active().id;
    for (title, address, page) in TABS {
        add_tab(&mut tabs, title, address, page);
    }
    tabs.close(placeholder);
    tabs.activate_number(1);
    // Nobody has looked at it since the morning.
    let balcony = tabs.list()[3].id;
    tabs.get_mut(balcony).expect("her fourth tab").asleep = true;
    Profile {
        tabs,
        history: history::history(NOW),
        closed: sites::closed(),
        bookmarks: bookmarks::bookmarks(NOW.date()),
        downloads: activity::downloads(NOW),
        passwords: passwords::passwords(),
        clock: Clock::fixed(NOW),
        blocking: activity::blocking(),
        sites: activity::sites(),
        settings: Settings {
            engine: Some(SearchEngine::DuckDuckGo),
            languages: Languages::of(&["uk", "en", "pl"]),
            start_pages: vec![NIGHT_SKY.into(), WPT.into()],
            ..Settings::default()
        },
        filters: filters(),
        browsers: browsers(),
        account: None,
        updates: Updates::Latest(Some(datetime(2026, 12, 21, 9, 5, 0, 0))),
    }
}

/// The lists the blocker works from, fetched this morning.
fn filters() -> Filters {
    let fetched = Some(datetime(2026, 12, 21, 9, 5, 0, 0));
    Filters::new(vec![
        FilterList::new("uBlock filters", 41_826, fetched),
        FilterList::new("EasyList", 72_314, fetched),
        FilterList::new("EasyPrivacy", 53_907, fetched),
        FilterList::new("Peter Lowe's ad and tracking servers", 3_418, fetched),
        FilterList::new("uBlock filters: badware risks", 6_207, fetched),
        FilterList::new("Online malicious URL blocklist", 11_964, fetched),
    ])
}

/// The other browsers on her computer: Chrome with two profiles, Edge and
/// Firefox.
pub fn browsers() -> Vec<Source> {
    let source = |name: &str, bookmarks, passwords, history| Source {
        name: name.into(),
        bookmarks,
        passwords,
        history,
        unreadable: Vec::new(),
    };
    let mut chrome = source("Chrome (Olena)", 214, 96, 12_480);
    chrome.unreadable = vec![Unreadable::new("photo-club.example", "has no user name")];
    vec![
        chrome,
        source("Chrome (Work)", 38, 12, 2_210),
        source("Microsoft Edge", 27, 18, 3_904),
        source("Firefox", 9, 4, 1_180),
    ]
}

/// Opens a tab after the active one with a page of its own.
pub fn add_tab(tabs: &mut Tabs, title: &str, address: &str, page: Page) {
    let id = tabs.open(Some(address));
    let tab = tabs.get_mut(id).expect("the tab was just opened");
    tab.title = title.into();
    tab.weight = weight_of(address);
    tab.page = page;
}

/// Titles her history offers, for the scenarios that need many tabs.
pub fn history_entries() -> Vec<Entry> {
    history::entries()
}

/// The page of a site the demo knows; the end of an address does not matter.
pub fn page_for(address: &str) -> Option<Page> {
    let wanted = address.trim_end_matches('/');
    SITES
        .iter()
        .find(|(known, _)| known.trim_end_matches('/') == wanted)
        .map(|(_, page)| *page)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn her_profile_has_five_tabs_and_the_first_one_shown() {
        let profile = profile();
        assert_eq!(profile.tabs.list().len(), 5);
        assert_eq!(profile.tabs.active_position(), 0);
        assert_eq!(profile.tabs.active().address.as_deref(), Some(NIGHT_SKY));
        assert_eq!(profile.history.visits().len(), 40);
        let folders: Vec<usize> = profile
            .bookmarks
            .folders()
            .iter()
            .map(|folder| folder.entries.len())
            .collect();
        assert_eq!(folders, [7, 6, 8, 10, 0]);
        assert_eq!(profile.bookmarks.total(), 31);
    }

    #[test]
    fn every_open_tab_is_in_her_history() {
        let profile = profile();
        for tab in profile.tabs.list() {
            let address = tab.address.as_deref().unwrap();
            assert_eq!(profile.history.title_of(address), Some(&*tab.title));
        }
    }

    #[test]
    fn the_demo_knows_its_pictures_and_its_trouble() {
        assert_eq!(
            page_for("https://night-sky.example/anticenter/"),
            Some(Page::Picture("demo/night-sky.png"))
        );
        assert_eq!(
            page_for("https://nigth-sky.example"),
            Some(Page::Trouble(Trouble::NotFound))
        );
        assert_eq!(page_for("https://wpt.fyi/results"), None);
        assert_eq!(history_entries().len(), 40);
    }
}
