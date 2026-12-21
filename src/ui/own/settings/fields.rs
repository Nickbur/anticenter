//! What is typed on the settings page and in the dialogs of the sync.

use crate::ui::Browser;
use gpui_kit::component::input::{InputEvent, InputState, OtpEvent, OtpState};
use gpui_kit::*;

/// The digits of the code from the email.
pub(in crate::ui) const CODE_DIGITS: usize = 6;

pub(in crate::ui) struct SettingsFields {
    pub search: Entity<InputState>,
    pub email: Entity<InputState>,
    /// The boxes of the code from the email.
    pub code: Entity<OtpState>,
    pub passphrase: Entity<InputState>,
    pub repeat: Entity<InputState>,
    pub recovery: Entity<InputState>,
    /// An address to open on start.
    pub start_page: Entity<InputState>,
    /// What was typed there is not an address.
    pub start_page_wrong: bool,
    pub site_search: Entity<InputState>,
    /// The site whose rules are shown.
    pub open_site: Option<String>,
    /// The languages to choose from are shown.
    pub adding_language: bool,
    _subscriptions: Vec<Subscription>,
}

impl SettingsFields {
    pub fn new(window: &mut Window, cx: &mut Context<Browser>) -> SettingsFields {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search settings"));
        let email = cx.new(|cx| InputState::new(window, cx).placeholder("name@example.com"));
        let code = cx.new(|cx| OtpState::new(CODE_DIGITS, window, cx));
        let passphrase = cx.new(|cx| InputState::new(window, cx).masked(true));
        let repeat = cx.new(|cx| InputState::new(window, cx).masked(true));
        let recovery = cx.new(|cx| InputState::new(window, cx));
        let start_page = cx.new(|cx| InputState::new(window, cx).placeholder("Enter an address"));
        let site_search = cx.new(|cx| InputState::new(window, cx).placeholder("Search sites"));
        let mut subscriptions = vec![cx.subscribe(&search, |_, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        })];
        subscriptions.push(cx.subscribe(&site_search, |_, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        }));
        subscriptions.push(
            cx.subscribe_in(
                &start_page,
                window,
                |this, _, event, window, cx| match event {
                    InputEvent::PressEnter { .. } => this.add_start_page(window, cx),
                    InputEvent::Change => {
                        this.own.settings.start_page_wrong = false;
                        cx.notify();
                    }
                    InputEvent::Focus | InputEvent::Blur => cx.notify(),
                },
            ),
        );
        for input in [&email, &passphrase, &repeat, &recovery] {
            subscriptions.push(
                cx.subscribe_in(input, window, |this, _, event, window, cx| match event {
                    InputEvent::PressEnter { .. } => this.accept_dialog(window, cx),
                    InputEvent::Change => cx.notify(),
                    _ => {}
                }),
            );
        }
        subscriptions.push(cx.subscribe_in(
            &code,
            window,
            |this, _, event, window, cx| match event {
                OtpEvent::Complete => this.sign_in_continue(window, cx),
                OtpEvent::Change => cx.notify(),
                OtpEvent::Focus | OtpEvent::Blur => {}
            },
        ));
        SettingsFields {
            search,
            email,
            code,
            passphrase,
            repeat,
            recovery,
            start_page,
            start_page_wrong: false,
            site_search,
            open_site: None,
            adding_language: false,
            _subscriptions: subscriptions,
        }
    }
}
