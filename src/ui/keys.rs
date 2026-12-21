//! The keys of the window: Ctrl on Windows, Cmd on macOS.

use super::Browser;
use super::command::{Command, Run, WITH_KEYS, main};
use gpui_kit::{Action, App, Context, Div, InteractiveElement as _, KeyBinding, Stateful};

gpui_kit::actions!(
    anticenter,
    [
        CloseTab,
        NextTab,
        PreviousTab,
        LastTab,
        FocusAddress,
        Reload,
        GoBack,
        GoForward,
        NextSuggestion,
        PreviousSuggestion,
        CancelTyping,
        Dismiss,
        MenuNext,
        MenuPrevious,
        MenuChoose,
        FindNext,
        FindPrevious,
        DialogNextField,
        DialogPreviousField,
        BookmarkOpen,
        BookmarkOpenInTab,
        BookmarkRemove,
        BookmarkNext,
        BookmarkPrevious,
        FirstNext,
        FirstPrevious,
        FirstContinue,
        FirstSkip,
    ]
);

/// Tab number `n` counted from 1.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = anticenter, no_json)]
pub struct ShowTab(pub usize);

/// The key context of the window.
const WINDOW: &str = "Browser && !Dialog";
/// Up, Down and Escape in the address field: the field's own Up and Down move
/// the caret, so these bind to the field inside its wrapper.
const IN_ADDRESS: &str = "Address > Input";
/// The fields of the find bar and of the bookmark editor: Escape closes what
/// they belong to, the field does not keep it.
const IN_FIND: &str = "Find > Input";
const IN_EDITOR: &str = "Editor > Input";
/// The fields of a dialog, and the dialog itself.
const IN_DIALOG: &str = "Dialog > Input";
const DIALOG: &str = "Dialog";
/// Present while a popover or the find bar is open.
const DISMISSABLE: &str = "Dismissable";
/// Present while the menu is open.
const IN_MENU: &str = "Menu";
/// The keys of the bookmarks window act on its list, unless a dialog or the
/// rename of a folder holds them.
/// The first launch has no tabs: only its own keys act.
const FIRST_LAUNCH: &str = "FirstLaunch";
const IN_BOOKMARKS: &str = "Bookmarks && !Dialog && !Renaming";

pub fn bind_keys(cx: &mut App) {
    let (back, forward) = if cfg!(target_os = "macos") {
        ("cmd-[", "cmd-]")
    } else {
        ("alt-left", "alt-right")
    };
    let window = Some(WINDOW);
    let mut bindings = vec![
        KeyBinding::new(main!("w"), CloseTab, window),
        // Cmd+Tab belongs to the system, so tabs turn with Ctrl on both.
        KeyBinding::new("ctrl-tab", NextTab, window),
        KeyBinding::new("ctrl-shift-tab", PreviousTab, window),
        KeyBinding::new(main!("9"), LastTab, window),
        KeyBinding::new(main!("l"), FocusAddress, window),
        KeyBinding::new(main!("r"), Reload, window),
        KeyBinding::new("f5", Reload, window),
        KeyBinding::new(back, GoBack, window),
        KeyBinding::new(forward, GoForward, window),
        KeyBinding::new("down", NextSuggestion, Some(IN_ADDRESS)),
        KeyBinding::new("up", PreviousSuggestion, Some(IN_ADDRESS)),
        KeyBinding::new("escape", CancelTyping, Some(IN_ADDRESS)),
        KeyBinding::new("escape", Dismiss, Some(DISMISSABLE)),
        KeyBinding::new("escape", Dismiss, Some(IN_FIND)),
        KeyBinding::new("escape", Dismiss, Some(IN_EDITOR)),
        KeyBinding::new("escape", Dismiss, Some(IN_DIALOG)),
        // The field's own Tab would leave the dialog.
        KeyBinding::new("tab", DialogNextField, Some(IN_DIALOG)),
        KeyBinding::new("shift-tab", DialogPreviousField, Some(IN_DIALOG)),
        KeyBinding::new("tab", DialogNextField, Some(DIALOG)),
        KeyBinding::new("shift-tab", DialogPreviousField, Some(DIALOG)),
        KeyBinding::new("down", MenuNext, Some(IN_MENU)),
        KeyBinding::new("up", MenuPrevious, Some(IN_MENU)),
        KeyBinding::new("enter", MenuChoose, Some(IN_MENU)),
        KeyBinding::new("enter", BookmarkOpen, Some(IN_BOOKMARKS)),
        KeyBinding::new(main!("enter"), BookmarkOpenInTab, Some(IN_BOOKMARKS)),
        KeyBinding::new("delete", BookmarkRemove, Some(IN_BOOKMARKS)),
        KeyBinding::new("backspace", BookmarkRemove, Some(IN_BOOKMARKS)),
        KeyBinding::new("down", BookmarkNext, Some(IN_BOOKMARKS)),
        KeyBinding::new("up", BookmarkPrevious, Some(IN_BOOKMARKS)),
        KeyBinding::new("down", FirstNext, Some(FIRST_LAUNCH)),
        KeyBinding::new("up", FirstPrevious, Some(FIRST_LAUNCH)),
        KeyBinding::new("enter", FirstContinue, Some(FIRST_LAUNCH)),
        KeyBinding::new("escape", FirstSkip, Some(FIRST_LAUNCH)),
        KeyBinding::new("f3", FindNext, window),
        KeyBinding::new("shift-f3", FindPrevious, window),
        KeyBinding::new(main!("0"), Run(Command::ZoomReset), window),
        KeyBinding::new(main!("-"), Run(Command::ZoomOut), window),
        // Plus is Shift and equals on most keyboards, and some report it so.
        KeyBinding::new(main!("="), Run(Command::ZoomIn), window),
        KeyBinding::new(main!("+"), Run(Command::ZoomIn), window),
        KeyBinding::new(main!("shift-="), Run(Command::ZoomIn), window),
    ];
    bindings.extend(WITH_KEYS.map(|command| {
        let chord = command.chord().expect("listed with a key");
        KeyBinding::new(chord.keystroke, Run(command), window)
    }));
    let numbered = [
        (main!("1"), 1),
        (main!("2"), 2),
        (main!("3"), 3),
        (main!("4"), 4),
        (main!("5"), 5),
        (main!("6"), 6),
        (main!("7"), 7),
        (main!("8"), 8),
    ];
    bindings.extend(numbered.map(|(keys, n)| KeyBinding::new(keys, ShowTab(n), window)));
    cx.bind_keys(bindings);
}

