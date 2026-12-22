//! The floating window of the program.
//!
//! A small window that stays on the desktop: the score of the address the
//! machine goes out by and the traffic of the core at this moment. It can be
//! dragged anywhere, it remembers where it was left, and a double click opens
//! the main window.
//!
//! The window is a window of its own, so it stays when the main window is
//! closed, and it follows the core, because the program writes the two rates
//! into it when a new sample of the traffic arrives.
//!
//! On macOS the window is a window of the system, drawn out of layers of text
//! (`mac.rs`): a new picture of it costs about a tenth of a millisecond, so it
//! is written once a sample. Everywhere else it is a window of the framework
//! (`gpui_window.rs`).

// The colours and the font of the theme are only read by the window of the
// system on macOS; everywhere else the window of the framework reads them
// itself.
#[cfg(target_os = "macos")]
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;

#[cfg(target_os = "macos")]
use crate::features::application_config::ApplicationSettings;

#[cfg(not(target_os = "macos"))]
mod gpui_window;
#[cfg(target_os = "macos")]
mod mac;
#[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
mod other;
#[cfg(all(not(target_os = "macos"), target_os = "windows"))]
mod windows;

/// The width of the floating window.
///
/// The speeds are one above the other, so the window does not have to be
/// wide enough for both of them side by side ✓.
pub const WIDTH: f32 = 128.0;
/// The height of the floating window.
///
/// Two lines of text and the space around them ✓.
pub const HEIGHT: f32 = 46.0;
/// The space around the content.
pub const PADDING: f32 = 8.0;
/// The gap between the parts of the content.
pub const GAP: f32 = 8.0;
/// The space between the window and the edge of the display.
pub const SIDE_GAP: f32 = 16.0;
/// The font of the speed in the floating window.
///
/// The speed is written very small, so a font that is made for small letters
/// on a screen is used: Verdana has a large x-height and open shapes, and
/// stays readable where the font of the theme blurs. A system without it
/// falls back to its own font.
pub const RATE_FONT: &str = "Verdana";
/// How much of the colour of the score the square behind it takes.
pub const SQUARE_ALPHA: f32 = 0.18;
/// How much of the grey of the theme a square without a score takes.
pub const EMPTY_SQUARE_ALPHA: f32 = 0.12;
/// The title of the window of the program.
///
/// The window of the system is found by this title, so it has to be one that
/// nothing else uses.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub const WINDOW_TITLE: &str = "ClashHub floating status";

/// A colour, as the window of the system takes it.
///
/// The colours of the program are made for the framework, so they are handed
/// over as four numbers: the window of the system takes nothing else.
#[cfg(target_os = "macos")]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colour {
    /// The red part, from 0 to 1.
    pub r: f32,
    /// The green part, from 0 to 1.
    pub g: f32,
    /// The blue part, from 0 to 1.
    pub b: f32,
    /// How much of it is seen, from 0 to 1.
    pub a: f32,
}

#[cfg(target_os = "macos")]
impl Colour {
    /// The same colour, seen through this much glass.
    fn with_alpha(self, a: f32) -> Colour {
        Colour { a, ..self }
    }
}

#[cfg(target_os = "macos")]
impl From<Hsla> for Colour {
    fn from(color: Hsla) -> Colour {
        let color = Rgba::from(color);
        Colour {
            r: color.r,
            g: color.g,
            b: color.b,
            a: color.a,
        }
    }
}

/// How the window looks: the colours it is drawn in.
#[cfg(target_os = "macos")]
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    /// The background of the window, with its transparency in it.
    pub background: Colour,
    /// The square behind the score.
    pub square: Colour,
    /// The number of the score.
    pub score: Colour,
    /// The rate of the upload.
    pub up: Colour,
    /// The rate of the download.
    pub down: Colour,
    /// The font the score is written in.
    pub font: String,
}

/// What the window shows at this moment.
#[cfg(target_os = "macos")]
#[derive(Clone, Debug, PartialEq)]
pub struct Labels {
    /// The rate of the upload, with its arrow.
    pub up: String,
    /// The rate of the download, with its arrow.
    pub down: String,
    /// The score of the address, or a dash when there is none.
    pub score: String,
    /// The colours it is drawn in.
    pub look: Look,
}

/// Whether the floating window is open.
pub fn is_open(cx: &mut App) -> bool {
    #[cfg(target_os = "macos")]
    {
        let _ = cx;
        mac::is_open()
    }
    #[cfg(not(target_os = "macos"))]
    {
        gpui_window::is_open(cx)
    }
}

