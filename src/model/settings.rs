//! What the owner chooses.

use super::choices::{Choice, ClearOnClose, Dns, KeepHistory, SleepAfter};
use super::languages::Languages;
use super::tabs::{zoom_down, zoom_up};

/// The search engines of the first-launch choice (spec 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchEngine {
    Google,
    DuckDuckGo,
    Bing,
    BraveSearch,
    Startpage,
}

impl SearchEngine {
    pub const ALL: [SearchEngine; 5] = [
        SearchEngine::Google,
        SearchEngine::DuckDuckGo,
        SearchEngine::Bing,
        SearchEngine::BraveSearch,
        SearchEngine::Startpage,
    ];

    /// The engines in an order that depends on `seed`: the first launch lists
    /// them so, and none comes first because of where it stands.
    pub fn shuffled(seed: u64) -> [SearchEngine; 5] {
        let mut engines = SearchEngine::ALL;
        let mut state = seed;
        for at in (1..engines.len()).rev() {
            // A linear congruential step (Knuth's constants): the order only
            // has to differ from launch to launch, not to be unpredictable.
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            engines.swap(at, (state >> 33) as usize % (at + 1));
        }
        engines
    }

    /// The name tests and selectors know the engine by.
    pub fn id(self) -> &'static str {
        match self {
            SearchEngine::Google => "google",
            SearchEngine::DuckDuckGo => "duckduckgo",
            SearchEngine::Bing => "bing",
            SearchEngine::BraveSearch => "brave",
            SearchEngine::Startpage => "startpage",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            SearchEngine::Google => "Google",
            SearchEngine::DuckDuckGo => "DuckDuckGo",
            SearchEngine::Bing => "Bing",
            SearchEngine::BraveSearch => "Brave Search",
            SearchEngine::Startpage => "Startpage",
        }
    }

    /// The address of the results page for `text`.
    pub fn search_address(self, text: &str) -> String {
        let base = match self {
            SearchEngine::Google => "https://www.google.com/search?q=",
            SearchEngine::DuckDuckGo => "https://duckduckgo.com/?q=",
            SearchEngine::Bing => "https://www.bing.com/search?q=",
            SearchEngine::BraveSearch => "https://search.brave.com/search?q=",
            SearchEngine::Startpage => "https://www.startpage.com/do/search?q=",
        };
        format!("{base}{}", percent_encode(text))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnStart {
    LastTabs,
    NewTab,
    /// `Settings::start_pages`.
    Pages,
}

impl Choice for OnStart {
    const ALL: &'static [OnStart] = &[OnStart::LastTabs, OnStart::NewTab, OnStart::Pages];
    const PREFIX: &'static str = "start";

    fn label(self) -> &'static str {
        match self {
            OnStart::LastTabs => "Open the tabs from last time",
            OnStart::NewTab => "Open a new tab",
            OnStart::Pages => "Open these pages",
        }
    }

    fn id(self) -> &'static str {
        match self {
            OnStart::LastTabs => "last-tabs",
            OnStart::NewTab => "new-tab",
            OnStart::Pages => "pages",
        }
    }
}

/// The sizes of the text on sites, in pixels.
pub const FONT_SIZES: [u8; 9] = [12, 13, 14, 16, 18, 20, 22, 24, 28];
/// The least size a site may use; 0 leaves it to the site.
pub const LEAST_SIZES: [u8; 8] = [0, 9, 10, 11, 12, 14, 16, 18];

/// The size `by` steps from `size` in `sizes`; the ends stay.
pub fn size_step(sizes: &[u8], size: u8, by: isize) -> u8 {
    let at = sizes.iter().position(|step| *step == size).unwrap_or(0);
    let last = sizes.len() as isize - 1;
    sizes[(at as isize + by).clamp(0, last) as usize]
}

/// Which palette the windows wear.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeChoice {
    System,
    Dark,
    Light,
}

impl ThemeChoice {
    pub const ALL: [ThemeChoice; 3] = [ThemeChoice::System, ThemeChoice::Dark, ThemeChoice::Light];

