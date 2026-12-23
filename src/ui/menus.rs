//! The menu bar of macOS (AC42). There every command lives in the system's
//! menu bar, and the window has no menu button: the buttons of the window take
//! its top left corner. On Windows the commands stay behind the button at the
//! top left of the window (`over/menu.rs`).

use super::command::{Command, Run};
use super::keys::{CloseTab, GoBack, GoForward, Reload};
use super::store::Store;
use super::windows;
use gpui_kit::component::input::{Copy, Cut, Paste, Redo, SelectAll, Undo};
use gpui_kit::{App, Entity, Global, KeyBinding, Menu, MenuItem, OsAction};

gpui_kit::actions!(
    anticenter,
    [
        HideApp,
        HideOtherApps,
        ShowAllApps,
        MinimizeWindow,
        ZoomWindow
    ]
);

/// Present while the commands live in the menu bar of the system.
struct MenuBar {
    /// "Update Anticenter" stands in the menu: a newer version waits.
    update: bool,
}

impl Global for MenuBar {}

/// The commands live in the menu bar, so the window shows no menu button.
pub(super) fn has_menu_bar(cx: &App) -> bool {
    cx.has_global::<MenuBar>()
}

/// Puts the commands into the menu bar of macOS, before the first window
/// opens.
pub fn install(cx: &mut App) {
    cx.set_global(MenuBar { update: false });
    cx.on_action(|_: &HideApp, cx| cx.hide());
    cx.on_action(|_: &HideOtherApps, cx| cx.hide_other_apps());
    cx.on_action(|_: &ShowAllApps, cx| cx.unhide_other_apps());
    cx.on_action(|_: &MinimizeWindow, cx| {
        in_front(cx, |window| window.minimize_window());
    });
    cx.on_action(|_: &ZoomWindow, cx| in_front(cx, |window| window.zoom_window()));
    // A browser window takes the commands that reach it; what comes while
    // another window is in front, such as the bookmarks, goes on to here.
    cx.on_action(|Run(command): &Run, cx| windows::run_elsewhere(*command, cx));
    cx.bind_keys([
        KeyBinding::new("cmd-h", HideApp, None),
        KeyBinding::new("cmd-alt-h", HideOtherApps, None),
        KeyBinding::new("cmd-m", MinimizeWindow, None),
        KeyBinding::new("cmd-q", Run(Command::Quit), None),
    ]);
    cx.set_menus(menus(false));
}

/// "Update Anticenter" comes into the menu while a newer version waits and
/// leaves it when the version is gone.
pub(super) fn follow_updates(store: &Entity<Store>, cx: &mut App) {
    if !has_menu_bar(cx) {
        return;
    }
    cx.observe(store, |store, cx| {
        let update = store.read(cx).updates.waiting().is_some();
        let bar = cx.global_mut::<MenuBar>();
        if bar.update != update {
            bar.update = update;
            cx.set_menus(menus(update));
        }
    })
    .detach();
}

/// Does `act` to the window in front, whichever it is. A command of the menu
/// bar comes while that window is being updated, and a window cannot be
/// reached from inside its own update: so it waits for the update to end.
pub(super) fn in_front(cx: &mut App, act: impl FnOnce(&mut gpui_kit::Window) + 'static) {
    if let Some(handle) = cx.active_window() {
        cx.defer(move |cx| {
            handle.update(cx, |_, window, _| act(window)).ok();
        });
    }
}

fn run(name: &'static str, command: Command) -> MenuItem {
    MenuItem::action(name, Run(command))
}

fn command(command: Command) -> MenuItem {
    run(command.label(), command)
}

