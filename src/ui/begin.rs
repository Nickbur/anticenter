//! What a new window shows first, and what a scenario asks it to show as well.

use super::Browser;
use super::dialog::Dialog;
use super::over::Over;
use super::own::Secret;
use super::{tab_column, windows};
use crate::launch::Show;
use crate::model::history::Span;
use crate::model::page::{Page, links_on};
use crate::model::settings::SearchEngine;
use gpui_kit::*;

/// Where a scenario opens what the right button opens.
const IN_COLUMN: Point<Pixels> = point(px(96.), px(112.));

impl Browser {
    /// What a new window shows first: the caret stands in the address of a new
    /// tab, or what `after` asks for is already open.
    pub(super) fn begin(
        &mut self,
        after: Option<Show>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.sync_download_clock(cx);
        // The page in front is here already: it does not load again.
        self.tabs.active_mut().asleep = false;
        if self.tabs.active().asks.is_some() {
            self.over = Some(Over::Asks);
        }
        // The next window opens beside this one, even before it was moved.
        self.window_moved(window, cx);
        match after {
            Some(Show::Address(text)) => self.type_address(text, window, cx),
            Some(Show::SiteInfo) => self.open_over(Over::SiteInfo, window, cx),
            Some(Show::Blocking) => self.open_over(Over::Blocking, window, cx),
            Some(Show::Downloads) => self.open_over(Over::Downloads, window, cx),
            Some(Show::ClosedTabs) => self.open_over(Over::ClosedTabs, window, cx),
            Some(Show::Site(site)) => {
                self.own.settings.open_site = Some(site.into());
                cx.notify();
            }
            Some(Show::ConfirmPassword(site)) => {
                if let Some(id) = self.login_of(site, cx) {
                    let secret = Secret::Show(id);
                    self.show_dialog(Dialog::ConfirmPassword(secret), window, cx);
                }
            }
            Some(Show::CloseWindow) => self.show_dialog(Dialog::CloseWindow, window, cx),
            Some(Show::PageSize) => self.open_over(Over::PageSize, window, cx),
            Some(Show::Link) => {
                if let Page::Picture(path) = self.tabs.active().page {
                    self.point_at(links_on(path)[1].address, true, cx);
                }
            }
            Some(Show::Menu) => self.open_over(Over::Menu, window, cx),
            Some(Show::Run(command)) => self.run(command, window, cx),
            Some(Show::Star) => self.bookmark_page(window, cx),
            Some(Show::Gesture) => self.show_gesture(cx),
            Some(Show::Find(text)) => self.find_for(text, window, cx),
            Some(Show::Search(text)) => self.type_search(text, window, cx),
            Some(show @ (Show::ClearData | Show::Importing | Show::Imported | Show::Sync(_))) => {
                self.show_settings_scene(show, window, cx)
            }
            Some(
                show @ (Show::Bookmarks
                | Show::BookmarksSearch(_)
                | Show::BookmarksEmptyFolder
                | Show::BookmarksEdit
                | Show::BookmarksUndo),
            ) => {
                // After this window is built: the window of the bookmarks is
                // the last one, as the pictures are taken of the last.
                cx.defer(move |cx| {
                    windows::open_bookmarks(cx, move |view, window, cx| {
                        view.show_scene(show, window, cx);
                    });
                });
            }
            Some(Show::Private) => {
                cx.defer(|cx| windows::open_another(windows::Kind::Private, None, cx));
            }
            Some(Show::PrivateDownload) if self.private => self.show_private_download(window, cx),
            Some(Show::PrivateDownload) => {
                cx.defer(|cx| {
                    windows::open_another(windows::Kind::Private, Some(Show::PrivateDownload), cx);
                });
            }
            Some(Show::FirstChosen(engine)) => self.choose_engine(engine, cx),
            Some(Show::FirstImport) => {
                self.choose_engine(SearchEngine::BraveSearch, cx);
                self.first_continue(window, cx);
            }
            Some(Show::TabMenu) => {
                let over = Over::Tab(self.tabs.active().id);
                self.open_at(over, IN_COLUMN, window, cx);
            }
            Some(Show::GroupEditor) => {
                let first = self.tabs.groups().next().map(|group| group.id);
                if let Some(id) = first {
                    self.open_at(Over::Group(id), IN_COLUMN, window, cx);
                }
            }
            Some(Show::FoldColumn) => self.toggle_column(window, cx),
            Some(Show::Column(width)) => {
                self.column = tab_column::fit(f32::from(width));
                cx.notify();
            }
            Some(Show::ClearHistory) => {
                self.show_dialog(Dialog::ClearHistory(Span::LastHour), window, cx);
            }
            Some(Show::Reveal(site)) => self.show_password_of(site, cx),
            Some(Show::EditPassword(site)) => self.edit_password_of(site, window, cx),
            Some(Show::DeletePassword(site)) => {
                if let Some(id) = self.login_of(site, cx) {
                    self.show_dialog(Dialog::DeletePassword(id), window, cx);
                }
            }
            None if self.first.is_none() && self.tabs.active().address.is_none() => {
                self.focus_address(window, cx);
            }
            None => {}
        }
    }

    /// A file saved from this private window, and the list of downloads that
    /// names where it came from.
    #[cfg(debug_assertions)]
    pub(super) fn show_private_download(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let number = self.number;
        let now = self.data(cx).clock.now();
        self.edit(cx, |store| {
            store
                .downloads
                .start_private(number, crate::demo::private_download(now));
        });
        self.open_over(Over::Downloads, window, cx);
    }

    /// Release builds have no demo to save a file from.
    #[cfg(not(debug_assertions))]
    pub(super) fn show_private_download(&mut self, _: &mut Window, _: &mut Context<Self>) {}
}
