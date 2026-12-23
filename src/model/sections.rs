//! The sections of the settings and the rows they hold, which the search of
//! the settings looks through.

use super::settings::Settings;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    General,
    Search,
    Tabs,
    Blocking,
    Privacy,
    Sites,
    Passwords,
    Import,
    Sync,
    Appearance,
    Downloads,
    About,
}

impl Section {
    pub const ALL: [Section; 12] = [
        Section::General,
        Section::Search,
        Section::Tabs,
        Section::Blocking,
        Section::Privacy,
        Section::Sites,
        Section::Passwords,
        Section::Import,
        Section::Sync,
        Section::Appearance,
        Section::Downloads,
        Section::About,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Section::General => "General",
            Section::Search => "Search",
            Section::Tabs => "Tabs",
            Section::Blocking => "Blocking",
            Section::Privacy => "Privacy",
            Section::Sites => "Sites",
            Section::Passwords => "Passwords",
            Section::Import => "Import",
            Section::Sync => "Sync",
            Section::Appearance => "Appearance",
            Section::Downloads => "Downloads",
            Section::About => "About",
        }
    }

    /// The last part of the page's address, and the name tests know it by.
    pub fn slug(self) -> &'static str {
        match self {
            Section::General => "general",
            Section::Search => "search",
            Section::Tabs => "tabs",
            Section::Blocking => "blocking",
            Section::Privacy => "privacy",
            Section::Sites => "sites",
            Section::Passwords => "passwords",
            Section::Import => "import",
            Section::Sync => "sync",
            Section::Appearance => "appearance",
            Section::Downloads => "downloads",
            Section::About => "about",
        }
    }

    pub fn from_slug(slug: &str) -> Option<Section> {
        Section::ALL
            .into_iter()
            .find(|section| section.slug() == slug)
    }

    pub fn items(self) -> &'static [Item] {
        match self {
            Section::General => &[
                Item::OnStart,
                Item::DefaultBrowser,
                Item::Languages,
                Item::Spelling,
                Item::Gestures,
            ],
            Section::Search => &[Item::Engine, Item::Matches, Item::Suggestions],
            Section::Tabs => &[Item::Sleep, Item::AskClose],
            Section::Blocking => &[
                Item::BlockedWeek,
                Item::BlockAds,
                Item::BlockTrackers,
                Item::BlockCookies,
                Item::BlockDangerous,
                Item::FilterLists,
                Item::BlockingOff,
            ],
            Section::Privacy => &[
                Item::KeepHistory,
                Item::ClearOnClose,
                Item::ClearData,
                Item::PrivateWindow,
                Item::Unencrypted,
                Item::Dns,
                Item::SendsNothing,
            ],
            Section::Sites => &[Item::SiteAnswers, Item::SiteList],
            Section::Passwords => &[
                Item::OfferPasswords,
                Item::FillPasswords,
                Item::ConfirmPasswords,
                Item::ShowPasswords,
            ],
            Section::Import => &[Item::ImportBrowser, Item::ImportFile],
            Section::Sync => &[Item::SyncAccount, Item::SyncWhat, Item::SyncComputers],
            Section::Appearance => &[Item::Theme, Item::PageZoom, Item::FontSize, Item::LeastSize],
            Section::Downloads => &[Item::DownloadFolder, Item::AskWhere],
            Section::About => &[Item::Product, Item::Updates, Item::AutoUpdate, Item::Links],
        }
    }
}

/// One row of a section: the unit the search finds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    OnStart,
    DefaultBrowser,
    Languages,
    Spelling,
    Gestures,
    Engine,
    Matches,
    Suggestions,
    Sleep,
    AskClose,
    BlockedWeek,
    BlockAds,
    BlockTrackers,
    BlockCookies,
    BlockDangerous,
    FilterLists,
    BlockingOff,
    KeepHistory,
    ClearOnClose,
    ClearData,
    PrivateWindow,
    Dns,
    Unencrypted,
    SendsNothing,
    SiteAnswers,
    SiteList,
    OfferPasswords,
    FillPasswords,
    ConfirmPasswords,
    ShowPasswords,
    ImportBrowser,
    ImportFile,
    SyncAccount,
    SyncWhat,
    SyncComputers,
    Theme,
    PageZoom,
    FontSize,
    LeastSize,
    DownloadFolder,
    AskWhere,
    Product,
    Updates,
    AutoUpdate,
    Links,
}

