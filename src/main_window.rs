//! The process that owns the main window.
//!
//! The host keeps the tray, the floating window, the panel and the background
//! services. The main window — its pages and all the state they hold — lives
//! here, in a process of its own. Closing the window ends this process, so
//! everything the window allocated goes back to the system at once.
//!
//! The host starts this process with `--main-window` and talks to it over the
//! pipe that is its standard input and standard output (`window_ipc`).

use gpui_kit::*;

use crate::features::application_config::ApplicationSettings;

/// The smallest the main window can be: the pages with a table need the room,
/// and a table that is too short to show a few rows is of no use to anyone.
const MIN_WINDOW_WIDTH: f32 = 720.;
const MIN_WINDOW_HEIGHT: f32 = 640.;
/// The largest the window opens with, so it is not uselessly big on a 4K screen.
const MAX_WINDOW_WIDTH: f32 = 1600.;
const MAX_WINDOW_HEIGHT: f32 = 1000.;

/// The name the system calls the main window by.
///
/// The window draws its own frame, so this name is not a decoration: it is
/// what the task bar, the window switcher and the screen readers call the
/// window, and without it they show an empty name.
const WINDOW_TITLE: &str = "ClashHub";

/// Why this process is quitting.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum QuitCause {
    /// Nobody asked yet.
    #[default]
    None,
    /// The main window was closed; the host keeps running without a window.
    WindowClosed,
    /// The host asked this process to stop.
    HostRequested,
}

/// The main window and the application of this process.
#[derive(Default)]
struct MainWindowState {
    /// The main window, when it is open.
    window: Option<AnyWindowHandle>,
    /// The application the window shows.
    app: Option<Entity<crate::app::App>>,
    /// Whether a window is on its way. The window opens on a later turn of the
    /// loop, so its handle is not there yet; asking again would open a second
    /// one.
    opening: bool,
    /// Whether the report card is to be marked once the window is there.
    pending_show_report: bool,
    /// The size the window has right now, in points.
    size: Option<(f32, f32)>,
    /// Watches the size of the window. A subscription that is dropped stops
    /// watching, so it lives as long as the window does.
    bounds_observer: Option<gpui_kit::Subscription>,
    /// Why this process is quitting.
    quit_cause: QuitCause,
    /// Whether the size was already written into the configuration.
    size_saved: bool,
}

impl Global for MainWindowState {}

/// The application of the main window, when the window is open.
///
/// The IPC handler of the window process needs it to hand the results the
/// panel measured to the pages; in the host there is no main window, so it is
/// `None` there.
pub(crate) fn app_entity(cx: &mut gpui_kit::App) -> Option<Entity<crate::app::App>> {
    cx.default_global::<MainWindowState>().app.clone()
}

/// Runs the main-window process.
pub fn run() {
    let runner = gpui_kit::application().with_assets(crate::AppAssets);
    runner.run(|cx| {
        gpui_kit::init(cx);
        crate::features::application_config::init(cx);
        // The logger, the configuration hook and the IP report hook all talk
        // to the host through the pipe.
        crate::window_ipc::init_child(cx);
        crate::features::network_interfaces::init(cx);
        crate::features::mihomo_config::init(cx);
        // The icon set of the pages is read when the window opens.
        crate::features::icons::init(cx);
        crate::tray::set_application_icon();
        crate::watch_the_main_thread(cx);
        // The process exits only when the window is closed or the host asks.
        cx.set_quit_mode(QuitMode::Explicit);
        start(cx);
    });
}

/// Watches the window and its quit, and opens the window.
fn start(cx: &mut App) {
    cx.on_window_closed(|cx, window_id| {
        let main = cx
            .default_global::<MainWindowState>()
            .window
            .map(|handle| handle.window_id().as_u64());
        // Only the main window matters; the dialogs of the pages are windows
        // of their own.
        if !is_main_window(main, window_id.as_u64()) {
            return;
        }
        let state = cx.default_global::<MainWindowState>();
        state.window = None;
        state.app = None;
        state.quit_cause = QuitCause::WindowClosed;
        // The size the user left behind is kept for the next start.
        save_window_size(cx);
        // Nothing shows the log of the core and its connections any more.
        crate::app::stop_window_readers(cx);
        crate::app::forget_window_caches(cx);
        // The host keeps running; this process is done.
        cx.quit();
    })
    .detach();
    cx.on_app_quit(|cx| {
        save_window_size(cx);
        // A quit that did not come from the window or from the host is the
        // system quitting the application (macOS Cmd+Q or the Dock menu): the
        // host is the one that stops the core and quits the whole program.
        let tell_host = cx.default_global::<MainWindowState>().quit_cause == QuitCause::None;
        if tell_host {
            crate::window_ipc::send_to_host(&crate::window_ipc::ChildToHost::QuitApp);
        }
        async {}
    })
    .detach();
    open(cx);
}

