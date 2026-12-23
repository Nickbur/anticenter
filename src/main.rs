//! Anticenter: a web browser with its own engine, for Windows and macOS.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// Pictures, trouble pages, bookmarks and history entries come from the demo
// until the engine and the stores exist; a release build constructs none.
#![cfg_attr(
    not(debug_assertions),
    expect(
        dead_code,
        reason = "the demo is their only source until the engine exists"
    )
)]

mod assets;
mod config;
#[cfg(debug_assertions)]
mod demo;
mod launch;
mod logging;
mod model;
#[cfg(debug_assertions)]
mod scenario;
#[cfg(test)]
mod testing;
mod ui;
mod update;
mod window_frame;

use anyhow::Result;
use gpui_kit::QuitMode;
use launch::Launch;

fn main() -> Result<()> {
    let data_dir = config::data_dir()?;
    logging::init(&data_dir);
    let launch = Launch::from_args(std::env::args().skip(1))?;
    gpui_kit::application()
        .with_assets(assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            gpui_kit::component::set_locale("en");
            cx.set_quit_mode(QuitMode::LastWindowClosed);
            ui::theme::apply(cx, launch.dark);
            ui::follow_system_motion(cx);
            ui::bind_keys(cx);
            // macOS keeps the commands in its menu bar; Windows in the window.
            if cfg!(target_os = "macos") {
                ui::install_menu_bar(cx);
            }
            // A scenario opens at the size the pictures are taken at, and
            // leaves no place behind.
            let places = (!launch.frozen).then(|| config::window_path(&data_dir));
            ui::keep_places(places, cx);
            ui::open_first(launch, cx);
        });
    Ok(())
}
