//! Moving the floating window on macOS.
//!
//! The window of the system is found by its title ✓, because the framework
//! does not hand out the window of the system ✓. The title is one that
//! nothing else uses ✓.

use objc2::rc::Retained;
use objc2_app_kit::{NSApp, NSEvent, NSFloatingWindowLevel, NSScreen, NSWindow};
use objc2_foundation::{MainThreadMarker, NSPoint};

/// The drag of the window.
pub struct Drag {
    /// The window of the program.
    window: Retained<NSWindow>,
    /// Where the window was when the pointer went down, in points.
    origin: NSPoint,
    /// Where the pointer was when it went down, in points.
    pointer: NSPoint,
}

impl Drag {
    /// Starts the drag: the window and the pointer are looked up.
    pub fn start(_scale: f32) -> Option<Drag> {
        let window = find_window()?;
        let origin = window.frame().origin;
        let pointer = NSEvent::mouseLocation();
        Some(Drag {
            window,
            origin,
            pointer,
        })
    }

    /// Moves the window after the pointer and gives the new place of the
    /// window, in points.
    pub fn step(&self) -> Option<(f32, f32)> {
        let cursor = NSEvent::mouseLocation();
        let origin = NSPoint::new(
            self.origin.x + (cursor.x - self.pointer.x),
            self.origin.y + (cursor.y - self.pointer.y),
        );
        self.window.setFrameOrigin(origin);
        // The coordinates of the system count from the bottom of the screen,
        // the ones of the program from the top.
        let height = self.window.frame().size.height;
        // The coordinates of the system are f64; the program counts in f32.
        Some((
            origin.x as f32,
            (screen_height() - (origin.y + height)) as f32,
        ))
    }
}

/// The window of the program, found by its title.
fn find_window() -> Option<Retained<NSWindow>> {
    let mtm = MainThreadMarker::new()?;
    let windows = NSApp(mtm).windows();
    windows
        .iter()
        .find(|window| window.title().to_string() == crate::floating_window::WINDOW_TITLE)
}

/// How tall the screen of the system is, in points.
fn screen_height() -> f64 {
    MainThreadMarker::new()
        .and_then(NSScreen::mainScreen)
        .map(|screen| screen.frame().size.height)
        .unwrap_or(0.0)
}

/// Puts the window above the other programs.
///
/// The window of the framework is an ordinary window, so it is lifted to
/// the level of the floating windows ✓.
pub fn raise() {
    let Some(window) = find_window() else {
        return;
    };
    window.setLevel(NSFloatingWindowLevel);
}

/// Takes the shadow away from the window.
///
/// The system draws a shadow under the windows ✓; the floating window is a
/// note on the desktop, so it has none ✓.
pub fn remove_shadow() {
    let Some(window) = find_window() else {
        return;
    };
    window.setHasShadow(false);
}
