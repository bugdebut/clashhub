//! The floating window on the systems where it is a window of the framework.
//!
//! On macOS the window is a window of the system instead (`mac.rs`): a new
//! picture of that one costs about a tenth of a millisecond, where a new
//! picture of a window of the framework costs six, and the size of the window
//! hardly matters — the price is the new picture, not the drawing.

use std::time::{Duration, Instant};

use gpui_kit::base::StyledExt as _;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;

use super::{
    place_in, refresh_report, speed_text, EMPTY_SQUARE_ALPHA, GAP, HEIGHT, PADDING, RATE_FONT,
    SQUARE_ALPHA, WIDTH, WINDOW_TITLE,
};
use crate::features::application_config::ApplicationSettings;
use crate::features::core_stats::StatsReader;
use crate::features::ipok::IpReportState;
use crate::pages::components::core_charts;
use crate::pages::components::ip_report;

#[cfg(not(target_os = "windows"))]
use super::other::{
    apply_display_fix, fit_to_display, put_back_on_screen, raise, remove_shadow,
    state_of_the_floating_window, Drag,
};
#[cfg(target_os = "windows")]
use super::windows::{
    apply_display_fix, fit_to_display, put_back_on_screen, raise, remove_shadow,
    state_of_the_floating_window, Drag,
};

/// How often the window asks where the pointer is while it is dragged.
const DRAG_INTERVAL: Duration = Duration::from_millis(16);
/// How often the floating window is looked at.
///
/// The window is a note on the desktop ✓: it stays on the screen ✓, whatever
/// the main window does ✓. The system can hide a window on its own ✓, so the
/// program looks once a second ✓ and puts it back if it is gone ✓.
const WATCH_INTERVAL: Duration = Duration::from_millis(1000);

/// The floating window and the drag of it.
#[derive(Default)]
struct FloatingTarget {
    /// The window of the floating window, when it is open.
    window: Option<AnyWindowHandle>,
    /// Whether a floating window is on its way. The window opens on a later
    /// turn of the loop, so its handle is not there yet; asking again would
    /// open a second one.
    opening: bool,
    /// Whether the pointer is down on the window.
    dragging: bool,
    /// The task that moves the window while the pointer is down.
    drag: Option<Task<()>>,
    /// The task that looks at the window once a second.
    ///
    /// It belongs to the window: it is dropped when the window is closed ✓,
    /// and dropping it stops it ✓.
    watch: Option<Task<()>>,
    /// Where the window was the last time it was moved, in points.
    last_position: Option<(f32, f32)>,
    /// When the pointer was pressed on the window the last time, and where.
    last_press: Option<(Instant, Point<Pixels>)>,
}

impl Global for FloatingTarget {}

/// Whether the floating window is open.
pub fn is_open(cx: &mut App) -> bool {
    cx.default_global::<FloatingTarget>().window.is_some()
}

/// Closes the floating window.
pub fn close(cx: &mut App) {
    let handle = cx.default_global::<FloatingTarget>().window.take();
    if let Some(handle) = handle {
        let _ = handle.update(cx, |_, window, _| window.remove_window());
    }
    // The task that looks at the window is dropped ✓, so it stops ✓.
    cx.default_global::<FloatingTarget>().watch = None;
}

/// Opens the floating window.
pub fn open(cx: &mut App) {
    if is_open(cx) || cx.default_global::<FloatingTarget>().opening {
        return;
    }
    let options = WindowOptions {
        // A window that floats above the other windows. On Windows the
        // framework gives this kind of window the topmost style, so it stays
        // above the other programs without a line of code here.
        kind: WindowKind::PopUp,
        window_bounds: Some(WindowBounds::Windowed(bounds(cx))),
        // The window draws its own frame, so the title bar of the system is
        // transparent and the traffic lights are moved out of the way.
        titlebar: Some(TitlebarOptions {
            title: Some(SharedString::from(WINDOW_TITLE)),
            appears_transparent: true,
            traffic_light_position: Some(point(px(-100.), px(-100.))),
        }),
        window_background: WindowBackgroundAppearance::Transparent,
        // The window does not take the focus: it is a note on the desktop,
        // not something the user works in.
        focus: false,
        show: true,
        is_resizable: false,
        is_movable: false,
        // The window is a note on the desktop ✓: it is not minimized ✓,
        // so it never goes into the place of the minimized windows ✓.
        is_minimizable: false,
        ..WindowOptions::default()
    };
    cx.default_global::<FloatingTarget>().opening = true;
    // The window is opened without the root of the component kit ✓: that
    // root paints the background of the theme over the whole window ✓, and
    // then the transparency of the floating window would not be seen ✓.
    let opening = cx.open_window(options, |_window, cx| {
        let view: Entity<FloatingView> = cx.new(|_| FloatingView);
        view
    });
    // The window opens on a later turn of the loop: the handle arrives with
    // the task `open_window` hands back.
    cx.spawn(async move |cx: &mut AsyncApp| match opening.await {
        Ok(handle) => cx.update(|cx| {
            cx.default_global::<FloatingTarget>().window = Some(handle.into());
            cx.default_global::<FloatingTarget>().opening = false;
            // On macOS the window of the system has to be lifted above the
            // other programs by hand.
            raise();
            // The floating window is a note on the desktop: no shadow, and
            // nothing behind it but the desktop itself ✓.
            remove_shadow();
            // The window is looked at from now on ✓, so it is put back if
            // the system takes it away ✓.
            start_watch(cx);
            // The score of the address is asked for when the window opens ✓.
            refresh_report(cx);
            crate::app::sync_core_stats(cx);
        }),
        Err(error) => cx.update(|cx| {
            cx.default_global::<FloatingTarget>().opening = false;
            crate::features::logging::error("float", &format!("浮窗没打开：{error}"));
        }),
    })
    .detach();
}

