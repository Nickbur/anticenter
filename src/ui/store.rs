//! The data all windows share, as one entity every window observes, and the
//! windows themselves: which are open and which was used last.

use crate::model::shared::Shared;
use crate::update::{self, Available, Feed, Staged};
use gpui_kit::*;
use jiff::civil::DateTime;
use std::ops::{Deref, DerefMut};
use std::time::Duration;

/// How often the running downloads move on.
const TICK: Duration = Duration::from_millis(200);

/// The shared data with the clock that moves the downloads: one clock for the
/// program, not one for each window.
pub struct Store {
    data: Shared,
    /// The downloads do not move: a picture of the window must not change.
    pub frozen: bool,
    /// Moves the running downloads on; dropped when none runs.
    pub download_clock: Option<Task<()>>,
    /// The question about a newer version, or its download.
    pub update_clock: Option<Task<()>>,
    /// Where newer versions come from: GitHub, or a test server in tests.
    pub feed: Feed,
    /// Whether this copy replaces itself: the installer put it here.
    pub installs: bool,
    /// Puts a checked download where it starts from, and lets it take over;
    /// tests put nothing anywhere and start nothing.
    pub stage: fn(&Available, Vec<u8>) -> Result<Staged, String>,
    pub finish: fn(&Staged, bool) -> Result<(), String>,
    /// When GitHub last answered.
    pub asked: Option<DateTime>,
    /// The newer version GitHub named, to download.
    pub available: Option<Available>,
    /// The version that takes this one's place when the program quits.
    pub staged: Option<Staged>,
    _quitting: Subscription,
}

impl Deref for Store {
    type Target = Shared;

    fn deref(&self) -> &Shared {
        &self.data
    }
}

impl DerefMut for Store {
    fn deref_mut(&mut self) -> &mut Shared {
        &mut self.data
    }
}

/// The store of the program; windows open later find it here.
struct Current(Entity<Store>);

impl Global for Current {}

impl Store {
    /// Makes the store of the program from the first profile. `frozen` stops
    /// the clock of the downloads.
    pub fn install(mut data: Shared, frozen: bool, cx: &mut App) -> Entity<Store> {
        data.trim_history();
        let store = cx.new(|cx| Store {
            data,
            frozen,
            download_clock: None,
            update_clock: None,
            feed: Feed::official(),
            installs: update::can_install(),
            stage: update::stage,
            finish: update::finish,
            asked: None,
            available: None,
            staged: None,
            _quitting: cx.on_app_quit(|this: &mut Store, _| {
                this.finish_update();
                async {}
            }),
        });
        cx.set_global(Current(store.clone()));
        store
    }

    /// The store of the program, if one was made.
    pub fn current(cx: &App) -> Option<Entity<Store>> {
        cx.try_global::<Current>().map(|current| current.0.clone())
    }

    /// Runs the clock of the downloads while one is running, and stops it
    /// when none is, or when the program is frozen for a picture.
    pub fn sync_downloads(&mut self, cx: &mut Context<Self>) {
        if self.frozen || !self.data.downloads.any_running() {
            self.download_clock = None;
        } else if self.download_clock.is_none() {
            self.download_clock = Some(cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(TICK).await;
                    let Ok(running) = this.update(cx, |this, cx| this.tick(cx)) else {
                        break;
                    };
                    if !running {
                        break;
                    }
                }
            }));
        }
    }

    /// One tick: the running downloads receive what came in; `false` when
    /// none is left running.
    fn tick(&mut self, cx: &mut Context<Self>) -> bool {
        let now = self.data.clock.now();
        self.data.downloads.advance(TICK.as_millis() as u64, now);
        let running = self.data.downloads.any_running();
        if !running {
            self.download_clock = None;
        }
        cx.notify();
        running
    }
}
