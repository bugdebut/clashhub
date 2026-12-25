//! The icon of the application in the menu bar (macOS) or the system tray
//! (Windows).
//!
//! The icon keeps the application alive when the main window is closed: the
//! window can be opened again from the menu of the icon, and the application
//! quits only when the user asks for it.
//!
//! On macOS the Dock icon belongs to the main window: closing the window takes
//! the icon out of the Dock as well, and opening the window brings it back.
//!
//! The artwork comes from `src/icon/` (the 猫头 icon pack) and is compiled into
//! the executable, so the application does not have to look for the files.

use std::time::Duration;

use gpui_kit::*;

use crate::features::application_config::ApplicationSettings;

/// The icon of the application.
const APP_ICON: &[u8] = include_bytes!("icon/macos/icons/icon_256x256.png");

/// The icon in the menu bar (macOS).
///
/// It is a template image: macOS draws it in the colour of the menu bar, so it
/// is black with an alpha channel and the system inverts it when needed.
const MENU_BAR_ICON: &[u8] = include_bytes!("icon/macos/menubar/CatHeadTemplate.png");

/// The id of the menu item that opens the main window.
const SHOW_WINDOW: &str = "show-window";

/// The id of the menu item that opens the panel.
const SHOW_PANEL: &str = "show-panel";

/// The id of the menu item that shows or hides the floating window.
const SHOW_FLOATING: &str = "show-floating";

/// The id of the menu item that quits the application.
const QUIT: &str = "quit";

/// The icon of the application in the menu bar (macOS) or the system tray,
/// and what it shows.
#[derive(Default)]
struct TrayTarget {
    /// The tray icon, so it lives as long as the application does.
    tray: Option<tray_icon::TrayIcon>,
    /// The two lines that were drawn on the icon of the menu bar the last time.
    ///
    /// The icon is drawn again only when these change: while the speed stays
    /// inside the same two lines the picture would be the very same picture,
    /// and drawing it again would cost the system's own redraw of the item for
    /// nothing. The floating window follows the same rule on the same samples.
    painted: Option<(String, String)>,
    /// Whether the screen was off the last time it was asked.
    ///
    /// Kept so the change goes into the log once instead of every second.
    screen_off: Option<bool>,
    /// Why the last picture of the speed could not be put on the icon.
    ///
    /// Kept so a failure that repeats with every sample goes into the log
    /// once, not every second.
    picture_error: Option<&'static str>,
}

impl Global for TrayTarget {}

/// Where the icon of the menu bar is, in physical pixels.
///
/// The panel of the icon is placed under it, so it asks the icon itself.
pub fn icon_rect(cx: &mut App) -> Option<tray_icon::Rect> {
    cx.default_global::<TrayTarget>()
        .tray
        .as_ref()
        .and_then(|tray| tray.rect())
}

/// How many physical pixels a point is on the display of the menu bar.
///
/// The place of the icon comes in physical pixels, so whoever wants to put
/// something there (the panel) needs the scale to turn it into points.
pub fn icon_scale() -> f32 {
    #[cfg(target_os = "macos")]
    {
        menu_bar_scale().unwrap_or(1.0)
    }
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::UI::HiDpi::GetDpiForSystem;
        // The tray icon of Windows hands its place over in physical pixels,
        // while the windows and the panel are placed in points: the DPI of
        // the system tells how many pixels a point is on the primary display.
        let dpi = unsafe { GetDpiForSystem() };
        if dpi >= 48 {
            dpi as f32 / 96.0
        } else {
            1.0
        }
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        1.0
    }
}

/// The scale of the display the menu bar is on.
///
/// The screen is asked through the runtime: the bindings of AppKit are not a
/// dependency of the program, and the scale is the only thing needed from it.
#[cfg(target_os = "macos")]
fn menu_bar_scale() -> Option<f32> {
    use objc2::msg_send;
    use objc2::runtime::{AnyClass, AnyObject};

    let class = AnyClass::get(c"NSScreen")?;
    let screen: *mut AnyObject = unsafe { msg_send![class, mainScreen] };
    if screen.is_null() {
        return None;
    }
    let scale: f64 = unsafe { msg_send![screen, backingScaleFactor] };
    (scale > 0.0).then_some(scale as f32)
}