/// The menus, in the order of the bar. The names are the commands' own where
/// the menu adds nothing to them.
fn menus(update: bool) -> Vec<Menu> {
    let mut app = vec![command(Command::About)];
    if update {
        app.push(command(Command::Update));
    }
    app.extend([
        MenuItem::separator(),
        run("Settings...", Command::Settings),
        MenuItem::separator(),
        MenuItem::action("Hide Anticenter", HideApp),
        MenuItem::action("Hide others", HideOtherApps),
        MenuItem::action("Show all", ShowAllApps),
        MenuItem::separator(),
        run("Quit Anticenter", Command::Quit),
    ]);
    vec![
        Menu::new("Anticenter").items(app),
        Menu::new("File").items([
            command(Command::NewTab),
            command(Command::NewWindow),
            command(Command::NewPrivateWindow),
            MenuItem::separator(),
            MenuItem::action("Close tab", CloseTab),
            MenuItem::separator(),
            run("Print...", Command::Print),
        ]),
        Menu::new("Edit").items([
            MenuItem::os_action("Undo", Undo, OsAction::Undo),
            MenuItem::os_action("Redo", Redo, OsAction::Redo),
            MenuItem::separator(),
            MenuItem::os_action("Cut", Cut, OsAction::Cut),
            MenuItem::os_action("Copy", Copy, OsAction::Copy),
            MenuItem::os_action("Paste", Paste, OsAction::Paste),
            MenuItem::os_action("Select all", SelectAll, OsAction::SelectAll),
            MenuItem::separator(),
            command(Command::Find),
        ]),
        Menu::new("View").items([
            MenuItem::action("Reload", Reload),
            MenuItem::separator(),
            command(Command::ZoomIn),
            command(Command::ZoomOut),
            command(Command::ZoomReset),
        ]),
        Menu::new("History").items([
            MenuItem::action("Back", GoBack),
            MenuItem::action("Forward", GoForward),
            MenuItem::separator(),
            command(Command::ReopenTab),
            MenuItem::separator(),
            run("Show history", Command::History),
        ]),
        Menu::new("Bookmarks").items([
            command(Command::Bookmark),
            run("Show bookmarks", Command::Bookmarks),
        ]),
        Menu::new("Window").items([
            MenuItem::action("Minimize", MinimizeWindow),
            MenuItem::action("Zoom", ZoomWindow),
            MenuItem::separator(),
            command(Command::Downloads),
            command(Command::Passwords),
        ]),
        Menu::new("Help").items([run("Report a broken page...", Command::ReportPage)]),
    ]
}

/// The action of an item of a menu, for the tests.
#[cfg(test)]
fn actions_of(menu: &Menu) -> Vec<Box<dyn gpui_kit::Action>> {
    menu.items
        .iter()
        .filter_map(|item| match item {
            MenuItem::Action { action, .. } => Some(action.boxed_clone()),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    // Not `super::*`: GPUI's own `test` attribute would come with it.
    use super::{Command, MenuBar, Run, actions_of, follow_updates, has_menu_bar, install, menus};
    use crate::model::updates::Updates;
    use crate::ui::store::Store;
    use gpui_kit::{Action, TestAppContext};

    const ALL: [Command; 19] = [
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
    ];

    fn times(actions: &[Box<dyn Action>], command: Command) -> usize {
        actions
            .iter()
            .filter(|action| action.partial_eq(&Run(command)))
            .count()
    }

    #[test]
    fn every_command_of_the_window_menu_is_in_the_bar_once() {
        let actions: Vec<_> = menus(true).iter().flat_map(actions_of).collect();
        for command in ALL {
            assert_eq!(times(&actions, command), 1, "{command:?}");
        }
        let names: Vec<_> = menus(true).iter().map(|menu| menu.name.clone()).collect();
        assert_eq!(
            names,
            [
                "Anticenter",
                "File",
                "Edit",
                "View",
                "History",
                "Bookmarks",
                "Window",
                "Help"
            ]
        );
    }

    #[test]
    fn the_update_is_in_the_menu_only_while_a_version_waits() {
        let without: Vec<_> = menus(false).iter().flat_map(actions_of).collect();
        assert_eq!(times(&without, Command::Update), 0);
        assert_eq!(times(&without, Command::About), 1);
    }

    #[test]
    fn the_menu_follows_a_version_that_comes_and_goes() {
        let app = TestAppContext::single();
        let store = app.update(|cx| {
            gpui_kit::init(cx);
            let store = Store::install(crate::demo::profile().split().1, true, cx);
            // Without the bar there is nothing to follow.
            follow_updates(&store, cx);
            assert!(!has_menu_bar(cx));
            install(cx);
            follow_updates(&store, cx);
            store
        });
        for (updates, shown) in [
            (Updates::Ready("0.2.0".into()), true),
            (Updates::Loading("0.2.0".into(), 10), false),
            (Updates::Found("0.2.0".into()), true),
        ] {
            app.update(|cx| {
                store.update(cx, |store, cx| {
                    store.updates = updates;
                    cx.notify();
                });
            });
            app.update(|cx| assert_eq!(cx.global::<MenuBar>().update, shown));
        }
    }
}
