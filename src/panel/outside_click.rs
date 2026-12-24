//! Windows 上监听面板之外的鼠标按下。
//!
//! 托盘触发的面板没有系统前台激活，窗口失焦回调收不到“点了外面”，
//! 所以面板打开期间装一个进程级低级鼠标钩子：面板窗口、面板弹出的
//! 菜单窗口（含子菜单）和托盘图标本身都不算外部点击，其余按键按下
//! 通过通道报给主循环收起面板。

use std::cell::RefCell;
use std::sync::mpsc;
use std::time::Duration;

use futures::channel::mpsc::UnboundedSender;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::System::Threading::{GetCurrentProcessId, GetCurrentThreadId};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, EnumWindows, GetClassNameW, GetMessageW, GetParent,
    GetWindowRect, GetWindowTextLengthW, GetWindowThreadProcessId, PeekMessageW,
    PostThreadMessageW, SetWindowsHookExW, TranslateMessage, UnhookWindowsHookEx, WindowFromPoint,
    MSG, MSLLHOOKSTRUCT, PM_NOREMOVE, WH_MOUSE_LL, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN,
    WM_MBUTTONDBLCLK, WM_MBUTTONDOWN, WM_QUIT, WM_RBUTTONDBLCLK, WM_RBUTTONDOWN, WM_XBUTTONDBLCLK,
    WM_XBUTTONDOWN,
};

/// 屏幕上的矩形，物理像素。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PixelRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl PixelRect {
    /// 点是否在矩形里：左上闭、右下开，和窗口命中一致。
    fn contains(&self, point: POINT) -> bool {
        point.x >= self.left && point.x < self.right && point.y >= self.top && point.y < self.bottom
    }
}

/// 面板打开期间的鼠标钩子，丢掉就停掉监听线程并卸载钩子。
pub(crate) struct Watcher {
    thread: u32,
}

impl Drop for Watcher {
    fn drop(&mut self) {
        // 让监听线程的 GetMessageW 返回 0，它退出前会卸载钩子。
        unsafe {
            let _ = PostThreadMessageW(self.thread, WM_QUIT, WPARAM(0), LPARAM(0));
        }
    }
}

/// 钩子回调要用的状态。
///
/// 低级钩子的回调在安装它的线程上执行，所以放在线程局部里，省掉锁。
struct Press {
    panel: isize,
    tray: Option<PixelRect>,
    sender: UnboundedSender<()>,
}

thread_local! {
    static PRESS: RefCell<Option<Press>> = const { RefCell::new(None) };
}

/// 找当前进程里的面板窗口。
///
/// 面板的标题是空的，类名是 `GpuiFast::Window`；宿主进程里同一个类名的
/// 浮窗标题是 `ClashHub floating status`，主窗口在独立进程里。
pub(crate) fn panel_window() -> Option<isize> {
    struct Search {
        pid: u32,
        found: Option<isize>,
    }

    unsafe extern "system" fn visit(hwnd: HWND, lparam: LPARAM) -> windows::core::BOOL {
        // SAFETY: lparam 是调用方传进来的 Search 指针，EnumWindows 期间一直有效。
        let search = unsafe { &mut *(lparam.0 as *mut Search) };
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
        if pid == search.pid && is_panel_window(hwnd) {
            search.found = Some(hwnd.0 as isize);
            return windows::core::BOOL(0);
        }
        windows::core::BOOL(1)
    }

    let mut search = Search {
        pid: unsafe { GetCurrentProcessId() },
        found: None,
    };
    let _ = unsafe { EnumWindows(Some(visit), LPARAM(&mut search as *mut Search as isize)) };
    search.found
}

/// 窗口是不是面板：`GpuiFast::Window` 且没有标题。
fn is_panel_window(hwnd: HWND) -> bool {
    let mut class = [0u16; 64];
    let len = unsafe { GetClassNameW(hwnd, &mut class) };
    if len <= 0 {
        return false;
    }
    let class = String::from_utf16_lossy(&class[..len as usize]);
    class == "GpuiFast::Window" && unsafe { GetWindowTextLengthW(hwnd) } == 0
}

/// 装上面板外点击监听；装上了返回句柄，失败返回 `None`。
pub(crate) fn watch(
    panel: isize,
    tray: Option<PixelRect>,
    sender: UnboundedSender<()>,
) -> Option<Watcher> {
    if panel == 0 {
        return None;
    }
    let (ready, installed) = mpsc::channel::<Option<u32>>();
    std::thread::Builder::new()
        .name("panel-outside-click".to_string())
        .spawn(move || run(panel, tray, sender, ready))
        .ok()?;
    installed
        .recv_timeout(Duration::from_secs(2))
        .ok()
        .flatten()
        .map(|thread| Watcher { thread })
}