/// Stops the core and the service when the program quits ✓, if the user
/// asked for that ✓.
///
/// Both go away ✓: the service is told to quit ✓ — it stops the core it runs ✓
/// and then stops itself ✓ — and the core the program started itself ✓ is
/// stopped directly ✓ (that process belongs to the program ✓).
///
/// Every step is bounded ✓ (the core waits a few seconds at the most ✓), so
/// the program does not hang at quit ✓. A failure goes into the log ✓: the
/// program is quitting ✓, so there is no window to show it in ✓.
fn stop_the_core_at_quit(cx: &mut App) {
    if !ApplicationSettings::stop_core_on_quit(cx) {
        return;
    }
    let data_dir = match crate::features::core_manager::app_data_dir() {
        Ok(path) => path,
        Err(error) => {
            crate::features::logging::warn("core", &format!("退出前找不到数据目录：{error}"));
            return;
        }
    };
    // A core the service runs ✓ is of root ✓, so the program cannot stop it ✓
    // — the service does ✓. The service is told to quit ✓: it stops the core
    // that is written in the record ✓ and then goes away itself ✓, so neither
    // the core nor the service is left behind ✓.
    if crate::features::core_service::is_running(&data_dir) {
        // The command is sent on a thread of its own ✓ and the wait is short ✓:
        // the program must not hang while it is quitting ✓. The service stops
        // the core first ✓ and answers then ✓, so the core is stopped long
        // before the wait is over ✓.
        let (tx, rx) = std::sync::mpsc::channel::<Result<(), String>>();
        std::thread::spawn(move || {
            let _ = tx.send(crate::features::core_service::send(&data_dir, "quit"));
        });
        match rx.recv_timeout(Duration::from_secs(10)) {
            Ok(Ok(())) => crate::features::logging::info("core", "退出前停了内核和内核服务"),
            Ok(Err(error)) => {
                crate::features::logging::warn("core", &format!("退出前停内核服务失败：{error}"))
            }
            Err(_) => {
                crate::features::logging::warn("core", "退出前内核服务没有及时回答，内核可能还在跑")
            }
        }
    }
    // The core the program started itself ✓.
    let executable = match crate::features::core_manager::mihomo_path() {
        Ok(path) => path,
        Err(error) => {
            crate::features::logging::warn("core", &format!("退出前找不到内核：{error}"));
            return;
        }
    };
    let pid_path = match crate::features::core_manager::pid_path() {
        Ok(path) => path,
        Err(error) => {
            crate::features::logging::warn("core", &format!("退出前找不到内核的记录：{error}"));
            return;
        }
    };
    match crate::features::core_manager::process::stop_recorded(
        &executable,
        &pid_path,
        Duration::from_secs(5),
    ) {
        Ok(true) => crate::features::logging::info("core", "退出前停了内核"),
        // Nothing was running ✓: there is nothing to say about it ✓.
        Ok(false) => {}
        Err(error) => crate::features::logging::warn("core", &format!("退出前停内核失败：{error}")),
    }
}

/// The icon of the application, as the window shows it.
pub(crate) fn app_icon() -> Option<std::sync::Arc<image::RgbaImage>> {
    decode(APP_ICON).map(std::sync::Arc::new)
}

/// The picture of an icon, as the tray wants it.
fn tray_icon() -> Option<tray_icon::Icon> {
    let bytes = if cfg!(target_os = "macos") {
        MENU_BAR_ICON
    } else {
        APP_ICON
    };
    let image = decode(bytes)?;
    let (width, height) = (image.width(), image.height());
    tray_icon::Icon::from_rgba(image.as_raw().clone(), width, height).ok()
}

/// Decodes a picture of an icon.
fn decode(bytes: &[u8]) -> Option<image::RgbaImage> {
    Some(image::load_from_memory(bytes).ok()?.to_rgba8())
}

