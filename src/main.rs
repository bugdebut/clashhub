// No console window on Windows: the application is a window, not a terminal.
#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod app;
mod features;
mod floating_window;
mod main_window;
// The speed on the icon of the menu bar is only drawn on macOS, so on the
// other systems the drawing is not used; it is still written and tested there.
mod memory;
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
mod menu_bar_speed;
mod pages;
mod panel;
mod role;
// Only macOS has a screen that can be off while the program runs; the other
// systems answer "awake" and the answer is not used there.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
mod screen;
mod timed;
mod tray;
mod ui;
mod window_ipc;
mod window_process;

use std::borrow::Cow;

use gpui_kit::{assets::Assets, *};

// The allocator of the whole program: mimalloc (ADR 0041). A program that
// draws allocates and frees all the time, and mimalloc keeps the memory it
// gives back in its own pages, so the working set stays lower.
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

// The icons the program draws that the default component bundle does not
// carry. The bundle has 106 icons; the program names icons from the complete
// catalogue, so the ones below have to be embedded by hand. Without them the
// asset source cannot find the file and the icon is not painted at all.
gpui_kit::assets::icon_assets!(ExtraIcons, [Bug, Gauge, House, RefreshCwOff, Route, Rss]);

pub(crate) struct AppAssets;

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
    let this_role = crate::role::Role::parse(std::env::args().skip(1));
    crate::role::set(&this_role);
    // The main-window process shows the window and talks to the host; the
    // host has already migrated the data and cleaned up, so this process does
    // neither.
    if this_role == crate::role::Role::MainWindow {
        main_window::run();
        return;
    }
    // The data of the old name ✓ is moved to the new one ✓ before anything
    // reads it ✓, so the subscriptions ✓ and the settings ✓ of the user ✓
    // are not lost ✓ by the rename ✓.
    let migration = features::core_manager::migrate_data_dir();
    // The service that runs the core as root ✓: launchd starts the program
    // with this argument ✓, and the program becomes the service ✓ instead of
    // the window ✓.
    if let crate::role::Role::CoreService(data_dir) = this_role {
        #[cfg(any(unix, windows))]
        {
            if let Err(error) = features::core_service::service::run(&data_dir) {
                eprintln!("内核服务起不来：{error}");
                std::process::exit(1);
            }
            return;
        }
        // Neither a socket nor a pipe ✓: the service cannot run there ✓.
        #[cfg(not(any(unix, windows)))]
        {
            let _ = data_dir;
            eprintln!("这个系统还没有让内核提权的办法");
            std::process::exit(1);
        }
    }
    // The program that an update replaced cannot be deleted while it runs ✓,
    // so it is deleted the next time the program starts ✓.
    features::app_update::install::clean_leftover();
    let runner = application().with_assets(AppAssets);
    // The host never owns the main window: on macOS it is an accessory
    // application without a Dock icon. The Dock icon belongs to the
    // main-window process, which is started when the window opens.
    #[cfg(target_os = "macos")]
    let runner = runner.with_windowing(WindowingRequest::Headless);
    runner.run(|cx| {
        init(cx);
        features::application_config::init(cx);
        // The interfaces of the computer, for the settings of the core.
        features::network_interfaces::init(cx);
        features::mihomo_config::init(cx);
        // The icon set of the pages is read when the main window opens, and
        // forgotten when it closes: while the window is closed nothing shows it.
        // The system proxy is watched by the program and not by a window, so
        // it keeps pointing at the core while the main window is closed.
        features::system_proxy::start_guard(cx);
        // The log of the program and of the core.
        features::logging::init(cx);
        // The service keeps the core running after the program quits ✓: when
        // it is installed ✓, try to restart it so the core takes up the
        // configuration of this launch ✓. The answer takes a moment (on
        // Windows it asks `schtasks` and waits for the core) ✓, so it runs on
        // a thread of its own ✓.
        std::thread::spawn(|| {
            let result = match features::core_manager::app_data_dir() {
                Ok(data_dir) => features::core_service::restart_if_installed(&data_dir),
                Err(error) => Err(error.to_string()),
            };
            match result {
                Ok(true) => features::logging::info("core", "程序启动时重启了内核服务"),
                Ok(false) => {}
                Err(error) => {
                    features::logging::warn(
                        "core",
                        &format!("程序启动时重启内核服务失败：{error}"),
                    );
                }
            }
        });
        // The main window lives in a process of its own; the host supervises
        // it over the pipe its standard input and output are. Its forwarder of
        // the stats is registered here, before the reader can start below.
        window_process::init(cx);
        // The traffic and the memory of the core belong to the program and not
        // to a window: the icon of the menu bar, the panel and the floating
        // window show them while the main window is closed, and the host is
        // the only reader of the streams of the core; the window process gets
        // them over the pipe. They are read while something shows them, and
        // not otherwise.
        app::sync_core_stats(cx);
        // The report of the address the machine goes out by belongs to the
        // program and not to a window: the panel of the menu bar icon and the
        // floating window show it while the main window is closed. It is read
        // again when the node the machine goes out by changes.
        features::ipok::start_watch(cx);
        features::ipok::ensure_report(cx);
        // What blocks the thread that draws the window goes into the log.
        watch_the_main_thread(cx);
        // What the move of the data directory did ✓ goes into the log ✓,
        // which is open now ✓.
        if let Some(migration) = migration {
            if migration.warning {
                features::logging::warn("core", &migration.message);
            } else {
                features::logging::info("core", &migration.message);
            }
        }
        // The icon of the application.
        tray::set_application_icon();
        // The tray icon keeps the application alive when the main window is
        // closed; without it the application quits with the window, as before.
        let tray_ready = tray::install(cx);
        // The host has no main window of its own: it quits only when asked
        // to, either by the tray menu or when the window process ends and
        // there is no tray to open it from.
        cx.set_quit_mode(QuitMode::Explicit);
        // The login item of the program is kept in step with the setting ✓:
        // the program may have been moved since the last time it wrote it ✓.
        let auto_launch = features::application_config::ApplicationSettings::auto_launch(cx);
        std::thread::spawn(move || {
            if let Err(error) = features::auto_launch::apply(auto_launch) {
                features::logging::warn("app", &format!("设置开机自启动失败：{error}"));
            }
        });
        // The PAC file says the address of the core that is in the settings
        // now ✓, so it is written again when the program starts ✓.
        if let Err(error) = features::system_proxy::refresh_pac(cx) {
            features::logging::warn("app", &format!("写 PAC 文件失败：{error}"));
        }
        // The floating window is a window of the host ✓: it is opened when
        // the setting says so ✓.
        crate::floating_window::sync_with_setting(cx);
        // The main window lives in a process of its own ✓: it is started when
        // the program starts ✓, unless it is set to start silently ✓: then the
        // icon in the menu bar ✓ is the only way into the program ✓. Without
        // the icon of the menu bar there would be no way in at all, so the
        // window opens then even when it was set to start silently ✓, and the
        // host quits when the window closes.
        let silent = features::application_config::ApplicationSettings::silent_launch(cx);
        if !silent || !tray_ready {
            let opened = window_process::open_or_focus(cx, false);
            if !tray_ready {
                window_process::quit_when_closed(cx, true);
                if !opened {
                    cx.quit();
                }
            }
        }
    });
}