impl Item {
    pub fn name(self) -> &'static str {
        match self {
            Item::OnStart => "On start",
            Item::DefaultBrowser => "Default browser",
            Item::Languages => "Languages of sites",
            Item::Spelling => "Check spelling",
            Item::Gestures => "Mouse gestures",
            Item::Engine => "Search engine",
            Item::Matches => "Show matches from open tabs, history and bookmarks while typing",
            Item::Suggestions => "Suggestions of the search engine while typing",
            Item::Sleep => "Put tabs to sleep",
            Item::AskClose => "Ask before closing several tabs",
            Item::BlockedWeek => "Blocked in the last 7 days",
            Item::BlockAds => "Block ads",
            Item::BlockTrackers => "Block trackers",
            Item::BlockCookies => "Block cookies of other sites",
            Item::BlockDangerous => "Block dangerous sites",
            Item::FilterLists => "Filter lists",
            Item::BlockingOff => "Sites where blocking is off",
            Item::KeepHistory => "Keep the history",
            Item::ClearOnClose => "Clear when Anticenter closes",
            Item::ClearData => "Clear browsing data",
            Item::PrivateWindow => "What a private window keeps",
            Item::Dns => "Encrypted DNS",
            Item::Unencrypted => "Ask before opening a site without encryption",
            Item::SendsNothing => "What Anticenter sends about you",
            Item::SiteAnswers => "For all sites",
            Item::SiteList => "Your sites",
            Item::OfferPasswords => "Offer to save passwords",
            Item::FillPasswords => "Fill in passwords by itself",
            Item::ConfirmPasswords => "Confirm it is you before showing passwords",
            Item::ShowPasswords => "Saved passwords",
            Item::ImportBrowser => "Import from another browser",
            Item::ImportFile => "From a file",
            Item::SyncAccount => "Sync account",
            Item::SyncWhat => "What syncs",
            Item::SyncComputers => "Computers",
            Item::Theme => "Theme",
            Item::PageZoom => "Page zoom",
            Item::FontSize => "Text size on sites",
            Item::LeastSize => "Smallest text size",
            Item::DownloadFolder => "Download folder",
            Item::AskWhere => "Ask where to save each file",
            Item::Product => "Anticenter",
            Item::Updates => "Updates",
            Item::AutoUpdate => "Update automatically",
            Item::Links => "Source code and licenses",
        }
    }

    /// The name tests and selectors know the row by.
    pub fn id(self) -> &'static str {
        match self {
            Item::OnStart => "on-start",
            Item::DefaultBrowser => "default-browser",
            Item::Languages => "languages",
            Item::Spelling => "spelling",
            Item::Gestures => "gestures",
            Item::Engine => "engine",
            Item::Matches => "matches",
            Item::Suggestions => "suggestions",
            Item::Sleep => "sleep",
            Item::AskClose => "ask-close",
            Item::BlockedWeek => "blocked-week",
            Item::BlockAds => "block-ads",
            Item::BlockTrackers => "block-trackers",
            Item::BlockCookies => "block-cookies",
            Item::BlockDangerous => "block-dangerous",
            Item::FilterLists => "filter-lists",
            Item::BlockingOff => "blocking-off",
            Item::KeepHistory => "keep-history",
            Item::ClearOnClose => "clear-on-close",
            Item::ClearData => "clear-data",
            Item::PrivateWindow => "private-window",
            Item::Dns => "dns",
            Item::Unencrypted => "unencrypted",
            Item::SendsNothing => "sends-nothing",
            Item::SiteAnswers => "site-answers",
            Item::SiteList => "site-list",
            Item::OfferPasswords => "offer-passwords",
            Item::FillPasswords => "fill-passwords",
            Item::ConfirmPasswords => "confirm-passwords",
            Item::ShowPasswords => "saved-passwords",
            Item::ImportBrowser => "import-browser",
            Item::ImportFile => "import-file",
            Item::SyncAccount => "sync-account",
            Item::SyncWhat => "sync-what",
            Item::SyncComputers => "sync-computers",
            Item::Theme => "theme",
            Item::PageZoom => "page-zoom",
            Item::FontSize => "font-size",
            Item::LeastSize => "least-size",
            Item::DownloadFolder => "download-folder",
            Item::AskWhere => "ask-where",
            Item::Product => "product",
            Item::Updates => "updates",
            Item::AutoUpdate => "auto-update",
            Item::Links => "links",
        }
    }

    /// The line of `muted` text under the name, where the row has one.
    pub fn caption(self, settings: &Settings) -> Option<String> {
        let text = match self {
            Item::DefaultBrowser => {
                return Some(
                    if settings.default_browser {
                        "Anticenter is your default browser"
                    } else {
                        "Anticenter isn't your default browser"
                    }
                    .into(),
                );
            }
            Item::DownloadFolder => return Some(settings.download_folder.clone()),
            Item::ClearData => "History, cookies and site data, the cache",
            Item::PrivateWindow => "Nothing: history, cookies and the cache go when it closes.",
            Item::PageZoom => "For sites without a zoom of their own",
            Item::SyncAccount => {
                "Your bookmarks, passwords, history and open tabs on every computer.\n\
                 They are encrypted here: the server can't read them."
            }
            Item::Languages => {
                "Sites that have several languages open in the first of these they know."
            }
            Item::Spelling => "While you type on sites, in the languages ticked here",
            Item::Gestures => {
                "Hold the right button over a page and draw: left goes back, right forward, \
                 down opens a tab, down then right closes it, up then down loads it again."
            }
            Item::Suggestions => {
                "The engine gets every letter you type. A private window never asks it."
            }
            Item::Sleep => {
                "A sleeping tab gives its memory back and loads again when you open it. A tab that plays sound stays awake."
            }
            Item::BlockDangerous => {
                "Sites from the lists that steal passwords or spread harmful programs"
            }
            Item::Dns => {
                "Your internet provider sees which sites you open unless these requests are encrypted. The server you choose sees them then."
            }
            Item::SendsNothing => {
                "Nothing. It goes online by itself for updates and filter lists, and for sync and search suggestions once you turn them on."
            }
            Item::ConfirmPasswords => "With the system's own check: your face, finger or PIN",
            Item::FontSize => "Where a site sets no size of its own",
            Item::LeastSize => "Smaller text on sites is made this large.",
            Item::Product => "A web browser with its own engine",
            Item::AutoUpdate => {
                "Anticenter looks for a newer version once a day, downloads it and puts it in place the next time it starts. With this off, you do it here by hand."
            }
            _ => return None,
        };
        Some(text.into())
    }

    /// Whether `query` stands in the name or the caption, in any case.
    pub fn matches(self, query: &str, settings: &Settings) -> bool {
        let query = query.trim().to_lowercase();
        let caption = self.caption(settings).unwrap_or_default().to_lowercase();
        self.name().to_lowercase().contains(&query) || caption.contains(&query)
    }

    /// The rows of the sync that only an account has.
    pub fn needs_account(self) -> bool {
        matches!(self, Item::SyncWhat | Item::SyncComputers)
    }
}