/// Puts the icon of the application in the Dock (macOS).
///
/// Without a bundle of its own, the application has no icon of its own, so the
/// Dock is given one here.
///
/// The Dock icon of a bundled application comes from its `Info.plist`; this
/// only covers the bare executable. `setDockIcon:` is gone from the system, so
/// the public setter `setApplicationIconImage:` (macOS 11 and later) is used.
#[cfg(target_os = "macos")]
pub fn set_application_icon() {
    use objc2::msg_send;
    use objc2::runtime::{AnyClass, AnyObject};
    use objc2_foundation::{NSBundle, NSData};

    // A bundled application already has its icon: the bundle knows best.
    if NSBundle::mainBundle().bundleIdentifier().is_some() {
        return;
    }

    let Some(class) = AnyClass::get(c"NSApplication") else {
        return;
    };
    // The setter is an instance method, so the instance methods are the ones
    // to look at. A class method of the same name would not be it.
    if class
        .instance_method(objc2::sel!(setApplicationIconImage:))
        .is_none()
    {
        return;
    }
    // AppKit reads the picture from its bytes, so no file is written.
    let data = NSData::with_bytes(APP_ICON);
    unsafe {
        let Some(image_class) = AnyClass::get(c"NSImage") else {
            return;
        };
        let allocated: &AnyObject = msg_send![image_class, alloc];
        let image: &AnyObject = msg_send![allocated, initWithData: &*data];
        if std::ptr::eq(image, std::ptr::null::<AnyObject>()) {
            return;
        }
        let application: &AnyObject = msg_send![class, sharedApplication];
        let () = msg_send![application, setApplicationIconImage: image];
    }
}

/// Puts the icon of the application in the Dock (macOS).
#[cfg(not(target_os = "macos"))]
pub fn set_application_icon() {}

/// Sets the tray icon up.
///
/// Returns whether the icon is there: when it is not, the application quits with
/// the main window, as it did before.
pub fn install(cx: &mut App) -> bool {
    let Some(icon) = tray_icon() else {
        return false;
    };
    let menu = build_menu();
    let builder = tray_icon::TrayIconBuilder::new().with_menu(Box::new(menu));
    // The menu bar icon is a template image, so macOS draws it in the colour
    // of the menu bar. The other systems have no menu bar: the icon is used as
    // it is.
    #[cfg(target_os = "macos")]
    let builder = builder.with_icon_templated(icon);
    #[cfg(not(target_os = "macos"))]
    let builder = builder.with_icon(icon);
    let built = builder
        .with_menu_on_left_click(false)
        .with_menu_on_right_click(true)
        .with_tooltip("ClashHub")
        .build();
    let Ok(tray) = built else {
        return false;
    };
    // The icon has to live as long as the application does.
    let target = cx.default_global::<TrayTarget>();
    target.tray = Some(tray);
    // The state of the screen is taken now, so the first question about it
    // answers the same thing and writes nothing into the log.
    target.screen_off = Some(crate::screen::is_asleep());
    watch_events(cx);
    watch_the_speed(cx);
    true
}

/// Looks every few seconds whether the traffic has to be read, and paints the
/// speed on the icon of the menu bar.
///
/// The icon is drawn when a sample of the traffic arrives, so this does not
/// have to wake the program for it. What is left for this is what that path
/// does not cover: the switch that was just turned on, and a window that was
/// closed in a way the program did not see.
fn watch_the_speed(cx: &mut App) {
    cx.spawn(async move |cx: &mut AsyncApp| loop {
        cx.background_executor().timer(Duration::from_secs(5)).await;
        cx.update(|cx: &mut App| {
            crate::app::sync_core_stats(cx);
            paint_the_speed(cx);
        });
    })
    .detach();
}