/// Keeps the floating window in step with the setting that says whether it
/// is shown.
///
/// The setting is saved by the main-window process while it runs; the host
/// calls this after it read the configuration again. In the main-window
/// process this does nothing: the host owns the floating window.
pub fn sync_with_setting(cx: &mut App) {
    if crate::role::is_window_process() {
        return;
    }
    let wanted = crate::features::application_config::ApplicationSettings::floating_window(cx);
    let shown = is_open(cx);
    if wanted && !shown {
        open(cx);
    } else if !wanted && shown {
        close(cx);
    } else if shown {
        paint_the_numbers(cx);
    }
}

/// Remembers where the user left the floating window.
///
/// While the main window process runs it is the one writer of the
/// configuration, so the host hands the place to it over the pipe instead of
/// writing a second copy of the file; without a window process the host
/// writes the place itself.
pub(crate) fn remember_position(cx: &mut App, x: f32, y: f32) {
    if crate::role::is_window_process() {
        return;
    }
    if crate::window_process::save_floating_position(cx, x, y) {
        return;
    }
    crate::features::application_config::ApplicationSettings::set_floating_window_position(
        cx, x, y,
    );
}

/// Opens the floating window, or closes it when it is open already.
pub fn toggle(cx: &mut App) {
    if is_open(cx) {
        close(cx);
    } else {
        open(cx);
    }
}

/// Opens the floating window.
pub fn open(cx: &mut App) {
    #[cfg(target_os = "macos")]
    open_on_the_desktop(cx);
    #[cfg(not(target_os = "macos"))]
    gpui_window::open(cx);
}

#[cfg(target_os = "macos")]
thread_local! {
    /// Whether the screen was off the last time the window asked.
    ///
    /// Kept so the change goes into the log once instead of every sample.
    static SCREEN_OFF: std::cell::Cell<Option<bool>> =
        const { std::cell::Cell::new(None) };
}

/// Whether the floating window should hold its numbers back because the screen
/// is off.
///
/// Nothing written while the screen is off is ever seen, so the window holds
/// still with the icon of the menu bar. The change is written into the log
/// once, not every sample: a screen that is wrongly taken for off would freeze
/// the numbers, so there has to be something to look at from outside.
#[cfg(target_os = "macos")]
fn the_screen_is_off() -> bool {
    let off = crate::screen::is_asleep();
    let changed = SCREEN_OFF.with(|state| {
        let changed = state.get() != Some(off);
        state.set(Some(off));
        changed
    });
    if changed {
        crate::features::logging::info(
            "float",
            if off {
                "屏幕关着，浮窗先不画"
            } else {
                "屏幕亮了，浮窗接着画"
            },
        );
    }
    off
}

/// Remembers the state of the screen when the window opens.
///
/// The first sample after the window opens asks whether the screen is off; the
/// state is taken here so that the first answer writes nothing into the log.
#[cfg(target_os = "macos")]
fn remember_screen_state() {
    let off = crate::screen::is_asleep();
    SCREEN_OFF.with(|state| state.set(Some(off)));
}

/// Opens the floating window as a window of the system.
#[cfg(target_os = "macos")]
fn open_on_the_desktop(cx: &mut App) {
    if mac::is_open() {
        return;
    }
    remember_screen_state();
    let labels = labels(cx);
    if let Err(error) = mac::open(place(cx), &labels, events(cx)) {
        crate::features::logging::error("float", &format!("浮窗没打开：{error}"));
        return;
    }
    // The score of the address is asked for when the window opens ✓.
    refresh_report(cx);
    crate::app::sync_core_stats(cx);
}

/// Closes the floating window.
pub fn close(cx: &mut App) {
    #[cfg(target_os = "macos")]
    mac::close();
    #[cfg(not(target_os = "macos"))]
    gpui_window::close(cx);
    crate::app::sync_core_stats(cx);
}

/// Writes the rates and the score into the floating window.
///
/// It is called when a new sample of the traffic arrives, so the numbers are
/// as fresh as the samples are. A window of the framework is not written here:
/// it is drawn again by the loop, on its own turn.
pub fn paint_the_numbers(cx: &mut App) {
    #[cfg(target_os = "macos")]
    {
        if !mac::is_open() || the_screen_is_off() {
            return;
        }
        let labels = labels(cx);
        mac::paint(&labels);
    }
    #[cfg(not(target_os = "macos"))]
    let _ = cx;
}

/// The speed of one direction as the floating window writes it, without the
/// arrow: `1.2 KB/s`, or `0 B/s` below the floor of the menu bar.
///
/// The floor comes from `core_stats::shown_rate`: the menu bar writes the same
/// rates as `0B`, the status bar writes its two halves through the same
/// function, so the displays never disagree while the machine is idle. The
/// wording stays the one of the pages (`format_bytes`), only the floor is
/// shared.
pub fn speed_text(bytes: u64) -> String {
    crate::pages::components::core_charts::speed_text(bytes)
}

