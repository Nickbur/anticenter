//! What the menu and the keys can ask the window to do.

use super::Browser;
use super::dialog::Dialog;
use super::frame;
use super::over::Over;
use super::windows::{self, Kind};
use crate::model::own::OwnPage;
use crate::model::sections::Section;
use crate::model::tabs::Tab;
use gpui_kit::{Action, Context, Window};

/// A command of the menu or a key. The menu and the keys both end in
/// `Browser::run`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    NewTab,
    NewWindow,
    NewPrivateWindow,
    /// The tab closed last comes back.
    ReopenTab,
    History,
    Bookmarks,
    Downloads,
    Passwords,
    Find,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    Print,
    Settings,
    About,
    /// To the version that is out.
    Update,
    Quit,
    /// The star: bookmark the page and edit the bookmark.
    Bookmark,
    /// The page looks wrong: a new issue on GitHub, sent by the person (AC47).
    ReportPage,
}

#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = anticenter, no_json)]
pub struct Run(pub Command);

/// The key that does on this system what Ctrl does on Windows.
pub const MAIN: &str = if cfg!(target_os = "macos") {
    "Cmd"
} else {
    "Ctrl"
};

/// The key that does on this system what Ctrl does on Windows, in a keystroke.
#[cfg(target_os = "macos")]
macro_rules! main {
    ($($key:literal),+) => {
        concat!("cmd-", $($key),+)
    };
}
#[cfg(not(target_os = "macos"))]
macro_rules! main {
    ($($key:literal),+) => {
        concat!("ctrl-", $($key),+)
    };
}
pub(super) use main;

/// A key with the main modifier.
pub struct Chord {
    pub shift: bool,
    /// The key as the keyboard names it: a letter, or a sign such as ",".
    pub key: &'static str,
    /// The same as a keystroke of the key bindings: "ctrl-shift-n".
    pub keystroke: &'static str,
}

macro_rules! plain {
    ($key:literal) => {
        Some(Chord {
            shift: false,
            key: $key,
            keystroke: main!($key),
        })
    };
}

macro_rules! with_shift {
    ($key:literal) => {
        Some(Chord {
            shift: true,
            key: $key,
            keystroke: main!("shift-", $key),
        })
    };
}

impl Chord {
    /// "Ctrl+Shift+N".
    pub fn text(&self) -> String {
        let shift = if self.shift { "Shift+" } else { "" };
        format!("{MAIN}+{shift}{}", self.key.to_uppercase())
    }
}

impl Command {
    pub fn label(self) -> &'static str {
        match self {
            Command::NewTab => "New tab",
            Command::NewWindow => "New window",
            Command::NewPrivateWindow => "New private window",
            Command::ReopenTab => "Reopen closed tab",
            Command::History => "History",
            Command::Bookmarks => "Bookmarks",
            Command::Downloads => "Downloads",
            Command::Passwords => "Passwords",
            Command::Find => "Find in page",
            Command::ZoomIn => "Zoom in",
            Command::ZoomOut => "Zoom out",
            Command::ZoomReset => "Reset zoom",
            Command::Print => "Print",
            Command::Settings => "Settings",
            Command::About => "About Anticenter",
            Command::Update => "Update Anticenter",
            Command::Quit => "Quit",
            Command::Bookmark => "Bookmark this page",
            Command::ReportPage => "Report a broken page",
        }
    }

    /// The name tests and selectors know the command by.
    pub fn id(self) -> &'static str {
        match self {
            Command::NewTab => "new-tab",
            Command::NewWindow => "new-window",
            Command::NewPrivateWindow => "new-private-window",
            Command::ReopenTab => "reopen-tab",
            Command::History => "history",
            Command::Bookmarks => "bookmarks",
            Command::Downloads => "downloads",
            Command::Passwords => "passwords",
            Command::Find => "find",
            Command::ZoomIn => "zoom-in",
            Command::ZoomOut => "zoom-out",
            Command::ZoomReset => "zoom-reset",
            Command::Print => "print",
            Command::Settings => "settings",
            Command::About => "about",
            Command::Update => "update",
            Command::Quit => "quit",
            Command::Bookmark => "bookmark",
            Command::ReportPage => "report-page",
        }
    }

    /// The zoom keys have several keystrokes and are bound in `keys`.
    pub fn chord(self) -> Option<Chord> {
        match self {
            Command::NewTab => plain!("t"),
            Command::NewWindow => plain!("n"),
            Command::NewPrivateWindow => with_shift!("n"),
            Command::ReopenTab => with_shift!("t"),
            // Cmd+H hides an app on macOS; Safari and Chrome keep the history
            // on Cmd+Y there.
            Command::History => {
                if cfg!(target_os = "macos") {
                    plain!("y")
                } else {
                    plain!("h")
                }
            }
            Command::Bookmarks => with_shift!("o"),
            Command::Downloads => plain!("j"),
            Command::Find => plain!("f"),
            Command::Print => plain!("p"),
            Command::Settings => plain!(","),
            Command::Bookmark => plain!("d"),
            Command::Passwords
            | Command::ZoomIn
            | Command::ZoomOut
            | Command::ZoomReset
            | Command::About
            | Command::Update
            | Command::Quit
            | Command::ReportPage => None,
        }
    }

    /// The tooltip of a button for this command: "Bookmark this page (Ctrl+D)".
    pub fn hint(self) -> String {
        match self.chord() {
            Some(chord) => format!("{} ({})", self.label(), chord.text()),
            None => self.label().to_string(),
        }
    }

    /// The commands that change the zoom: a menu that shows the zoom stays open.
    pub fn is_zoom(self) -> bool {
        matches!(
            self,
            Command::ZoomIn | Command::ZoomOut | Command::ZoomReset
        )
    }
}