    pub fn label(self) -> &'static str {
        match self {
            ThemeChoice::System => "Like the system",
            ThemeChoice::Dark => "Dark",
            ThemeChoice::Light => "Light",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            ThemeChoice::System => "system",
            ThemeChoice::Dark => "dark",
            ThemeChoice::Light => "light",
        }
    }

    /// `Some(true)` for dark, `None` to follow the system.
    pub fn forced_dark(self) -> Option<bool> {
        match self {
            ThemeChoice::System => None,
            ThemeChoice::Dark => Some(true),
            ThemeChoice::Light => Some(false),
        }
    }
}

/// Where downloads go until the owner picks another folder.
const DOWNLOADS: &str = if cfg!(target_os = "macos") {
    "/Users/olena/Downloads"
} else {
    "C:\\Users\\Olena\\Downloads"
};

/// The switches and choices of the settings page. The blocking of ads and
/// trackers is kept by `Blocking`, which reports what it stops.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub on_start: OnStart,
    /// The addresses `OnStart::Pages` opens.
    pub start_pages: Vec<String>,
    pub languages: Languages,
    /// Mistakes are underlined while typing on sites.
    pub spelling: bool,
    /// Drawing with the right button held moves around (AC43).
    pub gestures: bool,
    pub default_browser: bool,
    /// `None` until the first launch has chosen one: none gets a default.
    pub engine: Option<SearchEngine>,
    pub show_matches: bool,
    /// The engine gets every letter typed and answers with suggestions.
    pub suggestions: bool,
    pub sleep: bool,
    pub sleep_after: SleepAfter,
    pub ask_close: bool,
    pub block_other_cookies: bool,
    pub block_dangerous: bool,
    pub keep_history: KeepHistory,
    pub clear_on_close: ClearOnClose,
    pub dns: Dns,
    /// Ask before a site whose connection is not encrypted.
    pub ask_unencrypted: bool,
    pub offer_passwords: bool,
    pub fill_passwords: bool,
    /// The system confirms who is at the computer before a password is shown.
    pub confirm_passwords: bool,
    pub theme: ThemeChoice,
    /// The zoom of a new tab in percent, one of the zoom steps.
    pub zoom: u16,
    /// One of `FONT_SIZES`, and one of `LEAST_SIZES`.
    pub font_size: u8,
    pub least_size: u8,
    pub download_folder: String,
    pub ask_where: bool,
    /// A newer version is looked for, downloaded and put in place without a
    /// question.
    pub auto_update: bool,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            on_start: OnStart::LastTabs,
            start_pages: Vec::new(),
            languages: Languages::of(&["en"]),
            spelling: true,
            gestures: true,
            default_browser: false,
            engine: None,
            show_matches: true,
            suggestions: false,
            sleep: true,
            sleep_after: SleepAfter::TwoHours,
            ask_close: false,
            block_other_cookies: true,
            block_dangerous: true,
            keep_history: KeepHistory::Always,
            clear_on_close: ClearOnClose::default(),
            dns: Dns::System,
            ask_unencrypted: true,
            offer_passwords: true,
            fill_passwords: true,
            confirm_passwords: true,
            theme: ThemeChoice::System,
            zoom: 100,
            font_size: 16,
            least_size: 0,
            download_folder: DOWNLOADS.into(),
            ask_where: false,
            auto_update: true,
        }
    }
}

impl Settings {
    pub fn zoom_in(&mut self) {
        self.zoom = zoom_up(self.zoom);
    }

    pub fn zoom_out(&mut self) {
        self.zoom = zoom_down(self.zoom);
    }
}