/// The rows that match `query`, grouped by section in the order of the list.
/// `signed_in` tells whether the rows that need an account exist.
pub fn found(query: &str, settings: &Settings, signed_in: bool) -> Vec<(Section, Vec<Item>)> {
    Section::ALL
        .into_iter()
        .filter_map(|section| {
            let items: Vec<Item> = section
                .items()
                .iter()
                .copied()
                .filter(|item| {
                    (signed_in || !item.needs_account()) && item.matches(query, settings)
                })
                .collect();
            (!items.is_empty()).then_some((section, items))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slug_names_its_section_and_only_it() {
        for section in Section::ALL {
            assert_eq!(Section::from_slug(section.slug()), Some(section));
        }
        assert_eq!(Section::from_slug("nowhere"), None);
    }

    #[test]
    fn every_row_stands_in_exactly_one_section() {
        let mut seen: Vec<Item> = Vec::new();
        for section in Section::ALL {
            for item in section.items() {
                assert!(!seen.contains(item), "{}", item.name());
                seen.push(*item);
            }
        }
        assert_eq!(seen.len(), 45);
    }

    #[test]
    fn every_row_has_an_id_of_its_own() {
        let ids: std::collections::HashSet<_> = Section::ALL
            .iter()
            .flat_map(|section| section.items())
            .map(|item| item.id())
            .collect();
        assert_eq!(ids.len(), 45);
    }

    #[test]
    fn the_search_looks_at_names_and_captions_in_any_case() {
        let settings = Settings::default();
        let found = found("COOKIE", &settings, false);
        let sections: Vec<Section> = found.iter().map(|(section, _)| *section).collect();
        assert_eq!(sections, [Section::Blocking, Section::Privacy]);
        assert_eq!(found[0].1, [Item::BlockCookies]);
        assert_eq!(found[1].1, [Item::ClearData, Item::PrivateWindow]);
        assert!(super::found("tomato", &settings, true).is_empty());
    }

    #[test]
    fn the_caption_of_the_default_browser_follows_the_setting() {
        let mut settings = Settings::default();
        assert!(Item::DefaultBrowser.matches("isn't your default", &settings));
        settings.default_browser = true;
        assert!(!Item::DefaultBrowser.matches("isn't your default", &settings));
        assert!(Item::DefaultBrowser.matches("is your default", &settings));
    }

    #[test]
    fn the_rows_of_an_account_are_found_only_with_one() {
        let settings = Settings::default();
        let without = found("computers", &settings, false);
        assert!(without.is_empty());
        assert_eq!(
            found("computers", &settings, true)[0].1,
            [Item::SyncComputers]
        );
    }
}
