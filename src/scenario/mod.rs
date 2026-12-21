//! Debug scenarios: `anticenter --scenario <name> --theme dark|light` opens
//! the window in a state that is hard to reach by hand, for the design review
//! and its screenshots. Release builds have none of this.

mod edge;
mod main_window;
mod other_windows;
mod own_pages;
mod popovers;
mod settings;

use crate::demo;
use crate::launch::{Launch, Show};
use crate::model::profile::Profile;
use anyhow::{Result, bail};

struct Scenario {
    name: &'static str,
    profile: fn() -> Profile,
    /// Done in the window once it is open.
    after: Option<Show>,
}

const fn scenario(name: &'static str, profile: fn() -> Profile) -> Scenario {
    Scenario {
        name,
        profile,
        after: None,
    }
}

const fn then(name: &'static str, profile: fn() -> Profile, show: Show) -> Scenario {
    Scenario {
        name,
        profile,
        after: Some(show),
    }
}

/// The scenarios by what they show.
const GROUPS: [&[Scenario]; 6] = [
    &edge::ALL,
    &main_window::ALL,
    &popovers::ALL,
    &own_pages::ALL,
    &settings::ALL,
    &other_windows::ALL,
];

fn all() -> impl Iterator<Item = &'static Scenario> {
    GROUPS.iter().flat_map(|group| group.iter())
}

pub fn names() -> impl Iterator<Item = &'static str> {
    all().map(|scenario| scenario.name)
}

/// The value of `flag`, if the arguments have it.
fn value_of<'a>(args: &'a [String], flag: &str) -> Result<Option<&'a str>> {
    let Some(at) = args.iter().position(|arg| arg == flag) else {
        return Ok(None);
    };
    match args.get(at + 1) {
        Some(value) => Ok(Some(value)),
        None => bail!("{flag} needs a value"),
    }
}

