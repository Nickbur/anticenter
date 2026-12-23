//! What the first window starts from.

use crate::model::profile::Profile;
use crate::model::settings::SearchEngine;
use anyhow::Result;

/// How far into the sign-in to sync a scenario goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyncShow {
    Email,
    Code,
    WrongCode,
    /// The first computer of an account sets its passphrase.
    Passphrase,
    Recovery,
    /// A further computer enters its passphrase.
    Unlock,
}

/// What the window shows once it is open, as if the user had done it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Show {
    /// Text typed into the address field.
    Address(&'static str),
    SiteInfo,
    Blocking,
    Downloads,
    Menu,
    /// A command of the menu bar that came while no browser window was open.
    Run(crate::ui::Command),
    /// The tabs closed in the last 24 hours.
    ClosedTabs,
    /// What the page weighs.
    PageSize,
    /// The rules of a site, in the settings.
    Site(&'static str),
    /// The question before the password of a site is shown.
    ConfirmPassword(&'static str),
    /// The question before the window closes.
    CloseWindow,
    /// The pointer over the second link of the page.
    Link,
    /// The star was pressed on the page.
    Star,
    /// The right button held over the page draws a gesture (AC43).
    Gesture,
    /// Text typed into the find bar.
    Find(&'static str),
    /// Text typed into the search field of the page in front.
    Search(&'static str),
    /// The dialog of "Clear history".
    ClearHistory,
    /// The password of a site, shown. The sites below are hosts.
    Reveal(&'static str),
    EditPassword(&'static str),
    DeletePassword(&'static str),
    /// The dialog "Clear browsing data".
    ClearData,
    /// An import of the first browser, partway through.
    Importing,
    /// An import that has ended.
    Imported,
    Sync(SyncShow),
    /// The window of the bookmarks opens over the window.
    Bookmarks,
    /// The same, with text typed into its search field.
    BookmarksSearch(&'static str),
    /// The same, at the folder that has no bookmarks.
    BookmarksEmptyFolder,
    /// The same, with the first bookmark being edited.
    BookmarksEdit,
    /// The same, with the first bookmark of the second folder just removed.
    BookmarksUndo,
    /// A private window opens beside it.
    Private,
    /// The same, with a file saved from it and the downloads open.
    PrivateDownload,
    /// The first launch with this engine chosen.
    FirstChosen(SearchEngine),
    /// The first launch at its second step.
    FirstImport,
    /// The tab column dragged to this width.
    Column(u16),
    /// Folds the tab column, or opens it over the page of a narrow window.
    FoldColumn,
    /// The menu of the active tab.
    TabMenu,
    /// The editor of the first group.
    GroupEditor,
}

pub struct Launch {
    pub profile: Profile,
    /// Overrides the system's theme: `Some(true)` is dark.
    pub dark: Option<bool>,
    pub after: Option<Show>,
    /// The clock of the downloads stands still, so that a picture of the
    /// window does not change while it is taken.
    pub frozen: bool,
}

impl Launch {
    /// Release builds start with an empty profile, debug builds with the demo
    /// of Olena Marchuk, unless a scenario (see `scenario`) asks for another.
    pub fn from_args(args: impl IntoIterator<Item = String>) -> Result<Launch> {
        #[cfg(debug_assertions)]
        return crate::scenario::from_args(args);
        #[cfg(not(debug_assertions))]
        {
            let _ = args;
            Ok(Launch {
                profile: Profile::empty(),
                dark: None,
                after: None,
                frozen: false,
            })
        }
    }
}
