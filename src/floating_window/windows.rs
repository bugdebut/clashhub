//! Moving the floating window on Windows.
//!
//! The window of the system is found by its title ✓, because the framework
//! does not hand out the handle of the window ✓. The title is one that
//! nothing else uses ✓.
//!
//! The window of a popup is already above the other programs ✓ (the
//! framework gives it the topmost style ✓), so nothing has to be done for
//! that here ✓.

use std::cell::RefCell;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMSBT_NONE, DWMWA_SYSTEMBACKDROP_TYPE, DWM_SYSTEMBACKDROP_TYPE,
};
use windows::Win32::Graphics::Gdi::{
    ClientToScreen, GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetClientRect, GetCursorPos, GetWindowLongW, GetWindowRect, SendMessageW,
    SetWindowLongW, SetWindowPos, GWL_STYLE, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOSIZE,
    SWP_NOZORDER, USER_DEFAULT_SCREEN_DPI, WM_DPICHANGED, WS_CAPTION, WS_DLGFRAME, WS_THICKFRAME,
};

/// The drag of the window.
pub struct Drag {
    /// The window of the program.
    window: HWND,
    /// Where the window was when the pointer went down, in physical pixels.
    origin: (i32, i32),
    /// Where the pointer was when it went down, in physical pixels.
    pointer: (i32, i32),
    /// How many physical pixels are a point of the program when the drag
    /// started.
    scale: f32,
}

impl Drag {
    /// Starts the drag: the window and the pointer are looked up.
    pub fn start(scale: f32) -> Option<Drag> {
        let window = find_window()?;
        let origin = window_bounds(window)?;
        let pointer = cursor_position()?;
        Some(Drag {
            window,
            origin: (origin.left, origin.top),
            pointer,
            scale: if scale > 0.0 { scale } else { 1.0 },
        })
    }

    /// Moves the window after the pointer and gives the new place of the
    /// window, in points.
    ///
    /// The window can cross into a display with another scale while it is
    /// dragged ✓, so the scale is asked again for every step ✓: the place
    /// that is remembered is in points of the scale the window has now ✓.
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
        let scale = dpi_of(self.window).map(scale_of).unwrap_or(self.scale);
        Some((x as f32 / scale, y as f32 / scale))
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
fn window_bounds(window: HWND) -> Option<RECT> {
    let mut rect = RECT::default();
    unsafe { GetWindowRect(window, &mut rect) }.ok()?;
    Some(rect)
}

/// How big the content of the window is, in physical pixels.
fn client_size(window: HWND) -> Option<(i32, i32)> {
    let mut client = RECT::default();
    unsafe { GetClientRect(window, &mut client) }.ok()?;
    Some((client.right - client.left, client.bottom - client.top))
}

/// Where the pointer is, in physical pixels.
fn cursor_position() -> Option<(i32, i32)> {
    let mut point = POINT::default();
    if unsafe { GetCursorPos(&mut point) }.is_err() {
        return None;
    }
    Some((point.x, point.y))
}

/// The DPI of the display the window is on ✓.
///
/// The system answers `0` when the window is gone, which is not a DPI ✓.
fn dpi_of(window: HWND) -> Option<u32> {
    let dpi = unsafe { GetDpiForWindow(window) };
    (dpi != 0).then_some(dpi)
}

/// How many physical pixels are a point of the program at this DPI ✓.
fn scale_of(dpi: u32) -> f32 {
    dpi as f32 / USER_DEFAULT_SCREEN_DPI as f32
}

/// The size the window has at this scale, in physical pixels ✓.
///
/// The size is kept in points in the program ✓, so it is rounded here rather
/// than cut ✓: at 125% the height is 57.5 points of device pixels and becomes
/// 58 ✓.
fn scaled_size(scale: f32) -> (i32, i32) {
    let scale = if scale > 0.0 { scale } else { 1.0 };
    (
        (crate::floating_window::WIDTH * scale).round() as i32,
        (crate::floating_window::HEIGHT * scale).round() as i32,
    )
}

/// The place of a window of this size inside the display ✓.
///
/// A display smaller than the window would have no room to move in ✓, so the
/// range falls back to the edge of the display ✓.
fn keep_inside(left: i32, top: i32, width: i32, height: i32, display: RECT) -> (i32, i32) {
    let right = (display.right - width).max(display.left);
    let bottom = (display.bottom - height).max(display.top);
    (
        left.clamp(display.left, right),
        top.clamp(display.top, bottom),
    )
}

/// Where the display the window is on is, in physical pixels ✓.
fn display_bounds(window: HWND) -> Option<RECT> {
    unsafe {
        let monitor = MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST);
        if monitor.is_invalid() {
            return None;
        }
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(monitor, &mut info).as_bool() {
            Some(info.rcMonitor)
        } else {
            None
        }
    }
}

/// What a look at the window found has to be put right ✓.
enum DisplayFix {
    /// The window has to be told its DPI and the rectangle it has to take ✓.
    Dpi {
        window: HWND,
        dpi: u32,
        suggested: RECT,
    },
    /// The window has to be moved back onto its display ✓.
    Move { window: HWND, left: i32, top: i32 },
}

