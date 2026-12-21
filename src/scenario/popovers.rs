//! The scenarios of what opens over the page: popovers, the menu, the find bar.

use super::main_window::not_encrypted;
use super::{Scenario, then};
use crate::demo;
use crate::launch::Show;
use crate::model::closed::ClosedTabs;
use crate::model::downloads::Downloads;
use crate::model::profile::Profile;

pub(super) const ALL: [Scenario; 15] = [
    then("site-info", demo::profile, Show::SiteInfo),
    then("site-info-unsafe", not_encrypted, Show::SiteInfo),
    then("blocking", demo::profile, Show::Blocking),
    then("blocking-off", blocking_off, Show::Blocking),
    then("blocking-none", no_blocking, Show::Blocking),
    then("downloads-popover", demo::profile, Show::Downloads),
    then("downloads-empty", no_downloads, Show::Downloads),
    then("closed-tabs", demo::profile, Show::ClosedTabs),
    then("closed-tabs-empty", nothing_closed, Show::ClosedTabs),
    then("page-size", demo::profile, Show::PageSize),
    then("link", demo::profile, Show::Link),
    then("menu", demo::profile, Show::Menu),
    then("star", balcony, Show::Star),
    then("find", demo::profile, Show::Find("elnath")),
    then("find-none", demo::profile, Show::Find("comet")),
];

fn nothing_closed() -> Profile {
    let mut profile = demo::profile();
    profile.closed = ClosedTabs::default();
    profile
}

/// The shield of the first page switched off.
fn blocking_off() -> Profile {
    let mut profile = demo::profile();
    profile.blocking.set_off("night-sky.example", true);
    profile
}

/// The second tab, whose page had nothing to block.
fn no_blocking() -> Profile {
    let mut profile = demo::profile();
    profile.tabs.activate_number(2);
    profile
}

fn no_downloads() -> Profile {
    let mut profile = demo::profile();
    profile.downloads = Downloads::default();
    profile
}

/// The balcony page, which is not bookmarked.
fn balcony() -> Profile {
    let mut profile = demo::profile();
    profile.tabs.activate_number(4);
    profile
}
