//! Moving the floating window on Windows.
//!
//! The window of the system is found by its title ✓, because the framework
//! does not hand out the handle of the window ✓. The title is one that
//! nothing else uses ✓.
//!
//! The window of a popup is already above the other programs ✓ (the
//! framework gives it the topmost style ✓), so nothing has to be done for
//! that here ✓.

use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetCursorPos, GetWindowRect, SetWindowPos, SWP_NOACTIVATE, SWP_NOSIZE,
    SWP_NOZORDER,
};

/// The drag of the window.
pub struct Drag {
    /// The window of the program.
    window: HWND,
    /// Where the window was when the pointer went down, in physical pixels.
    origin: (i32, i32),
    /// Where the pointer was when it went down, in physical pixels.
    pointer: (i32, i32),
    /// How many physical pixels are a point of the program.
    scale: f32,
}

impl Drag {
    /// Starts the drag: the window and the pointer are looked up.
    pub fn start(scale: f32) -> Option<Drag> {
        let window = find_window()?;
        let origin = window_rect(window)?;
        let pointer = cursor_position()?;
        Some(Drag {
            window,
            origin,
            pointer,
            scale: if scale > 0.0 { scale } else { 1.0 },
        })
    }

    /// Moves the window after the pointer and gives the new place of the
    /// window, in points.
    pub fn step(&self) -> Option<(f32, f32)> {
        let cursor = cursor_position()?;
        let x = self.origin.0 + (cursor.0 - self.pointer.0);
        let y = self.origin.1 + (cursor.1 - self.pointer.1);
        // The window is moved without a new size, without a new place in the
        // order of the windows, and without taking the focus.
        let _ = unsafe {
            SetWindowPos(
                self.window,
                None,
                x,
                y,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            )
        };
        Some((x as f32 / self.scale, y as f32 / self.scale))
    }
}

/// The window of the program, found by its title.
fn find_window() -> Option<HWND> {
    let title: Vec<u16> = crate::floating_window::WINDOW_TITLE
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let found = unsafe { FindWindowW(PCWSTR::null(), PCWSTR(title.as_ptr())) }.ok()?;
    (!found.0.is_null()).then_some(found)
}

/// Where the window is, in physical pixels.
fn window_rect(window: HWND) -> Option<(i32, i32)> {
    let mut rect = RECT::default();
    if unsafe { GetWindowRect(window, &mut rect) }.is_err() {
        return None;
    }
    Some((rect.left, rect.top))
}

/// Where the pointer is, in physical pixels.
fn cursor_position() -> Option<(i32, i32)> {
    let mut point = POINT::default();
    if unsafe { GetCursorPos(&mut point) }.is_err() {
        return None;
    }
    Some((point.x, point.y))
}

/// Puts the window above the other programs.
///
/// The window of a popup is already above them ✓, so there is nothing to do
/// here ✓.
pub fn raise() {}
