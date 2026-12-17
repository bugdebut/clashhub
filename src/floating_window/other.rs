//! The floating window on the systems that have no code for it yet.
//!
//! The window can be opened and closed everywhere ✓, but it cannot be
//! dragged around here ✓.

/// The drag of the window.
pub struct Drag;

impl Drag {
    /// Starts the drag: there is no window to move here.
    pub fn start(_scale: f32) -> Option<Drag> {
        None
    }

    /// Moves the window after the pointer: there is nothing to move.
    pub fn step(&self) -> Option<(f32, f32)> {
        None
    }
}

/// Puts the window above the other programs: there is nothing to do here.
pub fn raise() {}

/// Takes the shadow away from the window: there is no shadow here.
pub fn remove_shadow() {}

/// What the system says about the floating window: there is no window of
/// the system here to ask.
pub fn state_of_the_floating_window() -> Option<(bool, bool, bool)> {
    None
}

/// Puts the floating window back on the screen: there is no window of the
/// system here to put back.
pub fn put_back_on_screen(_miniaturized: bool) {}

/// Keeps the floating window the size its display's DPI asks for: there is no
/// window of the system here to look at.
pub fn fit_to_display(_gpui_scale: f32) {}

/// Puts right what the look at the window found: nothing was found here.
pub fn apply_display_fix() {}
