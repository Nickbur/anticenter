//! The scenarios of the windows of their own: bookmarks, a private window,
//! the first launch.

use super::{Scenario, scenario, then};
use crate::demo;
use crate::launch::Show;
use crate::model::profile::Profile;
use crate::model::settings::SearchEngine;

pub(super) const ALL: [Scenario; 10] = [
    then("bookmarks", demo::profile, Show::Bookmarks),
    then(
        "bookmarks-search",
        demo::profile,
        Show::BookmarksSearch("notes"),
    ),
    then(
        "bookmarks-empty-folder",
        demo::profile,
        Show::BookmarksEmptyFolder,
    ),
    then("bookmarks-edit", demo::profile, Show::BookmarksEdit),
    then("bookmarks-undo", demo::profile, Show::BookmarksUndo),
    then("private", demo::profile, Show::Private),
    then("two-windows", demo::profile, Show::PrivateDownload),
    scenario("first-launch", Profile::empty),
    then(
        "first-launch-chosen",
        Profile::empty,
        Show::FirstChosen(SearchEngine::BraveSearch),
    ),
    then(
        "first-launch-import",
        first_launch_import,
        Show::FirstImport,
    ),
];

/// The first launch of a computer that has other browsers on it.
fn first_launch_import() -> Profile {
    let mut profile = Profile::empty();
    profile.browsers = demo::browsers();
    profile
}