/// One rate of the window as one line: the arrow and the speed.
///
/// The window of the system on macOS takes each line as a whole; the window of
/// the framework on the other systems writes the arrow and the speed as two
/// pieces and uses [`speed_text`] for the second one.
#[cfg(target_os = "macos")]
fn rate_label(arrow: char, bytes: u64) -> String {
    format!("{arrow} {}", speed_text(bytes))
}

/// What the floating window shows at this moment.
#[cfg(target_os = "macos")]
fn labels(cx: &mut App) -> Labels {
    // The traffic of the moment: the last sample of the core.
    let (up, down) = {
        let reader = cx.default_global::<crate::features::core_stats::StatsReader>();
        match reader.state.traffic.last() {
            Some(traffic) => (traffic.up, traffic.down),
            None => (0, 0),
        }
    };
    // The score belongs to the program and not to the window: the window only
    // shows what the program read.
    let score = {
        let state = cx.default_global::<crate::features::ipok::IpReportState>();
        state.report.as_ref().and_then(|report| report.score)
    };
    let opacity = ApplicationSettings::floating_window_opacity(cx) as f32 / 100.0;
    let font = cx.theme().font_family.to_string();
    let background = Colour::from(cx.theme().background);
    let muted = Colour::from(cx.theme().muted_foreground);
    let upload = Colour::from(crate::pages::components::core_charts::upload_color(cx));
    let download = Colour::from(crate::pages::components::core_charts::download_color(cx));
    let colour = match score {
        Some(score) => Colour::from(crate::pages::components::ip_report::risk_color(
            score, None, cx,
        )),
        // IPOK has no score for this address.
        None => muted,
    };
    let look = Look {
        // The transparency of the window is the transparency of its
        // background; the text fades with it.
        background: background.with_alpha(opacity),
        square: colour.with_alpha(if score.is_some() {
            SQUARE_ALPHA * opacity
        } else {
            EMPTY_SQUARE_ALPHA * opacity
        }),
        score: colour.with_alpha(opacity),
        up: upload.with_alpha(opacity),
        down: download.with_alpha(opacity),
        font,
    };
    Labels {
        up: rate_label('\u{2191}', up),
        down: rate_label('\u{2193}', down),
        score: match score {
            Some(score) => score.to_string(),
            None => "\u{2014}".to_string(),
        },
        look,
    }
}

/// Where the floating window goes, in points from the top left of the primary
/// display.
#[cfg(target_os = "macos")]
fn place(cx: &mut App) -> (f32, f32) {
    let Some(display) = cx.primary_display().map(|display| display.bounds()) else {
        return (0.0, 0.0);
    };
    place_in(
        ApplicationSettings::floating_window_position(cx),
        f32::from(display.left()),
        f32::from(display.top()),
        f32::from(display.size.width),
        f32::from(display.size.height),
    )
}

/// Where the floating window goes: where the user left it, or the top right
/// corner of the display, and never off the display.
pub fn place_in(
    remembered: Option<(f32, f32)>,
    left: f32,
    top: f32,
    width: f32,
    height: f32,
) -> (f32, f32) {
    let (x, y) = remembered.unwrap_or((left + width - WIDTH - SIDE_GAP, top + SIDE_GAP));
    (
        x.clamp(left, left + width - WIDTH),
        y.clamp(top, top + height - HEIGHT),
    )
}

/// What the user does with the window of the system, for the program to act
/// on.
///
/// The window is handled by the system in the main thread, but what the user
/// does with it is the program's business — opening the main window, keeping
/// the place it was left at — and the program is only reachable from its own
/// loop. So the window sends these over a channel, and the program acts on
/// them there.
#[cfg(target_os = "macos")]
fn events(cx: &mut App) -> futures::channel::mpsc::UnboundedSender<mac::Event> {
    use std::cell::RefCell;

    thread_local! {
        /// The channel the window of the system sends on, when it is open.
        static SENDER: RefCell<Option<futures::channel::mpsc::UnboundedSender<mac::Event>>> =
            const { RefCell::new(None) };
    }
    if let Some(sender) = SENDER.with(|sender| sender.borrow().clone()) {
        return sender;
    }
    let (sender, receiver) = futures::channel::mpsc::unbounded();
    SENDER.with(|slot| *slot.borrow_mut() = Some(sender.clone()));
    cx.spawn(async move |cx: &mut AsyncApp| {
        use futures::StreamExt as _;
        let mut receiver = receiver;
        while let Some(event) = receiver.next().await {
            cx.update(|cx| match event {
                mac::Event::OpenMainWindow => crate::tray::open_main_window(cx),
                mac::Event::OpenPanel => crate::panel::toggle(cx),
                mac::Event::Moved(x, y) => {
                    remember_position(cx, x, y);
                }
            });
        }
    })
    .detach();
    sender
}