/// Whether the screen the menu bar is on is off right now.
///
/// Nothing drawn while the screen is off is ever seen, and every drawing is
/// paid for; this is where most of the energy of a program that only shows the
/// speed in the menu bar goes. The change is written into the log once, not
/// every second: a screen that is wrongly taken for off would freeze the speed
/// in the menu bar, so there has to be something to look at from outside.
fn the_screen_is_off(cx: &mut App) -> bool {
    let off = crate::screen::is_asleep();
    let target = cx.default_global::<TrayTarget>();
    if target.screen_off != Some(off) {
        target.screen_off = Some(off);
        crate::features::logging::info(
            "tray",
            if off {
                "屏幕关着，菜单栏测速先不画"
            } else {
                "屏幕亮了，菜单栏测速接着画"
            },
        );
    }
    off
}

/// Whether the icon of the menu bar has to be drawn again.
///
/// `painted` is what was drawn the last time and `labels` what would be drawn
/// now: the same two lines mean the same picture, so there is nothing to do.
/// There is no wait between two drawings: the floating window decides the same
/// way on the same samples, and the two have to show the same numbers at the
/// same time.
fn needs_painting(painted: Option<&(String, String)>, labels: &(String, String)) -> bool {
    painted != Some(labels)
}

/// Draws the speed on the icon of the menu bar.
///
/// The icon of the menu bar is a picture with the speed on it, so it has to be
/// drawn again whenever the two lines on it change — and drawing it is not
/// cheap: one new status item picture costs the system about seven
/// milliseconds, however small the picture is. So nothing is drawn when the
/// setting is off, when the screen is off and nothing would be seen, or when
/// the two lines are the ones already there. It is called with the same
/// samples the floating window is written on, so the two show the same numbers
/// at the same time. When the system has no font to draw the letters with,
/// nothing is drawn either: the plain icon of the application stays in the
/// menu bar then.
pub fn paint_the_speed(cx: &mut App) {
    // Only the host has the icon of the menu bar; the main-window process
    // keeps the stats for its pages and paints nothing on a tray.
    if cx.default_global::<TrayTarget>().tray.is_none() {
        return;
    }
    if !ApplicationSettings::menu_bar_speed(cx) {
        return;
    }
    // A picture drawn while the screen is off is never seen, and the system
    // charges the same price for it as for one that is.
    if the_screen_is_off(cx) {
        return;
    }
    let (up, down) = traffic(cx);
    let labels = crate::menu_bar_speed::labels(up, down);
    let due = {
        let target = cx.default_global::<TrayTarget>();
        needs_painting(target.painted.as_ref(), &labels)
    };
    if !due {
        return;
    }
    draw_the_speed(cx, &labels);
}

/// Draws the two lines on the icon of the menu bar and puts the picture on it.
///
/// Everything of one update — drawing the picture, wrapping its pixels into a
/// bitmap and an image, and handing the image to the button — happens inside
/// one autorelease pool. The objects AppKit makes along the way are released
/// only when the pool is drained, and without a pool of its own this path grew
/// by about 34 KB for every update
/// (`docs/plans/menu-bar-icon-objc-bench.md`).
///
/// What was drawn is recorded only once the system took the picture: a drawing
/// that failed is tried again with the next sample instead of being taken for
/// done.
#[cfg(target_os = "macos")]
fn draw_the_speed(cx: &mut App, labels: &(String, String)) {
    let Some(tray) = cx.default_global::<TrayTarget>().tray.as_ref() else {
        return;
    };
    let result = objc2::rc::autoreleasepool(|_| {
        let Some(picture) = crate::menu_bar_speed::render(labels) else {
            return Err("找不到可画的字体");
        };
        set_menu_bar_picture(tray, &picture)
    });
    let target = cx.default_global::<TrayTarget>();
    match result {
        Ok(()) => {
            if target.painted.is_none() {
                crate::features::logging::info("tray", "菜单栏测速图标已画上（objc 直设 NSImage）");
            }
            if let Some(reason) = target.picture_error.take() {
                crate::features::logging::info(
                    "tray",
                    &format!("菜单栏测速图标又能画了（之前：{reason}）"),
                );
            }
            target.painted = Some(labels.clone());
        }
        Err(reason) => {
            if target.picture_error != Some(reason) {
                target.picture_error = Some(reason);
                crate::features::logging::warn("tray", &format!("菜单栏测速图标没画上：{reason}"));
            }
        }
    }
}

