// No console window on Windows: the application is a window, not a terminal.
#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod app;
mod features;
mod pages;
mod tray;
mod ui;

use std::borrow::Cow;

use gpui_kit::{assets::Assets, *};

gpui_kit::assets::icon_assets!(ExtraIcons, [Sun, Moon]);

struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some(bytes) = ExtraIcons.load(path)? {
            return Ok(Some(bytes));
        }
        Assets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut paths = Assets.list(path)?;
        paths.extend(ExtraIcons.list(path)?);
        paths.sort();
        paths.dedup();
        Ok(paths)
    }
}

fn main() {
    application().with_assets(AppAssets).run(|cx| {
        init(cx);
        features::application_config::init(cx);
        features::mihomo_config::init(cx);
        features::icons::init(cx);
        // The log of the program and of the core.
        features::logging::init(cx);
        // The icon of the application.
        tray::set_application_icon();
        // The tray icon keeps the application alive when the main window is
        // closed; without it the application quits with the window, as before.
        if tray::install(cx) {
            cx.set_quit_mode(QuitMode::Explicit);
        }
        tray::open_main_window(cx);
    });
}