/// Watches the thread that draws the window and writes down what blocks it ✓.
///
/// A window that does not answer for a moment is the worst kind of problem to
/// look for: nothing is wrong in the code that is slow, only in what runs on
/// the thread that draws ✓. The monitor of the framework reports every stretch
/// of work on that thread that took too long ✓, and where it was started ✓.
pub(crate) fn watch_the_main_thread(cx: &mut App) {
    use std::time::Duration;

    use gpui_kit::profiler::hang::{HangMonitorConfig, HangMonitorPoll};

    let config = HangMonitorConfig {
        threshold: Duration::from_millis(200),
        frame_budget: Duration::from_millis(200),
        // How often the monitor looks: two seconds is enough to see a
        // stretch of work that blocks the window, and it wakes the program
        // four times less often than half a second did.
        interval: Duration::from_secs(2),
    };
    let started = cx.start_hang_monitor(config, |poll: HangMonitorPoll| {
        for incident in poll.incidents {
            // The whole incident is long ✓; what is needed is at its start:
            // which frame it was and how long each phase took ✓.
            let mut text = format!("{incident:?}");
            if text.len() > 800 {
                text.truncate(800);
                text.push('…');
            }
            // The program is idle most of the time ✓ (it waits for the core
            // and for the site ✓), and a gap in that idle time is not a hang
            // the user could feel ✓. It is written down as it is ✓, but it
            // is not a warning ✓: only a hang while the program is being
            // used is one ✓.
            if incident.during_active_use {
                features::logging::warn("hang", &text);
            } else {
                features::logging::info("hang", &text);
            }
        }
    });
    if let Err(error) = started {
        features::logging::warn("hang", &format!("卡死监视器没起来：{error}"));
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use gpui_kit::assets::IconName;

    /// Every icon the program names has to be reachable from the asset
    /// source, or the icon is not painted and nobody knows why.
    ///
    /// The names are read out of the source files, so the list never falls out
    /// of step with the code.
    // The built-in test attribute, not `#[test]`: the glob import of the kit
    // brings a macro of that name along, and it would take the attribute over.
    #[core::prelude::v1::test]
    fn every_icon_the_program_uses_can_be_loaded() {
        for name in icon_names_in_the_source() {
            let path = path_of(&name);
            assert!(
                AppAssets.load(&path).is_ok(),
                "the icon {path} ({name}) cannot be loaded, so it is not drawn"
            );
        }
    }

    /// The path of the file that holds the icon of the given name.
    fn path_of(name: &str) -> String {
        IconName::ALL
            .iter()
            .find(|icon| format!("{icon:?}") == name)
            .map(|icon| icon.path().to_string())
            .unwrap_or_else(|| panic!("the catalogue has no icon called {name}"))
    }

    /// The names of the icons the source files mention.
    fn icon_names_in_the_source() -> Vec<String> {
        let mut names = Vec::new();
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        collect_icon_names(&root, &mut names);
        names.sort();
        names.dedup();
        assert!(!names.is_empty(), "the source names no icon at all");
        names
    }

    /// Walks the source files and picks up every mention of an icon name.
    fn collect_icon_names(dir: &Path, names: &mut Vec<String>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                collect_icon_names(&path, names);
                continue;
            }
            if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
                continue;
            }
            let Ok(source) = std::fs::read_to_string(&path) else {
                continue;
            };
            let mut rest = source.as_str();
            while let Some(at) = rest.find("IconName::") {
                rest = &rest[at + "IconName::".len()..];
                let name: String = rest
                    .chars()
                    .take_while(|ch| ch.is_ascii_alphanumeric() || *ch == '_')
                    .collect();
                // `IconName::ALL` is the list of the catalogue, not an icon.
                if !name.is_empty() && name != "ALL" {
                    names.push(name);
                }
            }
        }
    }
}