/// Looks at the floating window once a second.
///
/// The window is a note on the desktop ✓: it stays on the screen ✓,
/// whatever the main window does ✓ — the main window can be minimized ✓
/// and closed ✓, and the note stays ✓. The system can hide a window of its
/// own accord ✓, so the program looks once a second ✓ and puts it back if
/// it is gone ✓.
///
/// The task belongs to the window ✓: closing the window drops it ✓, and
/// dropping it stops it ✓.
fn start_watch(cx: &mut App) {
    let task = cx.spawn(async move |cx: &mut AsyncApp| loop {
        cx.background_executor().timer(WATCH_INTERVAL).await;
        cx.update(keep_on_screen);
        // The fix runs outside the update ✓: the window procedure it sends to
        // borrows the program again ✓, and the borrow is free only here ✓.
        apply_display_fix();
    });
    cx.default_global::<FloatingTarget>().watch = Some(task);
}

/// Puts the floating window back on the screen if it is not there.
///
/// A window the user closed ✓ is not put back ✓, and a program the user hid
/// on purpose ✓ (`Cmd-H` ✓) is left alone ✓.
fn keep_on_screen(cx: &mut App) {
    if !is_open(cx) {
        return;
    }
    // The floating window follows the DPI of the display it is on ✓: the
    // framework does that when the system says so ✓, and the window is looked
    // at once a second for the times that message does not arrive ✓. The drag
    // itself lets the system follow the pointer from display to display ✓.
    if !cx.default_global::<FloatingTarget>().dragging {
        let handle = cx.default_global::<FloatingTarget>().window;
        if let Some(scale) =
            handle.and_then(|handle| handle.update(cx, |_, window, _| window.scale_factor()).ok())
        {
            fit_to_display(scale);
        }
    }
    // What the system says about the window ✓: whether it was minimized ✓,
    // whether it is on the screen ✓, and whether the program itself is
    // hidden ✓.
    let Some((miniaturized, visible, app_hidden)) = state_of_the_floating_window() else {
        return;
    };
    if !super::has_to_be_put_back(miniaturized, visible, app_hidden) {
        return;
    }
    put_back_on_screen(miniaturized);
    crate::features::logging::info("float", "浮窗不在屏幕上了，放回去了");
}

/// Where the floating window goes: where the user left it, or the top right
/// corner of the display.
fn bounds(cx: &App) -> Bounds<Pixels> {
    let size = Size::new(px(WIDTH), px(HEIGHT));
    let Some(display) = cx.primary_display().map(|display| display.bounds()) else {
        return Bounds::new(point(px(0.), px(0.)), size);
    };
    let (x, y) = place_in(
        ApplicationSettings::floating_window_position(cx),
        f32::from(display.left()),
        f32::from(display.top()),
        f32::from(display.size.width),
        f32::from(display.size.height),
    );
    Bounds::new(point(px(x), px(y)), size)
}

/// Whether the pointer was pressed a second time in a row.
///
/// Two presses close together open the main window ✓; a press that comes
/// later, or somewhere else, is the start of a drag ✓.
fn is_a_second_press(position: Point<Pixels>, cx: &mut App) -> bool {
    const INTERVAL: Duration = Duration::from_millis(400);
    /// How far apart two presses may be and still be a double one.
    const SLOP: f64 = 8.0;
    let now = Instant::now();
    let last = cx.default_global::<FloatingTarget>().last_press;
    let second = match last {
        Some((time, place)) => {
            now.duration_since(time) <= INTERVAL && (position - place).magnitude() <= SLOP
        }
        None => false,
    };
    cx.default_global::<FloatingTarget>().last_press = Some((now, position));
    second
}

/// The content of the floating window.
struct FloatingView;

