//! The scenarios of the settings and of the sign-in to sync.

use super::own_pages::own;
use super::{Scenario, scenario, then};
use crate::demo;
use crate::launch::{Show, SyncShow};
use crate::model::own::OwnPage;
use crate::model::profile::Profile;
use crate::model::sections::Section;
use crate::model::settings::OnStart;
use crate::model::sync::{Account, DEMO_EMAIL};
use crate::model::updates::Updates;
use jiff::ToSpan;

pub(super) const ALL: [Scenario; 31] = [
    scenario("settings", general),
    scenario("settings-search", search),
    scenario("settings-blocking", blocking_settings),
    scenario("settings-tabs", tabs),
    scenario("settings-start-pages", start_pages),
    scenario("settings-privacy", privacy),
    then("settings-privacy-dialog", privacy, Show::ClearData),
    scenario("settings-sites", sites),
    then("settings-site", sites, Show::Site("docs.harbor.example")),
    then(
        "confirm-password",
        passwords,
        Show::ConfirmPassword("telescope-shop.example"),
    ),
    scenario("settings-import", import),
    then("settings-importing", import, Show::Importing),
    then("settings-imported", import, Show::Imported),
    scenario("settings-sync", sync),
    then("sync-email", sync, Show::Sync(SyncShow::Email)),
    then("sync-code", sync, Show::Sync(SyncShow::Code)),
    then("sync-code-wrong", sync, Show::Sync(SyncShow::WrongCode)),
    then("sync-passphrase", sync, Show::Sync(SyncShow::Passphrase)),
    then("sync-recovery", sync, Show::Sync(SyncShow::Recovery)),
    // unslop-allow: the name of the scenario is the stage brief's
    then("sync-unlock", sync, Show::Sync(SyncShow::Unlock)),
    scenario("settings-synced", synced),
    scenario("settings-sync-failed", sync_failed),
    scenario("settings-appearance", appearance),
    scenario("settings-about", about),
    scenario("update-found", update_found),
    scenario("update-loading", update_loading),
    scenario("update-ready", update_ready),
    scenario("update-failed", update_failed),
    then("settings-found", general, Show::Search("cookie")),
    scenario("settings-passwords", passwords_settings),
    scenario("settings-downloads", downloads_settings),
];

/// The settings open at `section`.
fn settings(section: Section) -> Profile {
    own(OwnPage::Settings(section))
}

fn general() -> Profile {
    settings(Section::General)
}

fn search() -> Profile {
    settings(Section::Search)
}

/// Two sites where she turned blocking off.
fn blocking_settings() -> Profile {
    let mut profile = settings(Section::Blocking);
    profile.blocking.set_off("night-sky.example", true);
    profile.blocking.set_off("old-forum.example", true);
    profile
}

fn privacy() -> Profile {
    settings(Section::Privacy)
}

fn tabs() -> Profile {
    settings(Section::Tabs)
}

/// The start opens two pages.
fn start_pages() -> Profile {
    let mut profile = general();
    profile.settings.on_start = OnStart::Pages;
    profile
}

fn sites() -> Profile {
    settings(Section::Sites)
}

fn passwords() -> Profile {
    own(OwnPage::Passwords)
}

fn import() -> Profile {
    settings(Section::Import)
}

fn sync() -> Profile {
    settings(Section::Sync)
}

/// Signed in, with the MacBook she synced two minutes ago.
fn synced() -> Profile {
    let mut profile = sync();
    let mut account = Account::join(DEMO_EMAIL, true, demo::NOW);
    account.synced = demo::NOW.checked_sub(2.minutes()).ok();
    profile.account = Some(account);
    profile
}

fn sync_failed() -> Profile {
    let mut profile = synced();
    if let Some(account) = &mut profile.account {
        account.failed = true;
    }
    profile
}

fn passwords_settings() -> Profile {
    settings(Section::Passwords)
}

fn downloads_settings() -> Profile {
    settings(Section::Downloads)
}

fn appearance() -> Profile {
    settings(Section::Appearance)
}

fn about() -> Profile {
    settings(Section::About)
}

fn updating(updates: Updates) -> Profile {
    let mut profile = about();
    profile.updates = updates;
    profile
}

/// She updates by hand.
fn update_found() -> Profile {
    let mut profile = updating(Updates::Found("0.2.0".into()));
    profile.settings.auto_update = false;
    profile
}

fn update_ready() -> Profile {
    updating(Updates::Ready("0.2.0".into()))
}

fn update_loading() -> Profile {
    updating(Updates::Loading("0.2.0".into(), 42))
}

fn update_failed() -> Profile {
    updating(Updates::Failed("no connection to GitHub".into()))
}