/// The tallest the picture of an icon is drawn, in points.
///
/// The system draws an icon of the menu bar at most 22 points tall; a taller
/// picture is scaled down in proportion, the way the tray scales the icon it is
/// given.
#[cfg(target_os = "macos")]
const MAX_ICON_HEIGHT: f64 = 22.0;

/// Puts a picture on the button of the icon in the menu bar.
///
/// The pixels go straight into an `NSImage` built out of a bitmap: going
/// through [`tray_icon::Icon`] would turn them into a PNG first and have the
/// system read the PNG back, which costs about a millisecond more for every
/// update (`docs/plans/menu-bar-icon-objc-bench.md`). The caller is inside an
/// autorelease pool.
///
/// The system may change the width of the item with the picture, and the
/// clicks of the icon are forwarded by the sub view the tray added to the
/// button: that view is made as large as the button after every new picture,
/// the way the tray does after a picture of its own, or the right part of a
/// wider icon would not be clickable. Fails with the reason the picture could
/// not be put on the button.
#[cfg(target_os = "macos")]
fn set_menu_bar_picture(
    tray: &tray_icon::TrayIcon,
    picture: &image::RgbaImage,
) -> Result<(), &'static str> {
    use objc2::AllocAnyThread;
    use objc2_app_kit::{NSBitmapImageRep, NSCellImagePosition, NSDeviceRGBColorSpace, NSImage};
    use objc2_foundation::{MainThreadMarker, NSInteger, NSSize};

    let Some(mtm) = MainThreadMarker::new() else {
        return Err("不在主线程上");
    };
    let Some(item) = tray.ns_status_item() else {
        return Err("找不到菜单栏的状态栏项");
    };
    let Some(button) = item.button(mtm) else {
        return Err("状态栏项上没有按钮");
    };
    let width = picture.width() as NSInteger;
    let height = picture.height() as NSInteger;
    let bytes = picture.as_raw();
    // SAFETY: the planes are empty, so the bitmap keeps a buffer of its own,
    // and the pixels are copied into it below after it was made for them:
    // four bytes for each of the pixels the bitmap was told about.
    let Some(bitmap) = (unsafe {
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(),
            std::ptr::null_mut(),
            width,
            height,
            8,
            4,
            true,
            false,
            NSDeviceRGBColorSpace,
            width * 4,
            32,
        )
    }) else {
        return Err("位图没建出来");
    };
    // SAFETY: the buffer of the bitmap holds four bytes for every pixel, and
    // the picture holds one four-byte pixel for each of them too.
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), bitmap.bitmapData(), bytes.len());
    }
    let scale = (MAX_ICON_HEIGHT / height as f64).min(1.0);
    let image = NSImage::initWithSize(
        NSImage::alloc(),
        NSSize::new(width as f64 * scale, height as f64 * scale),
    );
    image.addRepresentation(&bitmap);
    image.setTemplate(true);
    button.setImage(Some(&image));
    button.setImagePosition(NSCellImagePosition::ImageLeft);
    let frame = button.frame();
    for subview in button.subviews().iter() {
        subview.setFrame(frame);
    }
    Ok(())
}

/// The other systems show no speed on the icon of the tray.
#[cfg(not(target_os = "macos"))]
fn draw_the_speed(_cx: &mut App, _labels: &(String, String)) {}