/// 监听线程：装钩子、跑消息循环，直到收到 `WM_QUIT`。
fn run(
    panel: isize,
    tray: Option<PixelRect>,
    sender: UnboundedSender<()>,
    ready: mpsc::Sender<Option<u32>>,
) {
    unsafe {
        let mut message = MSG::default();
        // 低级钩子靠线程的消息队列把回调送进安装它的线程，先把队列建起来。
        let _ = PeekMessageW(&mut message, None, 0, 0, PM_NOREMOVE);
        PRESS.with_borrow_mut(|press| {
            *press = Some(Press {
                panel,
                tray,
                sender,
            });
        });
        let hook = match SetWindowsHookExW(WH_MOUSE_LL, Some(hook_proc), None, 0) {
            Ok(hook) => hook,
            Err(_) => {
                PRESS.with_borrow_mut(|press| *press = None);
                let _ = ready.send(None);
                return;
            }
        };
        let thread = GetCurrentThreadId();
        let _ = ready.send(Some(thread));
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
        let _ = UnhookWindowsHookEx(hook);
        PRESS.with_borrow_mut(|press| *press = None);
    }
}

/// 钩子回调：只关心按键按下，判定为面板外就发一次信号。
unsafe extern "system" fn hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 && is_button_press(wparam.0 as u32) {
        let info = unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) };
        let outside = PRESS.with_borrow(|press| {
            press
                .as_ref()
                .is_some_and(|press| is_outside(press, info.pt))
        });
        if outside {
            PRESS.with_borrow(|press| {
                if let Some(press) = press.as_ref() {
                    let _ = press.sender.unbounded_send(());
                }
            });
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

/// 按下或双击按下才算一次点击；抬起、移动等消息不看。
fn is_button_press(message: u32) -> bool {
    matches!(
        message,
        WM_LBUTTONDOWN
            | WM_LBUTTONDBLCLK
            | WM_RBUTTONDOWN
            | WM_RBUTTONDBLCLK
            | WM_MBUTTONDOWN
            | WM_MBUTTONDBLCLK
            | WM_XBUTTONDOWN
            | WM_XBUTTONDBLCLK
    )
}

/// 这次按下是不是在面板外。
///
/// 面板窗口矩形内、窗口命中链回到面板窗口（面板自身或其弹出的菜单/子菜单
/// 窗口）以及托盘图标矩形内都不算外面。
fn is_outside(press: &Press, point: POINT) -> bool {
    let panel = HWND(press.panel as *mut core::ffi::c_void);
    if rect_of(panel).is_some_and(|rect| rect.contains(point)) {
        return false;
    }
    unsafe {
        let under = WindowFromPoint(point);
        if !under.0.is_null() && belongs_to(under, panel) {
            return false;
        }
    }
    !press.tray.is_some_and(|tray| tray.contains(point))
}

/// 窗口矩形，物理像素。
fn rect_of(hwnd: HWND) -> Option<PixelRect> {
    let mut rect = RECT::default();
    unsafe { GetWindowRect(hwnd, &mut rect) }.ok()?;
    Some(PixelRect {
        left: rect.left,
        top: rect.top,
        right: rect.right,
        bottom: rect.bottom,
    })
}

/// 从命中的窗口沿父/所有者链往上找，链上是否有面板窗口。
///
/// gpui-fast 的弹出菜单是独立窗口：输入窗口 `GpuiFast::PopupInput` 归显示
/// 窗口 `GpuiFast::Popup` 所有，显示窗口归面板窗口（子菜单再经上一级弹出
/// 窗口）所有，所以 `GetParent` 一路往上能回到面板。
fn belongs_to(mut hwnd: HWND, panel: HWND) -> bool {
    for _ in 0..16 {
        if hwnd == panel {
            return true;
        }
        let Ok(parent) = (unsafe { GetParent(hwnd) }) else {
            return false;
        };
        if parent.0.is_null() || parent == hwnd {
            return false;
        }
        hwnd = parent;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::{is_button_press, PixelRect};
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::WindowsAndMessaging::{
        WM_KEYDOWN, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_RBUTTONDOWN,
        WM_XBUTTONDOWN,
    };

    fn point(x: i32, y: i32) -> POINT {
        POINT { x, y }
    }

    #[test]
    fn a_rect_contains_the_points_inside_and_not_the_ones_outside() {
        let rect = PixelRect {
            left: 10,
            top: 20,
            right: 110,
            bottom: 220,
        };
        assert!(!rect.contains(point(9, 20)));
        assert!(!rect.contains(point(10, 19)));
        assert!(rect.contains(point(10, 20)));
        assert!(rect.contains(point(109, 219)));
        assert!(!rect.contains(point(110, 219)));
        assert!(!rect.contains(point(109, 220)));
    }

    #[test]
    fn only_button_presses_count_as_clicks() {
        assert!(is_button_press(WM_LBUTTONDOWN));
        assert!(is_button_press(WM_LBUTTONDBLCLK));
        assert!(is_button_press(WM_RBUTTONDOWN));
        assert!(is_button_press(WM_XBUTTONDOWN));
        assert!(!is_button_press(WM_LBUTTONUP));
        assert!(!is_button_press(WM_MOUSEMOVE));
        assert!(!is_button_press(WM_KEYDOWN));
    }
}
