//! The scenarios of the pages of the browser: history, downloads, passwords.

use super::{Scenario, scenario, then};
use crate::demo;
use crate::launch::Show;
use crate::model::downloads::Downloads;
use crate::model::history::History;
use crate::model::own::OwnPage;
use crate::model::passwords::Passwords;
use crate::model::profile::Profile;

/// The login the scenarios of the passwords page look at.
const TELESCOPE_SHOP: &str = "telescope-shop.example";

pub(super) const ALL: [Scenario; 13] = [
    scenario("history", history),
    then("history-search", history, Show::Search("astro")),
    then("history-nothing-found", history, Show::Search("tomato")),
    then("history-clear", history, Show::ClearHistory),
    scenario("history-empty", history_empty),
    scenario("downloads", downloads),
    scenario("downloads-page-empty", downloads_empty),
    scenario("passwords", passwords),
    then("passwords-shown", passwords, Show::Reveal(TELESCOPE_SHOP)),
    then(
        "passwords-edit",
        passwords,
        Show::EditPassword(TELESCOPE_SHOP),
    ),
    then(
        "passwords-delete",
        passwords,
        Show::DeletePassword(TELESCOPE_SHOP),
    ),
    then("passwords-search", passwords, Show::Search("harbor")),
    scenario("passwords-empty", passwords_empty),
];

/// The demo with `page` open in a tab of its own.
pub(super) fn own(page: OwnPage) -> Profile {
    let mut profile = demo::profile();
    profile.tabs.open(Some(page.address()));
    profile
}

fn history() -> Profile {
    own(OwnPage::History)
}

fn history_empty() -> Profile {
    let mut profile = history();
    profile.history = History::default();
    profile
}

fn downloads() -> Profile {
    own(OwnPage::Downloads)
}

fn downloads_empty() -> Profile {
    let mut profile = downloads();
    profile.downloads = Downloads::default();
    profile
}

fn passwords() -> Profile {
    own(OwnPage::Passwords)
}

fn passwords_empty() -> Profile {
    let mut profile = passwords();
    profile.passwords = Passwords::default();
    profile
}
