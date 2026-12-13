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
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMSBT_NONE, DWMWA_SYSTEMBACKDROP_TYPE, DWM_SYSTEMBACKDROP_TYPE,
};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetClientRect, GetCursorPos, GetWindowLongW, GetWindowRect, SetWindowLongW,
    SetWindowPos, GWL_STYLE, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER,
    WS_CAPTION, WS_DLGFRAME, WS_THICKFRAME,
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

/// What the system says about the floating window.
///
/// The window of a popup is always above the other windows ✓ and is not
/// minimized with the main window ✓, so there is nothing to ask about ✓.
pub fn state_of_the_floating_window() -> Option<(bool, bool, bool)> {
    None
}

/// Puts the floating window back on the screen when it is not there.
///
/// The window of a popup is always above the other windows ✓ and is not
/// minimized with the main window ✓, so there is nothing to do here ✓.
pub fn put_back_on_screen(_miniaturized: bool) {}

/// Takes the shadow and the blurry backdrop away from the window.
///
/// The floating window is a note on the desktop, so it has neither ✓.
///
/// The system draws a shadow around every window that has a caption ✓, and
/// the framework opens the window as a window with a caption ✓, so the
/// caption is taken away here ✓. The window is put onto its content
/// afterwards, because the caption had taken a frame of eight pixels around
/// it ✓.
///
/// The system also gives the windows a blurry backdrop ✓, which is taken
/// away as well ✓: without it the window is transparent where it is not
/// painted ✓, so the transparency of the window shows ✓.
pub fn remove_shadow() {
    let Some(window) = find_window() else {
        return;
    };
    unsafe {
        // Where the content of the window is, and how big it is.
        let mut client = RECT::default();
        if GetClientRect(window, &mut client).is_err() {
            return;
        }
        let mut origin = POINT::default();
        let _ = ClientToScreen(window, &mut origin);

        // The caption and the frames around it are what makes the system
        // draw the shadow.
        let style = GetWindowLongW(window, GWL_STYLE) as u32;
        let style = style & !(WS_CAPTION.0 | WS_THICKFRAME.0 | WS_DLGFRAME.0);
        SetWindowLongW(window, GWL_STYLE, style as i32);

        // The window goes onto its content, so that there is no empty
        // margin around it.
        let _ = SetWindowPos(
            window,
            None,
            origin.x,
            origin.y,
            client.right - client.left,
            client.bottom - client.top,
            SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );

        // The blurry backdrop of the system goes away as well.
        let backdrop: DWM_SYSTEMBACKDROP_TYPE = DWMSBT_NONE;
        let _ = DwmSetWindowAttribute(
            window,
            DWMWA_SYSTEMBACKDROP_TYPE,
            &backdrop as *const _ as *const _,
            std::mem::size_of_val(&backdrop) as u32,
        );
    }
}
