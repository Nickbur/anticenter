//! The scenarios of the main window: pages, tabs, trouble, zoom.

use super::{Scenario, scenario, then};
use crate::demo;
use crate::launch::Show;
use crate::model::page::{Page, Trouble};
use crate::model::profile::Profile;
use crate::model::settings::SearchEngine;
use crate::model::site::Permission;
use crate::model::tabs::groups::GroupColour;
use crate::ui::Command;

pub(super) const ALL: [Scenario; 26] = [
    scenario("browsing", demo::profile),
    scenario("new-tab", new_tab),
    then("typing", demo::profile, Show::Address("har")),
    scenario("loading", loading),
    scenario("no-picture", no_picture),
    scenario("not-found", not_found),
    scenario("offline", offline),
    scenario("not-encrypted", not_encrypted),
    scenario("certificate", certificate),
    scenario("dangerous", dangerous),
    scenario("asks", asks),
    then("suggestions", suggestions, Show::Address("har")),
    then("close-window", demo::profile, Show::CloseWindow),
    scenario("long-titles", long_titles),
    scenario("many-tabs", many_tabs),
    scenario("fresh", fresh),
    scenario("zoom", zoomed),
    then("wide-column", demo::profile, Show::Column(340)),
    then("folded-column", demo::profile, Show::FoldColumn),
    scenario("groups", grouped),
    then("groups-folded-column", grouped, Show::FoldColumn),
    then("tab-menu", grouped, Show::TabMenu),
    then("group-editor", grouped, Show::GroupEditor),
    scenario("sound", sound),
    then("gesture", demo::profile, Show::Gesture),
    then("report", demo::profile, Show::Run(Command::ReportPage)),
];

/// A tab whose page plays sound and one that was silenced (AC48).
fn sound() -> Profile {
    let mut profile = demo::profile();
    let ids: Vec<u64> = profile.tabs.list().iter().map(|tab| tab.id).collect();
    for (id, muted) in [(ids[0], false), (ids[4], true)] {
        if let Some(tab) = profile.tabs.get_mut(id) {
            tab.audible = true;
            tab.muted = muted;
        }
    }
    profile
}

/// What a release build shows once the first launch is over: nothing
/// remembered, an engine chosen.
fn fresh() -> Profile {
    let mut profile = Profile::empty();
    profile.settings.engine = Some(SearchEngine::DuckDuckGo);
    profile
}

/// The first page at 125%.
fn zoomed() -> Profile {
    let mut profile = demo::profile();
    for _ in 0..2 {
        profile.tabs.active_mut().zoom_in();
    }
    profile
}

fn new_tab() -> Profile {
    let mut profile = demo::profile();
    profile.tabs.open(None);
    profile
}

/// The third tab, which never arrives.
fn loading() -> Profile {
    let mut profile = demo::profile();
    profile.tabs.activate_number(3);
    profile.tabs.active_mut().begin_load(Page::NoPicture);
    profile
}

fn no_picture() -> Profile {
    let mut profile = demo::profile();
    profile.tabs.activate_number(4);
    profile
}

pub(super) fn not_encrypted() -> Profile {
    let mut profile = demo::profile();
    profile.tabs.activate_number(5);
    profile
}

fn in_new_tab(address: &str, trouble: Trouble) -> Profile {
    let mut profile = demo::profile();
    demo::add_tab(
        &mut profile.tabs,
        crate::model::tabs::host(address),
        address,
        Page::Trouble(trouble),
    );
    profile
}

fn not_found() -> Profile {
    in_new_tab(demo::NOT_FOUND, Trouble::NotFound)
}

fn offline() -> Profile {
    in_new_tab(demo::OFFLINE, Trouble::Offline)
}

fn certificate() -> Profile {
    in_new_tab(demo::CERTIFICATE, Trouble::Certificate)
}

fn dangerous() -> Profile {
    in_new_tab(demo::DANGEROUS, Trouble::Dangerous)
}

/// The first tab went to a page that asks for the location.
fn asks() -> Profile {
    let mut profile = demo::profile();
    let tab = profile.tabs.active_mut();
    tab.go("https://docs.harbor.example/tides");
    tab.asks = Some(Permission::Location);
    profile
}

/// The engine may suggest while she types.
fn suggestions() -> Profile {
    let mut profile = demo::profile();
    profile.settings.suggestions = true;
    profile
}

fn long_titles() -> Profile {
    let mut profile = demo::profile();
    for (title, address) in [
        (
            "Collimating a Newtonian telescope with a laser, a cap or by eye: which one to trust",
            "https://astro-club.example/forum/collimation",
        ),
        (
            "Kitchen notes: the whole sourdough week, from the first flour to the second loaf",
            "https://kitchen-notes.example/sourdough-week",
        ),
        (
            "Timetable of every train from Kyiv to Lviv, with the stops in between and the change at Kovel",
            "https://trains.example/kyiv-lviv",
        ),
    ] {
        demo::add_tab(&mut profile.tabs, title, address, Page::NoPicture);
    }
    // The long title of the balcony page stands in the active row.
    profile.tabs.activate_number(4);
    profile
}

/// The demo's five tabs with the two about the sky in one group and the two
/// about work in another, which is folded.
fn grouped() -> Profile {
    let mut profile = demo::profile();
    let tabs = &mut profile.tabs;
    let ids: Vec<u64> = tabs.list().iter().map(|tab| tab.id).collect();
    for (name, colour, members, folded) in [
        ("Sky", GroupColour::Yellow, [ids[0], ids[4]], false),
        ("Work", GroupColour::Teal, [ids[1], ids[2]], true),
    ] {
        let id = tabs.group_alone(members[0]).expect("a tab of the demo");
        tabs.join_group(members[1], id);
        let group = tabs.group_mut(id).expect("the group was just made");
        group.name = name.into();
        group.colour = colour;
        group.folded = folded;
    }
    profile
}

/// 34 tabs: the demo's five and 29 more from her history, with the 28th shown.
fn many_tabs() -> Profile {
    let mut profile = demo::profile();
    for entry in demo::history_entries().iter().cycle().take(29) {
        demo::add_tab(
            &mut profile.tabs,
            &entry.title,
            &entry.address,
            Page::NoPicture,
        );
    }
    profile.tabs.activate_number(28);
    profile
}