thread_local! {
    /// The fix the look of this second found ✓.
    ///
    /// It is put right right after the look has returned ✓: the look runs
    /// while the program is borrowed ✓, and the window procedure of the
    /// message calls back into the program ✓ — that borrow has to be free ✓.
    static PENDING: RefCell<Option<DisplayFix>> = const { RefCell::new(None) };
}

/// Puts right what the last look at the window found ✓.
///
/// It runs after the update that looked is over ✓, so the window procedure
/// that handles the message can borrow the program again ✓.
pub fn apply_display_fix() {
    let fix = PENDING.with(|pending| pending.borrow_mut().take());
    match fix {
        Some(DisplayFix::Dpi {
            window,
            dpi,
            suggested,
        }) => {
            let wparam = WPARAM(((dpi as usize) << 16) | dpi as usize);
            let lparam = LPARAM(&suggested as *const RECT as isize);
            let _ = unsafe { SendMessageW(window, WM_DPICHANGED, Some(wparam), Some(lparam)) };
        }
        Some(DisplayFix::Move { window, left, top }) => {
            let _ = unsafe {
                SetWindowPos(
                    window,
                    None,
                    left,
                    top,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                )
            };
        }
        None => {}
    }
}

/// Keeps the floating window the size its display's DPI asks for, and inside
/// that display ✓.
///
/// A window on the screen follows its display's DPI when the system says so ✓,
/// but the message can be missed ✓ — the system changes the scale of the
/// session without sending it to every window ✓. Then the window would stay at
/// the size of the old DPI ✓. So the window is looked at once a second ✓: when
/// the DPI of its display, the scale the program knows, or its physical size
/// disagree with what the window should be ✓, the same message the system
/// would have sent is sent to it ✓ — the scale, the renderer, the layout and
/// the picture all follow ✓.
///
/// The window is also put back inside the display it is on ✓: when the
/// resolution of the session gets smaller the place that was kept can be off
/// the screen ✓.
pub fn fit_to_display(gpui_scale: f32) {
    let Some(window) = find_window() else {
        return;
    };
    let Some(dpi) = dpi_of(window) else {
        return;
    };
    let scale = scale_of(dpi);
    let Some(rect) = window_bounds(window) else {
        return;
    };
    let Some((client_width, client_height)) = client_size(window) else {
        return;
    };
    let (target_width, target_height) = scaled_size(scale);
    let scale_differs = (scale - gpui_scale).abs() > 0.001;
    let size_differs = client_width != target_width || client_height != target_height;
    let display = display_bounds(window);
    // The place stays the same in points of the display the window is on ✓:
    // the window's place in device pixels moves with the scale ✓.
    let old_scale = if gpui_scale > 0.0 { gpui_scale } else { scale };
    let (mut left, mut top) = match display {
        Some(display) => (
            display.left + ((rect.left - display.left) as f32 / old_scale * scale).round() as i32,
            display.top + ((rect.top - display.top) as f32 / old_scale * scale).round() as i32,
        ),
        None => (rect.left, rect.top),
    };
    if let Some(display) = display {
        (left, top) = keep_inside(left, top, target_width, target_height, display);
    }
    let fix = if scale_differs || size_differs {
        DisplayFix::Dpi {
            window,
            dpi,
            suggested: RECT {
                left,
                top,
                right: left + target_width,
                bottom: top + target_height,
            },
        }
    } else if left != rect.left || top != rect.top {
        DisplayFix::Move { window, left, top }
    } else {
        return;
    };
    PENDING.with(|pending| *pending.borrow_mut() = Some(fix));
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

#[cfg(test)]
mod tests {
    use super::{keep_inside, scaled_size};
    use windows::Win32::Foundation::RECT;

    /// The window keeps its size in points at every DPI ✓.
    #[test]
    fn the_window_is_the_same_size_in_points_at_every_dpi() {
        assert_eq!(scaled_size(1.0), (128, 46));
        assert_eq!(scaled_size(1.25), (160, 58));
        assert_eq!(scaled_size(1.5), (192, 69));
        assert_eq!(scaled_size(2.0), (256, 92));
    }

    /// A window off the display is brought back onto it ✓, and a window on it
    /// is left alone ✓.
    #[test]
    fn a_window_off_the_display_is_brought_back_onto_it() {
        let display = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        };
        assert_eq!(keep_inside(3000, -50, 128, 46, display), (1792, 0));
        assert_eq!(keep_inside(-400, 9000, 256, 92, display), (0, 988));
        assert_eq!(keep_inside(200, 200, 128, 46, display), (200, 200));
    }

    /// A display smaller than the window has no room to move in ✓: the window
    /// stays at the edge ✓.
    #[test]
    fn a_display_smaller_than_the_window_keeps_it_at_the_edge() {
        let display = RECT {
            left: 10,
            top: 20,
            right: 90,
            bottom: 50,
        };
        assert_eq!(keep_inside(500, 500, 128, 46, display), (10, 20));
    }
}
