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

/// The main window of the application and the icon that keeps it alive.
#[derive(Default)]
struct TrayTarget {
    /// The main window, when it is open.
    window: Option<AnyWindowHandle>,
    /// Whether a main window is on its way. The window opens on a later turn
    /// of the loop, so its handle is not there yet; asking again would open a
    /// second one.
    opening: bool,
    /// The tray icon, so it lives as long as the application does.
    tray: Option<tray_icon::TrayIcon>,
    /// The size the main window has right now, in points.
    size: Option<(f32, f32)>,
    /// Watches the size of the main window. A subscription that is dropped
    /// stops watching, so it lives as long as the window does.
    bounds_observer: Option<gpui_kit::Subscription>,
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
    #[cfg(not(target_os = "macos"))]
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

/// Watches for the main window being closed.
///
/// When it closes, the handle is forgotten, so the next request opens a new
/// window instead of a dead one. On macOS the Dock icon goes away with the
/// window: the application turns into a menu bar tool until the window comes
/// back.
fn watch_window_closed(cx: &mut App) {
    cx.on_window_closed(|cx, window_id| {
        let target = cx.default_global::<TrayTarget>();
        // Only the main window matters; the dialogs of the pages are windows
        // of their own.
        let main = target
            .window
            .as_ref()
            .map(|handle| handle.window_id().as_u64());
        if !is_main_window(main, window_id.as_u64()) {
            return;
        }
        target.window = None;
        // The size the user left behind is kept for the next start.
        save_window_size(cx);
        hide_from_dock(cx);
        // Nothing shows the log of the core and its connections while the
        // window is closed: the readers stop and what they hold is dropped.
        crate::app::stop_window_readers(cx);
        crate::app::sync_core_stats(cx);
        // What only the window shows is forgotten as well, and the memory all
        // of it held is given back to the system a moment later.
        crate::app::forget_window_caches(cx);
        crate::memory::give_back_later();
    })
    .detach();
}

/// Whether the window that closed is the main window.
///
/// The pages open dialogs, which are windows of their own; closing one of
/// them must not take the main window's place in the tray.
fn is_main_window(main: Option<u64>, closed: u64) -> bool {
    main == Some(closed)
}

/// Takes the application out of the Dock (macOS).
///
/// The Dock icon belongs to the main window: with the window closed there is
/// nothing to show it for, so the application keeps only its menu bar icon.
/// Windows has no Dock, so there is nothing to do there.
fn hide_from_dock(cx: &mut App) {
    #[cfg(target_os = "macos")]
    cx.set_activation_policy(ActivationPolicy::Accessory);
    #[cfg(not(target_os = "macos"))]
    let _ = cx;
}

/// Puts the application back into the Dock (macOS) and brings it forward.
///
/// Switching back to a foreground application does not activate it, so the
/// activation is asked for as well; otherwise the menu bar of the application
/// may not appear until it is activated again.
fn show_in_dock(cx: &mut App) {
    #[cfg(target_os = "macos")]
    {
        cx.set_activation_policy(ActivationPolicy::Regular);
        cx.activate(true);
    }
    #[cfg(not(target_os = "macos"))]
    let _ = cx;
}

/// The smallest the main window can be: the pages with a table need the room,
/// and a table that is too short to show a few rows is of no use to anyone.
const MIN_WINDOW_WIDTH: f32 = 720.;
const MIN_WINDOW_HEIGHT: f32 = 640.;
/// The largest the window opens with, so it is not uselessly big on a 4K screen.
const MAX_WINDOW_WIDTH: f32 = 1600.;
const MAX_WINDOW_HEIGHT: f32 = 1000.;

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

/// The name the system calls the main window by.
///
/// The window draws its own frame ✓, so this name is not a decoration ✓: it
/// is what the task bar ✓, the window switcher ✓ and the screen readers ✓
/// call the window ✓, and without it they show an empty name ✓.
const WINDOW_TITLE: &str = "ClashHub";

/// The options of the main window, with the icon and the name of the
/// application.
fn window_options(cx: &App) -> WindowOptions {
    let bounds = cx.primary_display().map(|display| {
        let size = initial_window_size(display.bounds().size, ApplicationSettings::window_size(cx));
        WindowBounds::centered(None, size, cx)
    });
    WindowOptions {
        // The frame of the window is the one of the system ✓ (it draws the
        // buttons of the window ✓), and it needs a title ✓: a window without
        // one has no name in the task bar ✓. The name above the sidebar is
        // drawn by the program itself ✓ and is not this.
        titlebar: Some(TitlebarOptions {
            title: Some(SharedString::from(WINDOW_TITLE)),
            appears_transparent: false,
            traffic_light_position: None,
        }),
        icon: app_icon(),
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
    cx.default_global::<TrayTarget>().size =
        Some((f32::from(bounds.size.width), f32::from(bounds.size.height)));
}

/// Writes the size of the main window into the program configuration.
fn save_window_size(cx: &mut App) {
    let size = cx.default_global::<TrayTarget>().size;
    if let Some((width, height)) = size {
        ApplicationSettings::set_window_size(cx, width, height);
    }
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
fn app_icon() -> Option<std::sync::Arc<image::RgbaImage>> {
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
    watch_window_closed(cx);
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
                QUIT => {
                    save_window_size(cx);
                    // The core is stopped before the program leaves ✓, when
                    // the user says it should be ✓.
                    stop_the_core_at_quit(cx);
                    cx.quit();
                }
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
    open_main_window_and(cx, true);
}

/// The entity of the application, taken from the main window.
///
/// The panel is a window of its own, so it cannot ask its own window for the
/// application; the main window is the one that holds it.
fn app_entity(cx: &mut App) -> Option<Entity<crate::app::App>> {
    let handle = cx.default_global::<TrayTarget>().window?;
    let handle = handle.downcast::<gpui_kit::base::Root>()?;
    let root = handle.read(cx).ok()?;
    root.view().clone().downcast::<crate::app::App>().ok()
}

/// Whether the main window is open.
pub fn main_window_is_open(cx: &mut App) -> bool {
    cx.default_global::<TrayTarget>().window.is_some()
}

/// Opens the main window, or brings it to the front.
pub fn open_main_window(cx: &mut App) {
    open_main_window_and(cx, false);
}

/// Opens the main window, or brings it to the front, and marks the card of the
/// report when `mark_report` is set.
///
/// The window opens on a later turn of the loop: `open_window` hands back a
/// task, and the handle and the application arrive when that task is done. So
/// the window is asked for once, and what depends on it is done when the task
/// has finished.
fn open_main_window_and(cx: &mut App, mark_report: bool) {
    if let Some(handle) = cx.default_global::<TrayTarget>().window {
        // The window may be closed already; then a new one is opened.
        let alive = handle
            .update(cx, |_, window, _| window.activate_window())
            .is_ok();
        if alive {
            // The window is still there, but it may be behind another
            // application, and the application may still be a menu bar tool
            // from the last time the window was closed.
            show_in_dock(cx);
            if mark_report {
                if let Some(app) = app_entity(cx) {
                    app.update(cx, |app, cx| app.show_report(cx));
                }
            }
            return;
        }
    }
    // A window that is on its way has no handle yet.
    if cx.default_global::<TrayTarget>().opening {
        show_in_dock(cx);
        return;
    }
    // The Dock icon belongs to the window, so it comes back before the window
    // appears.
    show_in_dock(cx);
    cx.default_global::<TrayTarget>().opening = true;
    // The icon set was forgotten when the window was closed, so it is read
    // again for the pages.
    crate::features::icons::init(cx);
    let opening = gpui_kit::open_window(window_options(cx), cx, |window, cx| {
        let app = cx.new(crate::app::build);
        app.update(cx, |_, cx| {
            let observer =
                cx.observe_window_bounds(window, |_, window, cx| remember_window_size(window, cx));
            cx.default_global::<TrayTarget>().bounds_observer = Some(observer);
        });
        app
    });
    cx.spawn(async move |cx: &mut AsyncApp| match opening.await {
        Ok((handle, app)) => cx.update(|cx| {
            cx.default_global::<TrayTarget>().window = Some(handle);
            cx.default_global::<TrayTarget>().opening = false;
            crate::app::sync_core_stats(cx);
            if mark_report {
                app.update(cx, |app, cx| app.show_report(cx));
            }
        }),
        Err(error) => cx.update(|cx| {
            cx.default_global::<TrayTarget>().opening = false;
            crate::features::logging::error("app", &format!("主窗口没打开：{error}"));
        }),
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::{initial_window_size, is_a_click, is_main_window, needs_painting, opens_the_panel};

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
    use gpui_kit::{px, size};
    use tray_icon::{MouseButton, MouseButtonState};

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