/// Puts the plain icon of the application back on the tray.
///
/// The icon of the menu bar carries the speed while the setting is on; when
/// it is turned off, the plain icon comes back. On macOS the plain icon goes
/// through the same path as the speed: the pixels of the icon on the button,
/// in a pool of its own.
pub fn restore_the_icon(cx: &mut App) {
    let Some(tray) = cx.default_global::<TrayTarget>().tray.as_ref() else {
        return;
    };
    #[cfg(target_os = "macos")]
    if let Some(picture) = decode(MENU_BAR_ICON) {
        if let Err(reason) = objc2::rc::autoreleasepool(|_| set_menu_bar_picture(tray, &picture)) {
            crate::features::logging::warn("tray", &format!("菜单栏的纯图标没放回去：{reason}"));
        }
    }
    #[cfg(not(target_os = "macos"))]
    if let Some(icon) = tray_icon() {
        let _ = tray.set_icon(Some(icon));
    }
    // The plain icon is there now, so the next speed is drawn at once: what was
    // recorded belongs to a picture that is no longer in the menu bar.
    let target = cx.default_global::<TrayTarget>();
    target.painted = None;
    target.picture_error = None;
}

/// The traffic of the core at this moment, in bytes per second.
fn traffic(cx: &mut App) -> (u64, u64) {
    let reader = cx.default_global::<crate::features::core_stats::StatsReader>();
    match reader.state.traffic.last() {
        Some(traffic) => (traffic.up, traffic.down),
        None => (0, 0),
    }
}

/// The menu of the tray icon.
fn build_menu() -> tray_icon::menu::Menu {
    use tray_icon::menu::{Menu, MenuItem};

    let menu = Menu::new();
    let show = MenuItem::with_id(SHOW_WINDOW, "显示主窗口", true, None);
    let panel = MenuItem::with_id(SHOW_PANEL, "显示面板", true, None);
    let floating = MenuItem::with_id(SHOW_FLOATING, "状态浮窗", true, None);
    let quit = MenuItem::with_id(QUIT, "退出", true, None);
    let _ = menu.append(&show);
    let _ = menu.append(&panel);
    let _ = menu.append(&floating);
    let _ = menu.append(&quit);
    menu
}

/// Watches the events of the tray icon and of its menu.
///
/// The events arrive on threads of their own: one waits for the menu and one
/// for the icon, each blocked on its own queue. Nothing wakes the program
/// while nothing happens; an event is handed to the application as it comes.
fn watch_events(cx: &mut App) {
    use futures::channel::mpsc::unbounded;
    use futures::StreamExt as _;

    let (sender, mut receiver) = unbounded::<Event>();
    let menu = sender.clone();
    std::thread::spawn(move || loop {
        match tray_icon::menu::MenuEvent::receiver().recv() {
            Ok(event) => {
                if menu.unbounded_send(Event::Menu(event)).is_err() {
                    return;
                }
            }
            Err(_) => return,
        }
    });
    std::thread::spawn(move || loop {
        match tray_icon::TrayIconEvent::receiver().recv() {
            Ok(event) => {
                if sender.unbounded_send(Event::Icon(event)).is_err() {
                    return;
                }
            }
            Err(_) => return,
        }
    });
    cx.spawn(async move |cx: &mut AsyncApp| {
        while let Some(event) = receiver.next().await {
            cx.update(|cx: &mut App| act_on(event, cx));
        }
    })
    .detach();
}

/// What the icon of the menu bar sent.
enum Event {
    /// An item of the menu was picked.
    Menu(tray_icon::menu::MenuEvent),
    /// The icon itself was clicked.
    Icon(tray_icon::TrayIconEvent),
}

/// Does what the event says.
fn act_on(event: Event, cx: &mut App) {
    match event {
        Event::Menu(event) => {
            let id = event.id().as_ref().to_string();
            match id.as_str() {
                SHOW_WINDOW => open_main_window(cx),
                SHOW_PANEL => crate::panel::toggle(cx),
                SHOW_FLOATING => crate::floating_window::toggle(cx),
                QUIT => quit_the_program(cx),
                _ => {}
            }
        }
        Event::Icon(tray_icon::TrayIconEvent::Click {
            button,
            button_state,
            ..
        }) => {
            if opens_the_panel(button, button_state) {
                // Clicking the icon opens the panel with the report of the
                // address, the traffic and the memory.
                crate::panel::toggle(cx);
            }
        }
        Event::Icon(_) => {}
    }
}

