//! Moving the floating window on macOS.
//!
//! The window of the system is found by its title ✓, because the framework
//! does not hand out the window of the system ✓. The title is one that
//! nothing else uses ✓.

use objc2::rc::Retained;
use objc2_app_kit::{NSApp, NSEvent, NSScreen, NSWindow, NSWindowLevel};
use objc2_foundation::{MainThreadMarker, NSPoint};

/// The level the Dock draws at.
///
/// The system does not name this number any more ✓ — the constant of the
/// Dock is deprecated ✓ — but the Dock is still drawn at this level ✓, and
/// the place where the minimized windows are drawn ✓ is drawn there too ✓.
const DOCK_LEVEL: NSWindowLevel = 20;

/// The level of the floating window.
///
/// The window is a note on the desktop ✓, so it is above the ordinary windows ✓.
/// It is also above the Dock ✓: the Dock has a level of its own ✓, and the
/// place where the minimized windows are drawn ✓ — the place a window goes to
/// when it is minimized ✓ — is drawn there ✓. A note below that level ✓
/// would be covered by the Dock exactly when the main window is minimized ✓.
///
/// The menu bar is above it ✓ (24 ✓), so the note never lies over it ✓.
pub const LEVEL: NSWindowLevel = DOCK_LEVEL + 1;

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
/// the level of the note ✓ — above the Dock ✓, so the place of the minimized
/// windows ✓ cannot cover it ✓.
pub fn raise() {
    let Some(window) = find_window() else {
        return;
    };
    window.setLevel(LEVEL);
}

/// What the system says about the floating window.
///
/// Gives three things ✓: whether the system minimized it ✓, whether it is
/// on the screen ✓, and whether the program itself is hidden ✓.
/// Nothing is there when the window of the system is not ✓.
pub fn state_of_the_floating_window() -> Option<(bool, bool, bool)> {
    let mtm = MainThreadMarker::new()?;
    let window = find_window()?;
    Some((
        window.isMiniaturized(),
        window.isVisible(),
        NSApp(mtm).isHidden(),
    ))
}

/// Puts the floating window back on the screen.
///
/// A window the system minimized ✓ goes back to where it was ✓; a window
/// that was hidden ✓ comes back to the screen ✓, whatever the program is
/// doing at this moment ✓.
pub fn put_back_on_screen(miniaturized: bool) {
    let Some(window) = find_window() else {
        return;
    };
    if miniaturized {
        // The system minimized it: it goes back to where it was.
        window.deminiaturize(None);
    }
    // It was hidden: it comes back to the screen, whatever the program is
    // doing at this moment.
    window.orderFrontRegardless();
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

#[cfg(test)]
mod tests {
    use objc2_app_kit::NSMainMenuWindowLevel;

    use super::{DOCK_LEVEL, LEVEL};

    /// The note is above the Dock ✓, so the place where the minimized
    /// windows are drawn ✓ cannot cover it ✓, and below the menu bar ✓, so
    /// it never lies over the menu bar ✓.
    #[test]
    fn the_level_of_the_floating_window_is_above_the_dock() {
        const { assert!(LEVEL > DOCK_LEVEL) };
        assert!(LEVEL < NSMainMenuWindowLevel);
    }
}
