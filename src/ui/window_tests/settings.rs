//! The settings page: its frame, the sections that hold switches and
//! choices, and the search over all of them.

use super::{Win, main_key};
use crate::model::own::OwnPage;
use crate::model::page::Page;
use crate::model::sections::{Item, Section};
use crate::model::settings::{OnStart, SearchEngine, ThemeChoice};
use crate::ui::theme::palette;
use gpui_kit::px;

fn named(text: String) -> &'static str {
    Box::leak(text.into_boxed_str())
}

fn field_text(win: &Win) -> String {
    win.browser
        .read_with(&win.cx, |b, cx| b.address.read(cx).value().to_string())
}

#[test]
fn the_scenarios_of_the_settings_open_the_page_and_the_state_they_are_named_for() {
    for (name, selector) in [
        ("settings", "row-on-start"),
        ("settings-search", "row-engine"),
        ("settings-blocking", "blocking-off-night-sky.example"),
        ("settings-privacy-dialog", "dialog"),
        ("settings-import", "row-import-browser"),
        ("settings-importing", "import-progress"),
        ("settings-imported", "import-result"),
        ("settings-sync", "sync-sign-in"),
        ("sync-email", "field-email"),
        ("sync-code", "code-boxes"),
        ("sync-code-wrong", "error-code"),
        ("sync-passphrase", "field-passphrase"),
        ("sync-recovery", "recovery-code"),
        // unslop-allow: the name of the scenario is the stage brief's
        ("sync-unlock", "sync-use-recovery"),
        ("settings-synced", "sync-status"),
        ("settings-sync-failed", "sync-failed"),
        ("settings-appearance", "row-theme"),
        ("settings-about", "about-version"),
        ("settings-passwords", "switch-offer"),
        ("settings-downloads", "switch-ask"),
        ("settings-found", "settings-found"),
    ] {
        let mut win = Win::shot(name);
        assert!(win.shown("settings-page"), "{name}");
        assert!(win.shown(selector), "{name}: {selector}");
        assert_eq!(win.tab_count(), 6, "{name}");
    }
}

#[test]
fn the_list_of_sections_is_190_wide_with_rows_of_34_and_the_section_stands_at_most_620_wide() {
    let mut win = Win::shot("settings");
    for section in Section::ALL {
        let row = win.bounds(named(format!("settings-section-{}", section.slug())));
        assert_eq!(row.size.width, px(190.), "{}", section.title());
        assert_eq!(row.size.height, px(34.), "{}", section.title());
    }
    let column = win.bounds("settings-column");
    assert!(column.size.width <= px(620.));
    let page = win.bounds("settings-page");
    let nav = win.bounds("settings-nav");
    assert_eq!(nav.left(), page.left());
    assert!(column.left() > nav.right());
}

#[test]
fn every_section_is_drawn_from_the_list_and_stays_in_the_same_tab() {
    let mut win = Win::shot("settings");
    for section in Section::ALL {
        win.press_named(&format!("settings-section-{}", section.slug()));
        assert_eq!(win.tab_count(), 6);
        assert_eq!(win.page(), Page::Own(OwnPage::Settings(section)));
        assert_eq!(
            win.address().as_deref(),
            Some(OwnPage::Settings(section).address())
        );
        assert_eq!(win.read(|b| b.tabs.active().title.clone()), "Settings");
        for item in section.items() {
            let signed_out_only = item.needs_account();
            if signed_out_only {
                continue;
            }
            assert!(win.shown(named(format!("row-{}", item.id()))), "{item:?}");
        }
    }
}

#[test]
fn the_settings_open_from_the_menu_the_key_and_about_and_are_shown_again() {
    let mut win = Win::scenario("browsing");
    win.press("menu");
    win.press("menu-settings");
    assert_eq!(win.page(), Page::Own(OwnPage::Settings(Section::General)));
    assert_eq!(win.tab_count(), 6);
    win.press("settings-section-sync");
    win.keys(&main_key("1"));
    win.keys(&main_key(","));
    assert_eq!(
        win.tab_count(),
        6,
        "the page that is open is shown, not opened twice"
    );
    assert_eq!(
        win.page(),
        Page::Own(OwnPage::Settings(Section::Sync)),
        "and stays at its section"
    );
    win.press("menu");
    win.press("menu-about");
    assert_eq!(win.tab_count(), 6);
    assert_eq!(win.page(), Page::Own(OwnPage::Settings(Section::About)));
    assert!(win.shown("about-version"));
}

#[test]
fn what_to_open_on_start_is_one_of_two() {
    let mut win = Win::shot("settings");
    assert_eq!(win.shared(|s| s.settings.on_start), OnStart::LastTabs);
    win.press("start-new-tab");
    assert_eq!(win.shared(|s| s.settings.on_start), OnStart::NewTab);
    win.press("start-last-tabs");
    assert_eq!(win.shared(|s| s.settings.on_start), OnStart::LastTabs);
}