/// Brings the main window to the front, opening it when it is not there.
pub fn focus(cx: &mut App) {
    if let Some(handle) = cx.default_global::<MainWindowState>().window {
        let alive = handle
            .update(cx, |_, window, _| window.activate_window())
            .is_ok();
        if alive {
            cx.activate(true);
            return;
        }
        let state = cx.default_global::<MainWindowState>();
        state.window = None;
        state.app = None;
    }
    if !cx.default_global::<MainWindowState>().opening {
        open(cx);
    }
}

/// Brings the main window to the front on the report card.
pub fn show_report(cx: &mut App) {
    if let Some(handle) = cx.default_global::<MainWindowState>().window {
        let alive = handle
            .update(cx, |_, window, _| window.activate_window())
            .is_ok();
        if alive {
            if let Some(app) = cx.default_global::<MainWindowState>().app.clone() {
                app.update(cx, |app, cx| app.show_report(cx));
            }
            cx.activate(true);
            return;
        }
        let state = cx.default_global::<MainWindowState>();
        state.window = None;
        state.app = None;
    }
    cx.default_global::<MainWindowState>().pending_show_report = true;
    if !cx.default_global::<MainWindowState>().opening {
        open(cx);
    }
}

/// Restarts the core because the panel of the menu bar icon asked for it.
///
/// The core belongs to the main-window process while the window runs: its
/// state, the service when the TUN interface is on, and the start after the
/// stop all go through the same path the core page uses.
pub fn restart_core(cx: &mut App) {
    if let Some(app) = app_entity(cx) {
        app.update(cx, |app, cx| app.restart_core(cx));
    }
}

/// Stops the process because the host asked for it.
pub fn quit_from_host(cx: &mut App) {
    cx.default_global::<MainWindowState>().quit_cause = QuitCause::HostRequested;
    save_window_size(cx);
    cx.quit();
}

/// Whether the main window is open.
///
/// The host has no main window of its own, so the answer there is always
/// `false`.
pub fn is_open(cx: &mut App) -> bool {
    if !crate::role::is_window_process() {
        return false;
    }
    cx.default_global::<MainWindowState>().window.is_some()
}

/// Opens the main window.
fn open(cx: &mut App) {
    if cx.default_global::<MainWindowState>().opening {
        return;
    }
    cx.default_global::<MainWindowState>().opening = true;
    let opening = gpui_kit::open_window(window_options(cx), cx, |window, cx| {
        let app = cx.new(crate::app::build);
        app.update(cx, |_, cx| {
            remember_window_size(window, cx);
            let observer =
                cx.observe_window_bounds(window, |_, window, cx| remember_window_size(window, cx));
            cx.default_global::<MainWindowState>().bounds_observer = Some(observer);
        });
        app
    });
    cx.spawn(async move |cx: &mut AsyncApp| match opening.await {
        Ok((handle, app)) => cx.update(|cx| {
            let pending_report = {
                let state = cx.default_global::<MainWindowState>();
                state.window = Some(handle);
                state.app = Some(app.clone());
                state.opening = false;
                let pending = state.pending_show_report;
                state.pending_show_report = false;
                pending
            };
            let _ = handle.update(cx, |_, window, _| window.activate_window());
            cx.activate(true);
            // The stats of the core are read by the host and arrive over the
            // pipe (window_ipc); this process opens no stream of its own.
            if pending_report {
                app.update(cx, |app, cx| app.show_report(cx));
            }
        }),
        Err(error) => cx.update(|cx| {
            cx.default_global::<MainWindowState>().opening = false;
            crate::features::logging::error("app", &format!("主窗口没打开：{error}"));
            // Nothing is left to show: stop this process so the host can try
            // again when the user asks for the window.
            cx.default_global::<MainWindowState>().quit_cause = QuitCause::HostRequested;
            cx.quit();
        }),
    })
    .detach();
}

/// The size the main window opens with.
///
/// Without a remembered size the window takes 80% of the screen, at most
/// 1600×1000 and at least 720×640. A size the user left behind is used as it
/// is. Either way the window stays on the screen: a screen that is smaller
/// than the window gets the window in its own size.
fn initial_window_size(display: Size<Pixels>, saved: Option<(f32, f32)>) -> Size<Pixels> {
    let (screen_width, screen_height) = (f32::from(display.width), f32::from(display.height));
    // A screen that is smaller than the minimum: the window is the screen.
    if screen_width < MIN_WINDOW_WIDTH || screen_height < MIN_WINDOW_HEIGHT {
        return display;
    }
    let (width, height) = match saved {
        Some((width, height)) => (width, height),
        None => (
            (screen_width * 0.8).round().min(MAX_WINDOW_WIDTH),
            (screen_height * 0.8).round().min(MAX_WINDOW_HEIGHT),
        ),
    };
    size(
        px(width.max(MIN_WINDOW_WIDTH).min(screen_width)),
        px(height.max(MIN_WINDOW_HEIGHT).min(screen_height)),
    )
}