impl Render for FloatingView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let report = cx.default_global::<IpReportState>().clone();
        let stats = cx.default_global::<StatsReader>().state.clone();
        let opacity = ApplicationSettings::floating_window_opacity(cx) as f32 / 100.0;

        // The traffic of the moment: the last sample of the core.
        let (up, down) = match stats.traffic.last() {
            Some(traffic) => (traffic.up, traffic.down),
            None => (0, 0),
        };

        div()
            .id(SharedString::from("floating-window"))
            .flex()
            .items_center()
            .gap(px(GAP))
            .px(px(PADDING))
            .py(px(6.))
            // The root of the component kit is not used here ✓, so the
            // window sets the font of the theme on its own ✓.
            .font_family(cx.theme().font_family.clone())
            // The transparency of the window is the transparency of its
            // background; the text fades with it.
            .bg(Hsla {
                a: opacity,
                ..cx.theme().background
            })
            .rounded(px(10.))
            .on_mouse_down(MouseButton::Left, |event, window, cx| {
                // Two presses in a row open the main window. The framework
                // does not say how many times the pointer was pressed, so it
                // is counted here.
                if is_a_second_press(event.position, cx) {
                    crate::tray::open_main_window(cx);
                    return;
                }
                start_drag(window, cx);
            })
            // A right click opens the panel of the menu bar icon, or closes it
            // when it is open already.
            .on_mouse_down(MouseButton::Right, |_, _, cx| crate::panel::toggle(cx))
            .on_mouse_up(MouseButton::Left, |_, _, cx| stop_drag(cx))
            .child(score_view(&report, opacity, cx))
            // The two rates are one above the other: the window stays narrow
            // that way, and the score keeps its size ✓.
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap(px(1.))
                    .child(rate_view(
                        "↑",
                        up,
                        core_charts::upload_color(cx),
                        opacity,
                        cx,
                    ))
                    .child(rate_view(
                        "↓",
                        down,
                        core_charts::download_color(cx),
                        opacity,
                        cx,
                    )),
            )
            .into_any_element()
    }
}

/// The score of the address, in a small square.
///
/// The circle of the report is too big for a window this small, so the
/// score is written in a small square of its own ✓. The colour says how
/// good the score is ✓.
fn score_view(report: &IpReportState, opacity: f32, cx: &mut Context<FloatingView>) -> AnyElement {
    let Some(report) = report.report.as_ref() else {
        return div()
            .flex()
            .items_center()
            .justify_center()
            .size(px(24.))
            // The square keeps its size, even when the window is narrow ✓.
            .flex_shrink_0()
            .rounded(px(6.))
            .bg(Hsla {
                a: EMPTY_SQUARE_ALPHA * opacity,
                ..cx.theme().muted_foreground
            })
            .text_xs()
            .text_color(Hsla {
                a: opacity,
                ..cx.theme().muted_foreground
            })
            .child("—")
            .into_any_element();
    };
    let color = match report.score {
        Some(score) => ip_report::risk_color(score, None, cx),
        // The site has no score for this address.
        None => cx.theme().muted_foreground,
    };
    div()
        .flex()
        .items_center()
        .justify_center()
        .size(px(24.))
        // The square keeps its size, even when the window is narrow ✓.
        .flex_shrink_0()
        .rounded(px(6.))
        .bg(Hsla {
            a: SQUARE_ALPHA * opacity,
            ..color
        })
        .text_xs()
        .font_semibold()
        .text_color(Hsla {
            a: opacity,
            ..color
        })
        .child(match report.score {
            Some(score) => score.to_string(),
            None => "—".to_string(),
        })
        .into_any_element()
}

/// One rate of the traffic: the arrow says which way it goes.
fn rate_view(
    arrow: &'static str,
    bytes: u64,
    color: Hsla,
    opacity: f32,
    _cx: &mut Context<FloatingView>,
) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap(px(4.))
        .text_xs()
        .font_family(RATE_FONT)
        .text_color(Hsla {
            a: opacity,
            ..color
        })
        .child(arrow)
        .child(speed_text(bytes))
        .into_any_element()
}

/// Starts the drag of the window: the window follows the pointer until the
/// button comes up.
fn start_drag(window: &mut Window, cx: &mut App) {
    if cx.default_global::<FloatingTarget>().dragging {
        return;
    }
    let Some(drag) = Drag::start(window.scale_factor()) else {
        return;
    };
    cx.default_global::<FloatingTarget>().dragging = true;
    let task = cx.spawn(async move |cx: &mut AsyncApp| loop {
        cx.background_executor().timer(DRAG_INTERVAL).await;
        let keep = cx.update(|cx: &mut App| {
            if !cx.default_global::<FloatingTarget>().dragging {
                return false;
            }
            if let Some(position) = drag.step() {
                cx.default_global::<FloatingTarget>().last_position = Some(position);
            }
            true
        });
        if !keep {
            break;
        }
    });
    // Dropping the task stops it.
    cx.default_global::<FloatingTarget>().drag = Some(task);
}

/// The drag is over: the window stays where it is, and the place is
/// remembered for the next time.
fn stop_drag(cx: &mut App) {
    if !cx.default_global::<FloatingTarget>().dragging {
        return;
    }
    cx.default_global::<FloatingTarget>().dragging = false;
    cx.default_global::<FloatingTarget>().drag = None;
    if let Some((x, y)) = cx.default_global::<FloatingTarget>().last_position {
        crate::floating_window::remember_position(cx, x, y);
    }
}