#[test]
fn making_the_default_browser_changes_the_line_and_removes_the_button() {
    let mut win = Win::shot("settings");
    assert!(win.shown("make-default"));
    assert!(win.shown("caption-default-browser"));
    win.press("make-default");
    assert!(win.shared(|s| s.settings.default_browser));
    assert!(!win.shown("make-default"));
    assert_eq!(
        win.shared(|s| Item::DefaultBrowser.caption(&s.settings))
            .as_deref(),
        Some("Anticenter is your default browser")
    );
}

#[test]
fn the_engine_of_the_settings_is_the_one_of_the_address_field_and_the_new_tab_page() {
    let mut win = Win::scenario("settings-search");
    win.press("engine-bing");
    assert_eq!(win.shared(|s| s.settings.engine), Some(SearchEngine::Bing));
    win.press("new-tab");
    win.type_text("telescope");
    win.keys("enter");
    assert_eq!(
        win.address().as_deref(),
        Some("https://www.bing.com/search?q=telescope")
    );
    let mut win = Win::scenario("settings-search");
    win.press("engine-startpage");
    win.press("new-tab");
    win.press("new-tab-search");
    win.type_text("comet");
    win.keys("enter");
    assert_eq!(
        win.address().as_deref(),
        Some("https://www.startpage.com/do/search?q=comet")
    );
}

#[test]
fn the_five_engines_are_a_choice_with_the_chosen_one_marked() {
    let mut win = Win::shot("settings-search");
    for engine in SearchEngine::ALL {
        assert!(
            win.shown(named(format!("engine-{}", engine.id()))),
            "{}",
            engine.name()
        );
    }
    win.press("engine-google");
    assert_eq!(
        win.shared(|s| s.settings.engine),
        Some(SearchEngine::Google)
    );
}

#[test]
fn the_switch_for_matches_governs_the_list_under_the_address_field() {
    let mut win = Win::scenario("settings-search");
    win.press("new-tab");
    win.type_text("night");
    let with = win.read(|b| b.list.as_ref().map_or(0, |list| list.rows.len()));
    assert!(with > 1, "history and bookmarks match");
    win.keys("escape");
    win.press("tab-1");
    win.press("switch-matches");
    assert!(!win.shared(|s| s.settings.show_matches));
    win.press("new-tab");
    win.type_text("night");
    assert_eq!(
        win.read(|b| b.list.as_ref().map_or(0, |list| list.rows.len())),
        1
    );
    assert!(win.shown("suggestion-0"));
    assert!(!win.shown("suggestion-1"));
}

#[test]
fn the_switches_of_blocking_change_what_the_blocker_reports() {
    let mut win = Win::scenario("settings-blocking");
    let total = |win: &Win| win.shared(|s| s.blocking.total("fix-it-yourself.example"));
    assert_eq!(total(&win), 8);
    win.press("switch-ads");
    assert_eq!(total(&win), 3);
    win.press("switch-trackers");
    assert_eq!(total(&win), 0);
    win.press("switch-ads");
    win.press("switch-trackers");
    assert_eq!(total(&win), 8);
    assert!(win.shared(|s| s.settings.block_other_cookies));
    win.press("switch-cookies");
    assert!(!win.shared(|s| s.settings.block_other_cookies));
}

#[test]
fn the_filter_lists_say_when_they_were_updated_and_how_many_rules_they_hold() {
    let mut win = Win::shot("settings-blocking");
    for at in 0..6 {
        assert!(win.shown(named(format!("filter-list-{at}"))));
    }
    assert!(!win.shown("filter-list-6"));
    assert_eq!(
        win.shared(|s| s.filters.lists()[0].updated_text(s.clock.today())),
        "Updated today at 9:05"
    );
    // The count of the week stands first: the button is under the fold.
    win.scroll_sheet(400.);
    win.press("update-lists");
    assert_eq!(
        win.shared(|s| s.filters.lists()[3].updated_text(s.clock.today())),
        "Updated today at 11:20"
    );
}

#[test]
fn a_site_with_blocking_off_is_listed_and_goes_when_its_button_is_pressed() {
    let mut win = Win::shot("settings-blocking");
    win.cx.simulate_resize(gpui_kit::size(px(1280.), px(1100.)));
    win.settle();
    assert!(win.shown("blocking-off-night-sky.example"));
    assert!(win.shown("blocking-off-old-forum.example"));
    assert!(!win.shown("blocking-off-none"));
    win.press("blocking-on-night-sky.example");
    assert!(!win.shared(|s| s.blocking.is_off("night-sky.example")));
    assert!(!win.shown("blocking-off-night-sky.example"));
    win.press("blocking-on-old-forum.example");
    assert!(win.shown("blocking-off-none"));
}

#[test]
fn the_settings_of_passwords_are_switches_and_a_button_to_the_page() {
    let mut win = Win::shot("settings-passwords");
    assert!(win.shared(|s| s.settings.offer_passwords && s.settings.fill_passwords));
    win.press("switch-offer");
    win.press("switch-fill");
    assert!(win.shared(|s| !s.settings.offer_passwords && !s.settings.fill_passwords));
    win.press("show-passwords");
    assert_eq!(win.page(), Page::Own(OwnPage::Passwords));
    assert!(win.shown("passwords-page"));
    assert_eq!(win.tab_count(), 7);
}