/// Whether the click on the icon should be acted on.
///
/// macOS reports the click twice: once when the button goes down and once when
/// it comes up. Acting on both would open the panel and close it right away,
/// so only the click when the button comes up counts.
fn is_a_click(button_state: tray_icon::MouseButtonState) -> bool {
    button_state == tray_icon::MouseButtonState::Up
}

/// Whether a click on the icon opens the panel.
///
/// Only the left button does. The right button belongs to the menu of the
/// icon: a panel that opens on top of it takes the menu away, so the menu
/// could not be used at all.
fn opens_the_panel(
    button: tray_icon::MouseButton,
    button_state: tray_icon::MouseButtonState,
) -> bool {
    button == tray_icon::MouseButton::Left && is_a_click(button_state)
}

/// Opens the main window on the overview and points at the card of the report.
///
/// The panel of the menu bar icon calls this: clicking the report there opens
/// the main window, and the card of the report on the overview is marked, so
/// the user sees where the report is.
pub fn show_report(cx: &mut App) {
    crate::window_process::open_or_focus(cx, true);
}

/// Opens the main window, or brings it to the front.
///
/// The window lives in a process of its own, so the host asks the child — or
/// starts it when it is not running.
pub fn open_main_window(cx: &mut App) {
    crate::window_process::open_or_focus(cx, false);
}

/// Puts the settings that changed in the window process into the tray.
///
/// The window process saves the configuration and tells the host; the host
/// calls this after it read the file again. In the window process there is no
/// tray to put in step.
pub fn apply_settings(cx: &mut App) {
    if crate::role::is_window_process() {
        return;
    }
    if ApplicationSettings::menu_bar_speed(cx) {
        paint_the_speed(cx);
    } else {
        restore_the_icon(cx);
    }
}

/// Quits the whole program.
///
/// The main-window process is told to stop, the core is stopped when the user
/// asked for that, and the host leaves. The tray menu and the window process
/// (macOS Cmd+Q or the Dock menu) both come through here.
pub fn quit_the_program(cx: &mut App) {
    crate::window_process::request_quit(cx);
    stop_the_core_at_quit(cx);
    cx.quit();
}

#[cfg(test)]
mod tests {
    use super::{is_a_click, needs_painting, opens_the_panel};

    /// The icon is drawn for the first time and again only when one of the two
    /// lines changes: on the same samples the floating window decides the same
    /// way, so the two show the same numbers at the same time.
    #[test]
    fn the_icon_is_drawn_again_only_when_the_lines_changed() {
        let quiet = ("0B".to_string(), "0B".to_string());
        let up = ("1.0K".to_string(), "0B".to_string());
        let down = ("0B".to_string(), "1.0K".to_string());

        assert!(needs_painting(None, &quiet), "第一次要画");
        assert!(
            !needs_painting(Some(&quiet), &quiet),
            "两行字一样，图就是同一张，不用画"
        );
        assert!(needs_painting(Some(&quiet), &up), "上行变了，要画");
        assert!(needs_painting(Some(&up), &down), "下行变了，要画");
    }
    use tray_icon::{MouseButton, MouseButtonState};

    #[test]
    fn only_the_left_button_opens_the_panel() {
        // The right button belongs to the menu of the icon.
        assert!(opens_the_panel(MouseButton::Left, MouseButtonState::Up));
        assert!(!opens_the_panel(MouseButton::Right, MouseButtonState::Up));
        assert!(!opens_the_panel(MouseButton::Middle, MouseButtonState::Up));
    }

    #[test]
    fn the_left_button_going_down_does_not_open_the_panel() {
        assert!(!opens_the_panel(MouseButton::Left, MouseButtonState::Down));
    }

    #[test]
    fn a_click_counts_when_the_button_comes_up() {
        assert!(is_a_click(MouseButtonState::Up));
    }

    #[test]
    fn a_click_does_not_count_when_the_button_goes_down() {
        // macOS reports the click twice; acting on the one when the button
        // goes down would open the panel and close it right away.
        assert!(!is_a_click(MouseButtonState::Down));
    }
}