/// The options of the main window, with the icon and the name of the
/// application.
fn window_options(cx: &App) -> WindowOptions {
    let bounds = cx.primary_display().map(|display| {
        let size = initial_window_size(display.bounds().size, ApplicationSettings::window_size(cx));
        WindowBounds::centered(None, size, cx)
    });
    WindowOptions {
        // The frame of the window is the one of the system (it draws the
        // buttons of the window), and it needs a title: a window without one
        // has no name in the task bar. The name above the sidebar is drawn by
        // the program itself and is not this.
        titlebar: Some(TitlebarOptions {
            title: Some(SharedString::from(WINDOW_TITLE)),
            appears_transparent: false,
            traffic_light_position: None,
        }),
        icon: crate::tray::app_icon(),
        window_bounds: bounds,
        window_min_size: Some(size(px(MIN_WINDOW_WIDTH), px(MIN_WINDOW_HEIGHT))),
        ..WindowOptions::default()
    }
}

/// Remembers the size the main window has now.
///
/// Only in memory: resizing sends many of these, so the file is written when
/// the window is closed or the program quits.
///
/// The size is the one the window already knows. `window_bounds()` would ask
/// the system for the placement of the window, which fails (and writes an
/// error into the log) once the window is being destroyed.
fn remember_window_size(window: &Window, cx: &mut Context<crate::app::App>) {
    let bounds = window.bounds();
    cx.default_global::<MainWindowState>().size =
        Some((f32::from(bounds.size.width), f32::from(bounds.size.height)));
}

/// Writes the size of the main window into the program configuration.
fn save_window_size(cx: &mut App) {
    let saved = {
        let state = cx.default_global::<MainWindowState>();
        if state.size_saved {
            return;
        }
        state.size
    };
    if let Some((width, height)) = saved {
        cx.default_global::<MainWindowState>().size_saved = true;
        ApplicationSettings::set_window_size(cx, width, height);
    }
}

/// Whether the window that closed is the main window.
///
/// The pages open dialogs, which are windows of their own; closing one of them
/// must not end the main window.
fn is_main_window(main: Option<u64>, closed: u64) -> bool {
    main == Some(closed)
}

#[cfg(test)]
mod tests {
    use super::{initial_window_size, is_main_window};
    use gpui_kit::{px, size};

    #[test]
    fn the_window_takes_eighty_percent_of_the_screen() {
        assert_eq!(
            initial_window_size(size(px(1920.), px(1080.)), None),
            size(px(1536.), px(864.))
        );
    }

    #[test]
    fn the_window_does_not_grow_past_the_cap_on_a_big_screen() {
        assert_eq!(
            initial_window_size(size(px(3840.), px(2160.)), None),
            size(px(1600.), px(1000.))
        );
    }

    #[test]
    fn the_window_is_never_smaller_than_the_minimum_unless_the_screen_is() {
        // 80% of 1280×720 is 1024×576; the height is lifted to the minimum.
        assert_eq!(
            initial_window_size(size(px(1280.), px(720.)), None),
            size(px(1024.), px(640.))
        );
        // A screen that is smaller than the minimum: the window is the screen.
        assert_eq!(
            initial_window_size(size(px(1024.), px(600.)), None),
            size(px(1024.), px(600.))
        );
    }

    #[test]
    fn the_size_the_user_left_behind_is_used_and_kept_on_the_screen() {
        assert_eq!(
            initial_window_size(size(px(1920.), px(1080.)), Some((1000., 700.))),
            size(px(1000.), px(700.))
        );
        // A screen that is smaller than the remembered size: the window is
        // the screen.
        assert_eq!(
            initial_window_size(size(px(1280.), px(720.)), Some((1600., 1000.))),
            size(px(1280.), px(720.))
        );
    }

    #[test]
    fn a_closed_dialog_is_not_the_main_window() {
        // The main window is 7 and a dialog of a page is 9.
        assert!(!is_main_window(Some(7), 9));
    }

    #[test]
    fn the_closed_main_window_is_recognized() {
        assert!(is_main_window(Some(7), 7));
    }

    #[test]
    fn without_a_main_window_nothing_is_the_main_window() {
        // The window was closed already, so there is no main window left.
        assert!(!is_main_window(None, 7));
    }
}