#[test]
fn the_theme_changes_the_window_at_once() {
    let mut win = Win::shot("settings-appearance");
    let ground = |win: &mut Win| win.update(|_, _, cx| palette(cx).ground);
    let system = ground(&mut win);
    win.press("theme-light");
    assert_eq!(win.shared(|s| s.settings.theme), ThemeChoice::Light);
    let light = ground(&mut win);
    win.press("theme-dark");
    assert_eq!(win.shared(|s| s.settings.theme), ThemeChoice::Dark);
    let dark = ground(&mut win);
    assert_ne!(dark, light);
    win.press("theme-system");
    assert_eq!(win.shared(|s| s.settings.theme), ThemeChoice::System);
    assert_eq!(ground(&mut win), system);
}

#[test]
fn the_zoom_of_new_tabs_steps_with_minus_and_plus_and_new_tabs_start_there() {
    let mut win = Win::shot("settings-appearance");
    assert_eq!(win.shared(|s| s.settings.zoom), 100);
    win.press("zoom-plus");
    win.press("zoom-plus");
    assert_eq!(win.shared(|s| s.settings.zoom), 125);
    win.press("zoom-minus");
    assert_eq!(win.shared(|s| s.settings.zoom), 110);
    win.press("zoom-plus");
    win.keys(&main_key("t"));
    assert_eq!(win.read(|b| b.tabs.active().zoom), 125);
    assert_eq!(win.tab_count(), 7);
    win.keys(&main_key("2"));
    assert_eq!(
        win.read(|b| b.tabs.active().zoom),
        100,
        "tabs that were open keep theirs"
    );
}

#[test]
fn the_download_folder_is_shown_and_the_question_is_a_switch() {
    let mut win = Win::shot("settings-downloads");
    let caption = win.shared(|s| Item::DownloadFolder.caption(&s.settings));
    let folder = if cfg!(target_os = "macos") {
        "/Users/olena/Downloads"
    } else {
        "C:\\Users\\Olena\\Downloads"
    };
    assert_eq!(caption.as_deref(), Some(folder));
    assert!(win.shown("change-folder"));
    win.press("switch-ask");
    assert!(win.shared(|s| s.settings.ask_where));
}

#[test]
fn the_page_about_says_what_it_is_and_the_links_open_tabs() {
    let mut win = Win::shot("settings-about");
    assert!(win.shown("about-author"));
    assert!(win.shown("check-updates"));
    let logo = win.bounds("row-product");
    assert!(logo.size.height >= px(64.));
    win.press("about-source");
    assert_eq!(win.tab_count(), 7);
    assert_eq!(
        win.address().as_deref(),
        Some("https://github.com/Nickbur/anticenter")
    );
}

#[test]
fn the_search_shows_the_rows_that_match_by_section_and_ends_with_the_section_list() {
    let mut win = Win::shot("settings");
    win.press("settings-search");
    win.type_text("cookie");
    assert!(win.shown("settings-found"));
    assert!(win.shown("found-blocking"));
    assert!(win.shown("found-privacy"));
    assert!(!win.shown("found-general"));
    assert!(win.shown("row-block-cookies"));
    assert!(win.shown("row-private-window"));
    assert!(!win.shown("row-on-start"));
    win.press("settings-section-about");
    assert!(!win.shown("settings-found"));
    assert!(win.shown("about-version"));
}

#[test]
fn a_switch_found_by_the_search_works_there() {
    let mut win = Win::shot("settings-found");
    win.press("switch-cookies");
    assert!(!win.shared(|s| s.settings.block_other_cookies));
}

#[test]
fn the_search_looks_at_captions_and_says_when_nothing_matches() {
    let mut win = Win::shot("settings");
    win.press("settings-search");
    win.type_text("history and bookmarks");
    assert!(win.shown("row-matches"));
    let mut win = Win::shot("settings");
    win.press("settings-search");
    win.type_text("tomato");
    assert!(win.shown("settings-nothing-found"));
    win.press("settings-clear-search");
    assert!(win.shown("row-on-start"));
}

#[test]
fn the_rows_of_an_account_are_found_only_when_signed_in() {
    let mut win = Win::shot("settings");
    win.press("settings-search");
    win.type_text("computers");
    assert!(win.shown("settings-nothing-found"));
    let mut win = Win::shot("settings-synced");
    win.press("settings-search");
    win.type_text("computers");
    assert!(win.shown("row-sync-computers"));
    assert_eq!(field_text(&win), "");
}

#[test]
fn the_zoom_of_the_profile_is_where_the_new_tabs_of_a_window_start() {
    let mut profile = crate::demo::profile();
    profile.settings.zoom = 150;
    let mut win = Win::open(crate::launch::Launch {
        profile,
        dark: None,
        after: None,
        frozen: false,
    });
    win.keys(&main_key("t"));
    assert_eq!(win.read(|b| b.tabs.active().zoom), 150);
}