/// Asks for the report of the address the machine goes out by.
///
/// The report belongs to the program and not to the floating window, so the
/// window does not read it of its own: it asks the program for it, and the
/// program reads the report again when the node the machine goes out by
/// changes.
///
/// A report that is already there is left alone: the program reads it again
/// when it has to.
pub fn refresh_report(cx: &mut App) {
    // The report that is here is shown at once, and the site is asked only when
    // it is not here or has aged ✓: a window that opens does not cost a read of
    // the day ✓.
    crate::features::ipok::ensure_report(cx);
}

/// Whether the floating window has to be put back on the screen.
///
/// The window is a note on the desktop ✓, so it has to stay there ✓.
/// The system can minimize it ✓ or hide it ✓, and then it is put back ✓.
/// A program the user hid on purpose ✓ (`Cmd-H` ✓) is left alone ✓:
/// the user asked for that ✓.
///
/// The window of the system on macOS cannot be minimized at all, and it comes
/// back with the program when the program is shown again, so nothing has to be
/// put back there.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub fn has_to_be_put_back(miniaturized: bool, visible: bool, app_hidden: bool) -> bool {
    if app_hidden {
        return false;
    }
    miniaturized || !visible
}

#[cfg(test)]
mod tests {
    use super::{has_to_be_put_back, place_in, speed_text, HEIGHT, SIDE_GAP, WIDTH};

    /// The floating window shows nothing under a kilobyte a second, like the
    /// menu bar, and the same rate from there on.
    #[test]
    fn a_rate_below_a_kilobyte_is_written_as_zero() {
        assert_eq!(speed_text(0), "0 B/s");
        assert_eq!(speed_text(340), "0 B/s");
        assert_eq!(speed_text(1023), "0 B/s");
        assert_eq!(speed_text(1024), "1.0 KB/s");
        assert_eq!(speed_text(1024 * 1024), "1.0 MB/s");
    }

    /// The line of the window of the system carries the arrow in front.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_line_carries_its_arrow() {
        assert_eq!(super::rate_label('\u{2191}', 340), "\u{2191} 0 B/s");
        assert_eq!(super::rate_label('\u{2193}', 2048), "\u{2193} 2.0 KB/s");
    }

    /// The note goes to the top right corner of the display when it has never
    /// been moved ✓.
    #[test]
    fn a_note_that_was_never_moved_goes_to_the_top_right_corner() {
        let (x, y) = place_in(None, 0.0, 0.0, 2560.0, 1440.0);
        assert_eq!(x, 2560.0 - WIDTH - SIDE_GAP);
        assert_eq!(y, SIDE_GAP);
    }

    /// The note goes back where the user left it ✓.
    #[test]
    fn a_note_goes_back_where_the_user_left_it() {
        assert_eq!(
            place_in(Some((300.0, 200.0)), 0.0, 0.0, 2560.0, 1440.0),
            (300.0, 200.0)
        );
    }

    /// A note left off the display ✓ — on a display that is not there any
    /// more ✓ — is put back onto it ✓.
    #[test]
    fn a_note_that_is_off_the_display_is_put_back_onto_it() {
        let (x, y) = place_in(Some((-400.0, 9000.0)), 0.0, 0.0, 2560.0, 1440.0);
        assert_eq!(x, 0.0);
        assert_eq!(y, 1440.0 - HEIGHT);
    }

    /// A note left past the right edge of the display it is on ✓ is put back
    /// onto it ✓ — a second display starts this far to the right ✓.
    #[test]
    fn a_note_stays_inside_the_display_it_is_on() {
        let (x, _) = place_in(Some((9000.0, 0.0)), 2560.0, 0.0, 1920.0, 1080.0);
        assert_eq!(x, 2560.0 + 1920.0 - WIDTH);
    }

    /// A window the system minimized ✓ is put back ✓.
    #[test]
    fn a_minimized_window_is_put_back() {
        assert!(has_to_be_put_back(true, false, false));
    }

    /// A window that is not on the screen ✓ is put back ✓.
    #[test]
    fn a_hidden_window_is_put_back() {
        assert!(has_to_be_put_back(false, false, false));
    }

    /// A program the user hid on purpose ✓ is left alone ✓.
    #[test]
    fn a_program_the_user_hid_is_left_alone() {
        assert!(!has_to_be_put_back(false, false, true));
        assert!(!has_to_be_put_back(true, false, true));
    }

    /// A window that is on the screen ✓ is left alone ✓.
    #[test]
    fn a_window_on_the_screen_is_left_alone() {
        assert!(!has_to_be_put_back(false, true, false));
    }
}