/// Everything but the unreserved characters of RFC 3986 becomes `%XX`.
pub(super) fn percent_encode(text: &str) -> String {
    let mut encoded = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            encoded.push(char::from(byte));
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [SearchEngine; 5] = SearchEngine::ALL;

    #[test]
    fn every_engine_has_a_name_and_its_own_address() {
        let mut addresses: Vec<String> = ALL.iter().map(|e| e.search_address("rust")).collect();
        assert!(
            addresses
                .iter()
                .all(|a| a.starts_with("https://") && a.ends_with("q=rust"))
        );
        addresses.dedup();
        assert_eq!(addresses.len(), 5);
        assert_eq!(SearchEngine::BraveSearch.name(), "Brave Search");
        assert_eq!(SearchEngine::Google.name(), "Google");
        assert_eq!(SearchEngine::DuckDuckGo.name(), "DuckDuckGo");
        assert_eq!(SearchEngine::Bing.name(), "Bing");
        assert_eq!(SearchEngine::Startpage.name(), "Startpage");
    }

    #[test]
    fn the_query_is_percent_encoded() {
        assert_eq!(
            SearchEngine::DuckDuckGo.search_address("c++ & rust/é"),
            "https://duckduckgo.com/?q=c%2B%2B%20%26%20rust%2F%C3%A9"
        );
        assert!(
            SearchEngine::Bing
                .search_address("a-b_c.d~e")
                .ends_with("a-b_c.d~e")
        );
    }

    #[test]
    fn the_first_launch_lists_every_engine_once_in_an_order_that_stays_for_a_seed() {
        let mut orders = std::collections::HashSet::new();
        for seed in 0..40 {
            let order = SearchEngine::shuffled(seed);
            assert_eq!(order, SearchEngine::shuffled(seed));
            let mut sorted = order.map(SearchEngine::id);
            sorted.sort_unstable();
            let mut all = SearchEngine::ALL.map(SearchEngine::id);
            all.sort_unstable();
            assert_eq!(sorted, all, "seed {seed}");
            orders.insert(order.map(SearchEngine::id));
        }
        assert!(orders.len() > 10, "{} orders in 40 seeds", orders.len());
    }

    #[test]
    fn the_engines_have_ids_that_differ() {
        let ids: std::collections::HashSet<_> = SearchEngine::ALL.iter().map(|e| e.id()).collect();
        assert_eq!(ids.len(), 5);
    }

    #[test]
    fn the_theme_choices_force_a_palette_or_follow_the_system() {
        assert_eq!(ThemeChoice::System.forced_dark(), None);
        assert_eq!(ThemeChoice::Dark.forced_dark(), Some(true));
        assert_eq!(ThemeChoice::Light.forced_dark(), Some(false));
        let labels: Vec<_> = ThemeChoice::ALL.iter().map(|t| t.label()).collect();
        assert_eq!(labels, ["Like the system", "Dark", "Light"]);
    }

    #[test]
    fn the_start_choices_are_named() {
        assert_eq!(OnStart::LastTabs.label(), "Open the tabs from last time");
        assert_eq!(OnStart::NewTab.label(), "Open a new tab");
        assert_ne!(OnStart::LastTabs.id(), OnStart::NewTab.id());
    }

    #[test]
    fn the_zoom_of_new_tabs_steps_and_stops_at_the_ends() {
        let mut settings = Settings::default();
        assert_eq!(settings.zoom, 100);
        settings.zoom_in();
        assert_eq!(settings.zoom, 110);
        for _ in 0..30 {
            settings.zoom_in();
        }
        assert_eq!(settings.zoom, 500);
        for _ in 0..30 {
            settings.zoom_out();
        }
        assert_eq!(settings.zoom, 25);
    }

    #[test]
    fn the_download_folder_is_the_one_of_her_system() {
        let folder = Settings::default().download_folder;
        if cfg!(target_os = "macos") {
            assert_eq!(folder, "/Users/olena/Downloads");
        } else {
            assert_eq!(folder, "C:\\Users\\Olena\\Downloads");
        }
        assert!(Settings::default().show_matches);
    }

    #[test]
    fn a_size_goes_step_by_step_and_stops_at_the_ends() {
        assert_eq!(size_step(&FONT_SIZES, 16, 1), 18);
        assert_eq!(size_step(&FONT_SIZES, 12, -1), 12);
        assert_eq!(size_step(&LEAST_SIZES, 0, 1), 9);
        assert_eq!(size_step(&LEAST_SIZES, 18, 1), 18);
    }
}