impl Browser {
    /// Does what a command of the menu or a key asks.
    pub(super) fn run(&mut self, command: Command, window: &mut Window, cx: &mut Context<Self>) {
        // A question over the window is answered first.
        if self.dialog.is_some() {
            return;
        }
        if command == Command::Bookmark && self.is_open(Over::Star) {
            self.close_over(window, cx);
            return;
        }
        if !command.is_zoom() {
            self.close_over(window, cx);
        }
        match command {
            Command::NewTab => self.open_tab(window, cx),
            Command::ReopenTab => self.reopen_tab(None, window, cx),
            Command::NewWindow => windows::open_another(Kind::Usual, None, cx),
            Command::Find => self.open_find(window, cx),
            Command::ZoomIn => self.zoom(Tab::zoom_in, cx),
            Command::ZoomOut => self.zoom(Tab::zoom_out, cx),
            Command::ZoomReset => self.zoom(Tab::zoom_reset, cx),
            Command::Bookmark => self.bookmark_page(window, cx),
            Command::History => self.open_own(OwnPage::History, window, cx),
            Command::Downloads => self.open_own(OwnPage::Downloads, window, cx),
            Command::Passwords => self.open_own(OwnPage::Passwords, window, cx),
            Command::Settings => self.open_settings(None, window, cx),
            Command::About | Command::Update => {
                self.open_settings(Some(Section::About), window, cx);
            }
            Command::Quit => {
                // The place of the windows is written before the program ends.
                frame::write(cx);
                cx.quit();
            }
            Command::NewPrivateWindow => windows::open_another(Kind::Private, None, cx),
            Command::Bookmarks => windows::open_bookmarks(cx, |_, _, _| {}),
            Command::Print => self.show_dialog(Dialog::Print, window, cx),
            Command::ReportPage => self.show_dialog(Dialog::Report, window, cx),
        }
    }

    /// Changes the zoom of the page in the active tab; a tab with no page
    /// has none.
    fn zoom(&mut self, change: fn(&mut Tab), cx: &mut Context<Self>) {
        let tab = self.tabs.active_mut();
        if tab.site_address().is_some() {
            change(tab);
            self.keep_zoom(cx);
        }
    }

    /// The zoom of the page in front is the zoom of its site from now on. A
    /// private window keeps it only for its tab.
    pub(super) fn keep_zoom(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        if self.private {
            return;
        }
        let zoom = self.tabs.active().zoom;
        if let Some(site) = self.active_host().map(String::from) {
            self.set_site_zoom(&site, zoom, cx);
        }
    }

    pub(super) fn set_site_zoom(&mut self, site: &str, zoom: u16, cx: &mut Context<Self>) {
        self.tabs.zoom_site(site, zoom);
        self.edit(cx, |store| {
            let own = (zoom != store.settings.zoom).then_some(zoom);
            store.sites.set_zoom(site, own);
        });
    }
}

/// "Reload (Ctrl+R)": the tooltip of a key that is not a command.
pub fn key_hint(label: &str, key: &str) -> String {
    format!("{label} ({MAIN}+{key})")
}

/// Every command with a key of its own.
pub const WITH_KEYS: [Command; 11] = [
    Command::NewTab,
    Command::NewWindow,
    Command::NewPrivateWindow,
    Command::ReopenTab,
    Command::History,
    Command::Bookmarks,
    Command::Downloads,
    Command::Find,
    Command::Print,
    Command::Settings,
    Command::Bookmark,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hint_names_the_command_and_its_key() {
        let main = MAIN;
        assert_eq!(
            Command::Bookmark.hint(),
            format!("Bookmark this page ({main}+D)")
        );
        assert_eq!(
            Command::NewPrivateWindow.hint(),
            format!("New private window ({main}+Shift+N)")
        );
        assert_eq!(Command::Settings.hint(), format!("Settings ({main}+,)"));
        let history = if cfg!(target_os = "macos") { "Y" } else { "H" };
        assert_eq!(
            Command::History.hint(),
            format!("History ({main}+{history})")
        );
        assert_eq!(Command::About.hint(), "About Anticenter");
        assert_eq!(key_hint("Reload", "R"), format!("Reload ({main}+R)"));
    }

    #[test]
    fn a_keystroke_is_written_the_way_the_bindings_read_it() {
        let chord = Command::NewPrivateWindow.chord().unwrap();
        let expected = if cfg!(target_os = "macos") {
            "cmd-shift-n"
        } else {
            "ctrl-shift-n"
        };
        assert_eq!(chord.keystroke, expected);
    }

    #[test]
    fn every_command_with_a_key_is_listed_once_and_others_have_none() {
        let with_key: Vec<Command> = [
            Command::NewTab,
            Command::NewWindow,
            Command::NewPrivateWindow,
            Command::ReopenTab,
            Command::History,
            Command::Bookmarks,
            Command::Downloads,
            Command::Passwords,
            Command::Find,
            Command::ZoomIn,
            Command::ZoomOut,
            Command::ZoomReset,
            Command::Print,
            Command::Settings,
            Command::About,
            Command::Update,
            Command::Quit,
            Command::Bookmark,
            Command::ReportPage,
        ]
        .into_iter()
        .filter(|command| command.chord().is_some())
        .collect();
        assert_eq!(with_key, WITH_KEYS);
        let ids: std::collections::HashSet<_> = WITH_KEYS.iter().map(|c| c.id()).collect();
        assert_eq!(ids.len(), WITH_KEYS.len());
    }

    #[test]
    fn only_the_zoom_commands_keep_the_menu_open() {
        assert!(Command::ZoomIn.is_zoom());
        assert!(Command::ZoomReset.is_zoom());
        assert!(!Command::Find.is_zoom());
    }
}