pub fn from_args(args: impl IntoIterator<Item = String>) -> Result<Launch> {
    let args: Vec<String> = args.into_iter().collect();
    let dark = match value_of(&args, "--theme")? {
        None => None,
        Some("dark") => Some(true),
        Some("light") => Some(false),
        Some(other) => bail!("no theme \"{other}\": dark or light"),
    };
    let chosen = match value_of(&args, "--scenario")? {
        None => None,
        Some(name) => match all().find(|scenario| scenario.name == name) {
            Some(scenario) => Some(scenario),
            None => bail!(
                "no scenario \"{name}\": {}",
                names().collect::<Vec<_>>().join(", ")
            ),
        },
    };
    Ok(match chosen {
        Some(scenario) => Launch {
            profile: (scenario.profile)(),
            dark,
            after: scenario.after,
            frozen: true,
        },
        None => Launch {
            profile: demo::profile(),
            dark,
            after: None,
            frozen: false,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::launch::SyncShow;
    use crate::model::own::OwnPage;
    use crate::model::page::{Page, Trouble};
    use crate::model::sections::Section;
    use crate::model::settings::SearchEngine;
    use crate::model::sync::DEMO_EMAIL;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|arg| arg.to_string()).collect()
    }

    #[test]
    fn without_flags_the_demo_opens_in_the_system_theme() {
        let launch = from_args(args(&[])).unwrap();
        assert_eq!(launch.profile.tabs.list().len(), 5);
        assert_eq!(launch.dark, None);
        assert_eq!(launch.after, None);
        assert!(!launch.frozen);
    }

    #[test]
    fn a_scenario_and_a_theme_are_read_from_the_flags() {
        let launch = from_args(args(&["--theme", "light", "--scenario", "typing"])).unwrap();
        assert_eq!(launch.dark, Some(false));
        assert_eq!(launch.after, Some(Show::Address("har")));
        assert!(launch.frozen);
        let launch = from_args(args(&["--scenario", "fresh", "--theme", "dark"])).unwrap();
        assert_eq!(launch.dark, Some(true));
        assert_eq!(launch.profile.tabs.list().len(), 1);
        assert!(launch.profile.history.is_empty());
    }

    #[test]
    fn a_wrong_name_is_refused_with_the_names_that_exist() {
        let Err(error) = from_args(args(&["--scenario", "nope"])) else {
            panic!("a scenario that does not exist was opened");
        };
        let message = error.to_string();
        for name in names() {
            assert!(message.contains(name), "{name}");
        }
        assert!(from_args(args(&["--theme", "sepia"])).is_err());
        assert!(from_args(args(&["--scenario"])).is_err());
    }

    #[test]
    fn every_scenario_builds_its_state() {
        let build = |name: &str| from_args(args(&["--scenario", name])).unwrap().profile;
        assert!(build("new-tab").tabs.active().address.is_none());
        let loading = build("loading");
        assert!(loading.tabs.active().is_loading());
        assert_eq!(loading.tabs.active_position(), 2);
        let many = build("many-tabs");
        assert_eq!(many.tabs.list().len(), 34);
        assert_eq!(many.tabs.active_position(), 27);
        for (name, trouble) in [
            ("not-found", Trouble::NotFound),
            ("offline", Trouble::Offline),
            ("not-encrypted", Trouble::NotEncrypted),
            ("certificate", Trouble::Certificate),
            ("dangerous", Trouble::Dangerous),
        ] {
            assert_eq!(
                build(name).tabs.active().page,
                Page::Trouble(trouble),
                "{name}"
            );
        }
        assert_eq!(build("no-picture").tabs.active().page, Page::NoPicture);
        assert_eq!(build("long-titles").tabs.list().len(), 8);
        assert_eq!(build("browsing").tabs.active_position(), 0);
    }

    #[test]
    fn a_scenario_freezes_the_downloads_and_the_plain_demo_does_not() {
        let shot = from_args(args(&["--scenario", "downloads-popover"])).unwrap();
        assert!(shot.frozen);
        assert_eq!(shot.after, Some(Show::Downloads));
        assert!(!from_args(args(&[])).unwrap().frozen);
    }

    #[test]
    fn the_scenarios_of_the_popovers_start_from_the_profile_they_need() {
        let build = |name: &str| from_args(args(&["--scenario", name])).unwrap();
        assert_eq!(build("star").profile.tabs.active_position(), 3);
        assert_eq!(build("blocking-none").profile.tabs.active_position(), 1);
        assert_eq!(build("site-info-unsafe").profile.tabs.active_position(), 4);
        assert!(build("downloads-empty").profile.downloads.list().is_empty());
        assert!(
            build("blocking-off")
                .profile
                .blocking
                .is_off("night-sky.example")
        );
        assert_eq!(build("zoom").profile.tabs.active().zoom, 125);
        assert_eq!(build("find").after, Some(Show::Find("elnath")));
        assert_eq!(build("menu").after, Some(Show::Menu));
    }

    #[test]
    fn the_scenarios_of_the_settings_start_from_the_profile_they_need() {
        let build = |name: &str| from_args(args(&["--scenario", name])).unwrap();
        for (name, section) in [
            ("settings", Section::General),
            ("settings-search", Section::Search),
            ("settings-blocking", Section::Blocking),
            ("settings-privacy-dialog", Section::Privacy),
            ("settings-import", Section::Import),
            ("sync-code", Section::Sync),
            ("settings-synced", Section::Sync),
            ("settings-appearance", Section::Appearance),
            ("settings-about", Section::About),
        ] {
            assert_eq!(
                build(name).profile.tabs.active().own_page(),
                Some(OwnPage::Settings(section)),
                "{name}"
            );
        }
        assert_eq!(build("settings-found").after, Some(Show::Search("cookie")));
        assert_eq!(
            build("sync-recovery").after,
            Some(Show::Sync(SyncShow::Recovery))
        );
        assert_eq!(build("settings-importing").after, Some(Show::Importing));
        assert_eq!(
            build("settings-blocking")
                .profile
                .blocking
                .off_hosts()
                .len(),
            2
        );
        let synced = build("settings-synced").profile.account.unwrap();
        assert_eq!(synced.email, DEMO_EMAIL);
        assert_eq!(synced.computers.len(), 2);
        assert!(!synced.failed);
        assert!(
            build("settings-sync-failed")
                .profile
                .account
                .unwrap()
                .failed
        );
        assert!(build("settings-sync").profile.account.is_none());
    }

    #[test]
    fn the_edge_scenarios_start_from_the_profile_they_need() {
        let build = |name: &str| from_args(args(&["--scenario", name])).unwrap();
        let edge = build("edge-tabs").profile.tabs;
        let titles: Vec<usize> = edge.list().iter().map(|tab| tab.title.len()).collect();
        assert!(titles.contains(&300));
        assert!(titles.contains(&0));
        assert_eq!(edge.active().address.as_deref().map(str::len), Some(600));
        assert_eq!(build("two-tabs").profile.tabs.list().len(), 2);
        let site = build("names-site-info");
        assert_eq!(site.after, Some(Show::SiteInfo));
        let address = site.profile.tabs.active().address.clone().unwrap();
        assert!(address.contains(edge::LONG_HOST));
        assert!(edge::LONG_HOST.len() >= 60);
        assert_eq!(
            build("history-5000").profile.history.entries().count(),
            5000
        );
        assert_eq!(
            build("history-5000-search").after,
            Some(Show::Search("thread 4"))
        );
        let marks = build("names-bookmarks").profile.bookmarks;
        assert!(
            marks
                .folders()
                .iter()
                .any(|folder| folder.name.len() >= 60 && folder.entries.len() == 1)
        );
        let passwords = build("names-passwords").profile.passwords;
        assert!(!passwords.logins(edge::LONG_HOST).is_empty());
        assert!(
            build("names-history")
                .profile
                .history
                .entries()
                .any(|entry| entry.address.contains(edge::LONG_HOST))
        );
    }
    #[test]
    fn the_scenarios_of_the_windows_of_their_own_start_from_the_profile_they_need() {
        let build = |name: &str| from_args(args(&["--scenario", name])).unwrap();
        for name in ["first-launch", "first-launch-chosen", "first-launch-import"] {
            assert_eq!(build(name).profile.settings.engine, None, "{name}");
        }
        assert!(build("first-launch").profile.browsers.is_empty());
        assert_eq!(build("first-launch-import").profile.browsers.len(), 4);
        assert_eq!(build("first-launch-import").after, Some(Show::FirstImport));
        assert_eq!(
            build("first-launch-chosen").after,
            Some(Show::FirstChosen(SearchEngine::BraveSearch))
        );
        assert_eq!(
            build("fresh").profile.settings.engine,
            Some(SearchEngine::DuckDuckGo),
            "a fresh profile is one after the first launch"
        );
        assert_eq!(build("bookmarks").after, Some(Show::Bookmarks));
        assert_eq!(
            build("bookmarks-search").after,
            Some(Show::BookmarksSearch("notes"))
        );
        assert_eq!(build("bookmarks-edit").after, Some(Show::BookmarksEdit));
        assert_eq!(build("bookmarks-undo").after, Some(Show::BookmarksUndo));
        assert_eq!(
            build("bookmarks-empty-folder").after,
            Some(Show::BookmarksEmptyFolder)
        );
        assert_eq!(build("private").after, Some(Show::Private));
        assert_eq!(build("two-windows").after, Some(Show::PrivateDownload));
        assert_eq!(build("wide-column").after, Some(Show::Column(340)));
        assert_eq!(build("folded-column").after, Some(Show::FoldColumn));
        assert_eq!(build("tab-menu").after, Some(Show::TabMenu));
        assert_eq!(build("closed-tabs").after, Some(Show::ClosedTabs));
        assert_eq!(build("page-size").after, Some(Show::PageSize));
        assert_eq!(build("link").after, Some(Show::Link));
        assert_eq!(build("group-editor").after, Some(Show::GroupEditor));
        let groups = build("groups").profile.tabs;
        let names: Vec<&str> = groups.groups().map(|group| &*group.name).collect();
        assert_eq!(names, ["Sky", "Work"]);
        assert_eq!(
            groups.rows().len(),
            5,
            "the tabs of the folded one are not seen"
        );
        assert_eq!(build("bookmarks").profile.bookmarks.total(), 31);
    }
}