impl Browser {
    pub(super) fn handle_keys(&self, root: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        root.on_action(cx.listener(|this, Run(command): &Run, window, cx| {
            this.run(*command, window, cx);
        }))
        .on_action(cx.listener(|this, _: &FirstNext, _, cx| this.first_move(1, cx)))
        .on_action(cx.listener(|this, _: &FirstPrevious, _, cx| this.first_move(-1, cx)))
        .on_action(cx.listener(|this, _: &FirstContinue, window, cx| {
            this.first_continue(window, cx);
        }))
        .on_action(cx.listener(|this, _: &FirstSkip, window, cx| this.first_skip(window, cx)))
        .on_action(cx.listener(|this, _: &CloseTab, window, cx| {
            this.close_active_tab(window, cx);
        }))
        .on_action(cx.listener(|this, _: &NextTab, window, cx| this.next_tab(window, cx)))
        .on_action(cx.listener(|this, _: &PreviousTab, window, cx| this.previous_tab(window, cx)))
        .on_action(cx.listener(|this, _: &LastTab, window, cx| this.last_tab(window, cx)))
        .on_action(
            cx.listener(|this, ShowTab(n): &ShowTab, window, cx| this.tab_number(*n, window, cx)),
        )
        .on_action(cx.listener(|this, _: &FocusAddress, window, cx| this.focus_address(window, cx)))
        .on_action(cx.listener(|this, _: &Reload, _, cx| this.reload(cx)))
        .on_action(cx.listener(|this, _: &GoBack, window, cx| this.go_back(window, cx)))
        .on_action(cx.listener(|this, _: &GoForward, window, cx| this.go_forward(window, cx)))
        .on_action(cx.listener(|this, _: &NextSuggestion, _, cx| this.choose_next(1, cx)))
        .on_action(cx.listener(|this, _: &PreviousSuggestion, _, cx| this.choose_next(-1, cx)))
        .on_action(cx.listener(|this, _: &CancelTyping, window, cx| this.cancel_typing(window, cx)))
        .on_action(cx.listener(|this, _: &Dismiss, window, cx| this.dismiss(window, cx)))
        .on_action(cx.listener(|this, _: &MenuNext, _, cx| this.menu_move(1, cx)))
        .on_action(cx.listener(|this, _: &MenuPrevious, _, cx| this.menu_move(-1, cx)))
        .on_action(cx.listener(|this, _: &MenuChoose, window, cx| this.menu_choose(window, cx)))
        .on_action(cx.listener(|this, _: &FindNext, _, cx| this.find_step(1, cx)))
        .on_action(cx.listener(|this, _: &FindPrevious, _, cx| this.find_step(-1, cx)))
        .on_action(cx.listener(|this, _: &DialogNextField, window, cx| {
            this.dialog_tab(false, window, cx);
        }))
        .on_action(cx.listener(|this, _: &DialogPreviousField, window, cx| {
            this.dialog_tab(true, window, cx);
        }))
    }
}
