//! The panel of the icon in the menu bar.
//!
//! Clicking the icon opens this panel: a small window with two tabs at the top
//! — 简报 and 内核设置 — and the policy groups under them. The brief tab shows
//! the report of the address the machine goes out by, the traffic of the core
//! and the memory it takes, always all three; the core tab holds the controls
//! of the core: the TUN and system proxy switches, the mode of the core and the
//! reload and restart actions. The policy groups take whatever height the tab
//! leaves, so more rows fit in the window.
//!
//! The panel is a window of its own, so it works whether the main window is
//! open or not. The numbers in it follow the core, because the program draws
//! every window again when a new sample of the traffic or of the memory
//! arrives.

use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _, Toggle, ToggleGroup};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::scroll::Scrollbar;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::Disableable as _;
use gpui_kit::component::{ActiveTheme as _, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::features::core_stats::{StatsReader, StatsState};
use crate::features::ipok::{IpReportState, Report};
use crate::features::node_latency::{band, Band};
use crate::features::panel::controls::{
    self, ControlAction, CoreMode, PanelControlsState, CONTROLS_HEIGHT,
};
use crate::features::panel::group_icons;
use crate::features::panel::groups::{self, PanelGroupsState};
use crate::pages::components::core_charts;
use crate::pages::components::ip_report;

/// Windows 上监听面板之外的鼠标按下，用来收起面板。
#[cfg(target_os = "windows")]
mod outside_click;

/// The width of the panel.
const WIDTH: f32 = 336.0;
/// The height of the panel window.
///
/// The window keeps the height it had before the tabs: the room the second
/// block used to take is given to the policy groups, which fill what is left.
const PANEL_HEIGHT: f32 = 618.0;
/// The height of the tab bar at the top of the panel.
const TAB_BAR_HEIGHT: f32 = 32.0;
/// The height of the item of the report: the address is big and the score has
/// the band beside it, so the item is taller than the others.
const REPORT_HEIGHT: f32 = 70.0;
/// The height of the item of the traffic: the plot of it and the rates.
const TRAFFIC_HEIGHT: f32 = 60.0;
/// The height of the item of the memory: one line of text.
const MEMORY_HEIGHT: f32 = 24.0;
/// The height of the brief tab: the report, the traffic, the memory, the two
/// dividers between them and the gap around every child.
const BRIEF_HEIGHT: f32 =
    REPORT_HEIGHT + TRAFFIC_HEIGHT + MEMORY_HEIGHT + DIVIDER_HEIGHT * 2.0 + GAP_BETWEEN * 4.0;
/// The space between the items and the dividers of the sections.
const GAP_BETWEEN: f32 = 8.0;
/// The space around the items.
const PADDING: f32 = 16.0;
/// The space between the edge of a section and the content inside it.
const SECTION_PADDING: f32 = 8.0;
/// The thickness of the line between two sections.
const DIVIDER_HEIGHT: f32 = 1.0;
/// The gap between two rows of a list.
const LIST_GAP: f32 = 4.0;
/// The height of the content of one policy group row: two lines of text with
/// their gap and padding.
const GROUP_ROW_HEIGHT: f32 = 50.0;
/// The height of one item of the group list: the row, the gap, the divider
/// between two groups and the gap after it. Uniform-list items must all have
/// the same height.
const GROUP_ITEM_HEIGHT: f32 = GROUP_ROW_HEIGHT + LIST_GAP * 2.0 + DIVIDER_HEIGHT;
/// The height of the content of one member row: two lines of text for an exit
/// group (its name and the node it points at) with room for the buttons beside
/// them.
const MEMBER_ROW_HEIGHT: f32 = 44.0;
/// The height of one item of the member list: the row and the gap after it.
const MEMBER_ITEM_HEIGHT: f32 = MEMBER_ROW_HEIGHT + LIST_GAP;
/// The strip on the right of a list for the scrollbar. The scrollbar sits in
/// it, so it never covers the names or the delays; the default track of the
/// scrollbar is 16 pixels wide.
const SCROLLBAR_GUTTER: f32 = 16.0;
/// The strip has to hold the track of the scrollbar without covering the
/// content beside it.
const _: () = assert!(SCROLLBAR_GUTTER >= 16.0);
/// The space between the icon of the menu bar and the panel.
const GAP: f32 = 6.0;
/// The space between the icon of the menu bar and the edge of the panel.
const SIDE_GAP: f32 = 8.0;
/// The size of the icon of a policy group in the panel.
const GROUP_ICON_SIZE: f32 = 18.0;
/// How tall the menu bar of macOS is, in points.
///
/// The place of the icon comes in physical pixels, so the scale has to be
/// worked out to place the panel; the icon of the menu bar is as tall as the
/// menu bar, so its height gives the scale.
const MENU_BAR_THICKNESS: f32 = 22.0;

/// The panel and the window it is in.
#[derive(Default)]
struct PanelTarget {
    /// The window of the panel, when it is open.
    window: Option<AnyWindowHandle>,
    /// Whether a panel is on its way. The window opens on a later turn of the
    /// loop, so its handle is not there yet; asking again would open a second
    /// one.
    opening: bool,
    /// Windows 上监听面板之外的鼠标按下；面板关掉时丢掉它并停掉监听。
    #[cfg(target_os = "windows")]
    outside: Option<outside_click::Watcher>,
}

impl Global for PanelTarget {}

/// Whether the panel is open.
pub fn is_open(cx: &mut App) -> bool {
    cx.default_global::<PanelTarget>().window.is_some()
}

/// Opens the panel, or closes it when it is already open.
///
/// The tray icon and the menu bar icon trigger this path: the panel opens
/// beside the icon the user clicked.
pub fn toggle(cx: &mut App) {
    toggle_at(cx, None);
}

/// Opens the panel beside the floating window, or closes it when it is already
/// open.
#[cfg(target_os = "macos")]
pub fn toggle_from_floating(cx: &mut App) {
    let anchor = crate::floating_window::bounds(cx);
    toggle_at(cx, anchor);
}

/// Opens the panel at the given place, or closes it when it is already open.
///
/// `anchor` is the window the panel is asked from, in points; without one the
/// panel is placed under the icon of the menu bar.
pub(crate) fn toggle_at(cx: &mut App, anchor: Option<Bounds<Pixels>>) {
    let handle = cx.default_global::<PanelTarget>().window.take();
    if let Some(handle) = handle {
        #[cfg(target_os = "windows")]
        {
            cx.default_global::<PanelTarget>().outside = None;
        }
        // The window may be closed already; then a new one is opened.
        if handle
            .update(cx, |_, window, _| window.remove_window())
            .is_ok()
        {
            crate::features::panel::set_visible(cx, false);
            crate::app::sync_core_stats(cx);
            return;
        }
    }
    // A panel that is on its way has no handle yet.
    if cx.default_global::<PanelTarget>().opening {
        return;
    }
    open(cx, anchor);
}

/// Opens the panel in a window of its own.
fn open(cx: &mut App, anchor: Option<Bounds<Pixels>>) {
    // The policy groups are shown under the two tabs of the panel; opening
    // the panel reads them again in the background and shows the saved
    // controls at once.
    groups::open(cx);
    controls::open(cx);
    let bounds = panel_bounds(cx, anchor);
    let options = WindowOptions {
        // The panel floats above the other windows.
        kind: WindowKind::PopUp,
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        // The panel draws its own frame, so the title bar of the system is
        // transparent and the traffic lights are moved out of the way.
        titlebar: Some(TitlebarOptions {
            title: None,
            appears_transparent: true,
            traffic_light_position: Some(point(px(-100.), px(-100.))),
        }),
        window_background: WindowBackgroundAppearance::Transparent,
        // The panel takes the focus of the program. That puts it in front of
        // the main window (a window that has the focus is drawn above the
        // other windows), and it is also how the program hears that the user
        // clicked somewhere else: the panel loses the focus then.
        focus: true,
        show: true,
        is_resizable: false,
        is_movable: false,
        ..WindowOptions::default()
    };
    cx.default_global::<PanelTarget>().opening = true;
    let opening = gpui_kit::open_window(options, cx, |_, cx| {
        let view: Entity<PanelView> = cx.new(|_| PanelView::new());
        view
    });
    // The window opens on a later turn of the loop: the handle arrives with
    // the task `open_window` hands back.
    cx.spawn(async move |cx: &mut AsyncApp| match opening.await {
        Ok((handle, _)) => cx.update(|cx| {
            cx.default_global::<PanelTarget>().window = Some(handle);
            cx.default_global::<PanelTarget>().opening = false;
            crate::features::panel::set_visible(cx, true);
            #[cfg(target_os = "windows")]
            {
                watch_outside_clicks(cx);
            }
            crate::app::sync_core_stats(cx);
        }),
        Err(error) => cx.update(|cx| {
            cx.default_global::<PanelTarget>().opening = false;
            crate::features::panel::set_visible(cx, false);
            crate::features::logging::error("panel", &format!("面板没打开：{error}"));
        }),
    })
    .detach();
}

/// Windows 上监听面板之外的鼠标按下：面板打开后装上钩子，点击外面就收起。
///
/// 托盘触发的面板没有系统前台激活，窗口失焦回调收不到外部点击；这里用
/// 低级鼠标钩子直接看真实按键，面板、面板弹出的菜单窗口和托盘图标本身
/// 都不算外部点击。
#[cfg(target_os = "windows")]
fn watch_outside_clicks(cx: &mut App) {
    use futures::StreamExt as _;

    let Some(panel) = outside_click::panel_window() else {
        crate::features::logging::warn("panel", "面板外点击监听没装上：找不到面板窗口");
        return;
    };
    // 托盘图标和钩子坐标都是物理像素：直接按图标矩形排除，再次点击托盘
    // 图标交给托盘的点击事件切换面板。
    let tray = crate::tray::icon_rect(cx).map(|rect| outside_click::PixelRect {
        left: rect.position.x.round() as i32,
        top: rect.position.y.round() as i32,
        right: (rect.position.x + rect.size.width as f64).round() as i32,
        bottom: (rect.position.y + rect.size.height as f64).round() as i32,
    });
    let (sender, mut receiver) = futures::channel::mpsc::unbounded::<()>();
    let Some(watcher) = outside_click::watch(panel, tray, sender) else {
        crate::features::logging::warn("panel", "面板外点击监听没装上：鼠标钩子注册失败");
        return;
    };
    let handle = cx.default_global::<PanelTarget>().window;
    cx.default_global::<PanelTarget>().outside = Some(watcher);
    cx.spawn(async move |cx: &mut AsyncApp| {
        while receiver.next().await.is_some() {
            // 面板关掉前旧监听线程可能还有一次信号在路上：只收起这次
            // 打开的那个窗口，别把刚重开的面板误关掉。
            cx.update(|cx| {
                if cx.default_global::<PanelTarget>().window == handle {
                    close_from_outside_click(cx);
                }
            });
        }
    })
    .detach();
}

/// 点击面板外面时收起面板，清理和失焦收起时一样。
#[cfg(target_os = "windows")]
fn close_from_outside_click(cx: &mut App) {
    let handle = cx.default_global::<PanelTarget>().window.take();
    cx.default_global::<PanelTarget>().outside = None;
    let Some(handle) = handle else {
        return;
    };
    crate::features::logging::info("panel", "点击面板外，面板收起");
    let _ = handle.update(cx, |_, window, _| window.remove_window());
    crate::features::panel::set_visible(cx, false);
    crate::app::sync_core_stats(cx);
}

/// Where the panel is opened: beside the window that triggered it, or under
/// the icon of the menu bar.
fn panel_bounds(cx: &mut App, anchor: Option<Bounds<Pixels>>) -> Bounds<Pixels> {
    let size = Size::new(px(WIDTH), px(PANEL_HEIGHT));
    let display = cx.primary_display().map(|display| display.bounds());
    let Some(display) = display else {
        return Bounds::new(point(px(0.), px(0.)), size);
    };
    let anchor = anchor.or_else(|| tray_anchor(cx));
    let Some(anchor) = anchor else {
        return top_right(display, size);
    };
    let placed = anchored_on(anchor, size, display);
    crate::features::logging::info(
        "panel",
        &format!(
            "面板位置：x={:.1} y={:.1} w={:.1} h={:.1}；锚点 x={:.1} y={:.1} w={:.1} h={:.1}；显示器 x={:.1} y={:.1} w={:.1} h={:.1}",
            f32::from(placed.origin.x),
            f32::from(placed.origin.y),
            f32::from(placed.size.width),
            f32::from(placed.size.height),
            f32::from(anchor.origin.x),
            f32::from(anchor.origin.y),
            f32::from(anchor.size.width),
            f32::from(anchor.size.height),
            f32::from(display.origin.x),
            f32::from(display.origin.y),
            f32::from(display.size.width),
            f32::from(display.size.height),
        ),
    );
    placed
}

/// The icon of the menu bar as a rectangle in points.
fn tray_anchor(cx: &mut App) -> Option<Bounds<Pixels>> {
    // The icon of the menu bar, in physical pixels.
    let rect = crate::tray::icon_rect(cx)?;
    // The icon is in physical pixels, the panel is in points: the scale of the
    // display tells how many pixels a point is.
    let scale = crate::tray::icon_scale();
    if !(0.5..=4.0).contains(&scale) {
        return None;
    }
    let x = rect.position.x as f32 / scale;
    let y = rect.position.y as f32 / scale;
    let width = rect.size.width as f32 / scale;
    let height = rect.size.height as f32 / scale;
    Some(Bounds::new(
        point(px(x), px(y)),
        Size::new(px(width), px(height)),
    ))
}

/// The height the policy groups get on a tab: the window minus the padding,
/// the tab bar, the gaps, the divider and the body of the tab.
#[cfg(test)]
fn groups_height(tab: PanelTab) -> f32 {
    let body = match tab {
        PanelTab::Brief => BRIEF_HEIGHT,
        PanelTab::Core => CONTROLS_HEIGHT,
    };
    PANEL_HEIGHT - (PADDING * 2.0 + TAB_BAR_HEIGHT + GAP_BETWEEN * 3.0 + DIVIDER_HEIGHT + body)
}

/// The place of the panel: centered on the icon of the menu bar.
///
/// The middle of the panel is the middle of the icon. The panel still has to
/// stay on the display, so it is moved back to the display when it would hang
/// over its edge.
#[cfg(test)]
fn centered_on(
    icon: tray_icon::Rect,
    scale: f32,
    size: Size<Pixels>,
    display: Bounds<Pixels>,
) -> Bounds<Pixels> {
    let anchor = Bounds::new(
        point(
            px(icon.position.x as f32 / scale),
            px(icon.position.y as f32 / scale),
        ),
        Size::new(
            px(icon.size.width as f32 / scale),
            px(icon.size.height as f32 / scale),
        ),
    );
    anchored_on(anchor, size, display)
}

/// The place of the panel beside the window that triggered it.
///
/// The panel is centered on the anchor and hangs under it; when there is no
/// room under the anchor it goes above it, and either way it stays inside the
/// display, the same way the floating window stays on its display.
fn anchored_on(
    anchor: Bounds<Pixels>,
    size: Size<Pixels>,
    display: Bounds<Pixels>,
) -> Bounds<Pixels> {
    let middle = anchor.origin.x + anchor.size.width / 2.0;
    let x = middle - size.width / 2.0;
    let left = display.left() + px(SIDE_GAP);
    let right = display.right() - size.width - px(SIDE_GAP);
    let x = x.max(left).min(right);
    let below = anchor.bottom() + px(GAP);
    let above = anchor.top() - px(GAP) - size.height;
    let top = display.top() + px(SIDE_GAP);
    let bottom = display.bottom() - px(SIDE_GAP);
    let y = if below + size.height <= bottom {
        below
    } else if above >= top {
        above
    } else {
        below.max(top).min(bottom - size.height)
    };
    Bounds::new(point(x, y), size)
}

/// The place of the panel when the icon of the menu bar is not known: the top
/// right corner of the display.
fn top_right(display: Bounds<Pixels>, size: Size<Pixels>) -> Bounds<Pixels> {
    let x = display.right() - size.width - px(SIDE_GAP);
    let y = display.top() + px(MENU_BAR_THICKNESS) + px(GAP);
    Bounds::new(point(x, y), size)
}

/// The tabs at the top of the panel: the brief and the settings of the core.
///
/// The body of the brief is fixed (report, traffic and memory); the core tab
/// holds the controls of the core. Both tabs share the policy groups under
/// them, which fill the remaining height of the window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum PanelTab {
    /// 简报: the report of the address, the traffic and the memory.
    #[default]
    Brief,
    /// 内核设置: TUN, the system proxy, the mode and the core actions.
    Core,
}

impl PanelTab {
    /// Every tab, in the order they are shown.
    const ALL: [PanelTab; 2] = [PanelTab::Brief, PanelTab::Core];

    /// The label of the tab.
    fn label(self) -> &'static str {
        match self {
            PanelTab::Brief => "简报",
            PanelTab::Core => "内核设置",
        }
    }

    /// The index of the tab in the tab bar.
    fn index(self) -> usize {
        match self {
            PanelTab::Brief => 0,
            PanelTab::Core => 1,
        }
    }

    /// The tab at the given index of the tab bar.
    fn from_index(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }
}

/// The content of the panel.
struct PanelView {
    /// The tab that is shown right now.
    ///
    /// Every open panel starts on the brief.
    tab: PanelTab,
    /// Whether the panel was the window the user was in.
    ///
    /// The user clicks somewhere else to get rid of the panel; the panel is
    /// not the active window any more then, and that is when it closes. The
    /// panel can also lose the focus right after it was opened (when the
    /// program was in the background), and that must not close it at once.
    ///
    /// Windows 不走这条路：托盘触发的面板拿不到前台激活，改由
    /// `outside_click` 的鼠标钩子判断外部点击。
    #[cfg(not(target_os = "windows"))]
    was_active: bool,
    /// The one that hears that the panel lost the focus.
    ///
    /// It has to live as long as the panel: dropping it would stop the
    /// program from hearing anything.
    #[cfg(not(target_os = "windows"))]
    activation: Option<Subscription>,
    /// Where the list of the policy groups is scrolled to.
    group_scroll: UniformListScrollHandle,
    /// Where the list of the members of the open group is scrolled to.
    member_scroll: UniformListScrollHandle,
}

impl PanelView {
    fn new() -> Self {
        Self {
            tab: PanelTab::Brief,
            #[cfg(not(target_os = "windows"))]
            was_active: false,
            #[cfg(not(target_os = "windows"))]
            activation: None,
            group_scroll: UniformListScrollHandle::new(),
            member_scroll: UniformListScrollHandle::new(),
        }
    }
}

impl Render for PanelView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Clicking somewhere else closes the panel: the panel is not the
        // active window any more then. Windows watches the mouse instead
        // (`outside_click`), because a panel opened from the tray never
        // becomes the active window in the first place.
        #[cfg(not(target_os = "windows"))]
        {
            if self.activation.is_none() {
                self.activation =
                    Some(cx.observe_window_activation(_window, |view, window, cx| {
                        let active = window.is_window_active();
                        if view.was_active && !active {
                            // The panel is closed, so it is not the panel of the
                            // program any more.
                            cx.default_global::<PanelTarget>().window = None;
                            crate::features::panel::set_visible(cx, false);
                            window.remove_window();
                            crate::app::sync_core_stats(cx);
                        }
                        view.was_active = active;
                    }));
            }
            self.was_active = _window.is_window_active();
        }

        let report = cx.default_global::<IpReportState>().clone();
        let stats = cx.default_global::<StatsReader>().state.clone();
        let controls_state = cx.default_global::<PanelControlsState>().clone();
        let groups_state = cx.default_global::<PanelGroupsState>().clone();

        // The window keeps its height: the tab bar and the body of the tab
        // sit on top, a line separates them from the policy groups, and the
        // groups fill whatever height is left.
        let body = match self.tab {
            PanelTab::Brief => brief_view(&report, &stats, cx),
            PanelTab::Core => core_settings_view(&controls_state, cx),
        };
        let groups = div()
            .px(px(SECTION_PADDING))
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(groups_view(
                &groups_state,
                &self.group_scroll,
                &self.member_scroll,
                cx,
            ))
            .into_any_element();

        div()
            .flex()
            .flex_col()
            .gap(px(GAP_BETWEEN))
            .size_full()
            .px(px(PADDING))
            .py(px(PADDING))
            .bg(cx.theme().background)
            .rounded(cx.theme().radius_lg)
            .child(tab_bar_view(self.tab, cx))
            .child(body)
            .child(section_divider(cx))
            .child(groups)
            .into_any_element()
    }
}

/// The tab bar at the top of the panel: 简报 and 内核设置.
fn tab_bar_view(tab: PanelTab, cx: &mut Context<PanelView>) -> AnyElement {
    let view = cx.entity();
    div()
        .px(px(SECTION_PADDING))
        .flex_shrink_0()
        .child(
            TabBar::new("panel-tabs")
                .underline()
                .small()
                .h(px(TAB_BAR_HEIGHT))
                .selected_index(tab.index())
                .children(
                    PanelTab::ALL
                        .iter()
                        .map(|tab| Tab::new().label(tab.label())),
                )
                .on_click(move |index: &usize, _window, cx| {
                    let Some(tab) = PanelTab::from_index(*index) else {
                        return;
                    };
                    view.update(cx, |view, cx| {
                        if view.tab != tab {
                            view.tab = tab;
                            cx.notify();
                        }
                    });
                }),
        )
        .into_any_element()
}

/// The brief tab: the report of the address, the traffic and the memory,
/// always all three, with a line between them.
///
/// The height is fixed by the heights of the three items, the two lines and
/// the gaps around them, so the policy groups underneath never move when a
/// sample of the traffic or of the memory arrives.
fn brief_view(
    report: &IpReportState,
    stats: &StatsState,
    cx: &mut Context<PanelView>,
) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(px(GAP_BETWEEN))
        .h(px(BRIEF_HEIGHT))
        .flex_shrink_0()
        .child(
            div()
                .px(px(SECTION_PADDING))
                .h(px(REPORT_HEIGHT))
                .flex_shrink_0()
                .child(report_view(report, cx)),
        )
        .child(section_divider(cx))
        .child(
            div()
                .px(px(SECTION_PADDING))
                .h(px(TRAFFIC_HEIGHT))
                .flex_shrink_0()
                .child(traffic_view(stats, cx)),
        )
        .child(section_divider(cx))
        .child(
            div()
                .px(px(SECTION_PADDING))
                .flex_shrink_0()
                .child(memory_view(stats, cx)),
        )
        .into_any_element()
}

/// The core settings tab: the controls of the core.
fn core_settings_view(state: &PanelControlsState, cx: &mut Context<PanelView>) -> AnyElement {
    div()
        .px(px(SECTION_PADDING))
        .flex_shrink_0()
        .child(controls_view(state, cx))
        .into_any_element()
}

/// The line between two sections of the panel.
fn section_divider(cx: &mut Context<PanelView>) -> AnyElement {
    div()
        .w_full()
        .h(px(DIVIDER_HEIGHT))
        .flex_shrink_0()
        .bg(cx.theme().border)
        .into_any_element()
}

/// The memory the core takes: its label on the left and the value on the
/// right, aligned with the other rows of the panel.
fn memory_view(stats: &StatsState, cx: &mut Context<PanelView>) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    let foreground = cx.theme().foreground;
    if stats.error.is_none() {
        if let Some(memory) = stats.memory.last() {
            return div()
                .h(px(MEMORY_HEIGHT))
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(div().text_xs().text_color(muted).child("内核占用"))
                .child(
                    div()
                        .text_xs()
                        .font_medium()
                        .text_color(foreground)
                        .child(core_charts::format_bytes(memory.inuse as f64)),
                )
                .into_any_element();
        }
    }
    div()
        .h(px(MEMORY_HEIGHT))
        .flex()
        .items_center()
        .child(
            div()
                .text_xs()
                .text_color(muted)
                .child(core_charts::memory_text(stats)),
        )
        .into_any_element()
}

/// The traffic of the core: a small plot of it, and the rates of the moment.
fn traffic_view(stats: &StatsState, cx: &mut Context<PanelView>) -> AnyElement {
    let points = core_charts::traffic_points(&stats.traffic);
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .h(px(TRAFFIC_HEIGHT - 20.0))
                .child(core_charts::traffic_sparkline(points, cx)),
        )
        .child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(core_charts::traffic_text(stats)),
        )
        .into_any_element()
}

/// The report of the address: the address itself, the score with its band, and
/// where the address is.
///
/// The address is the thing the panel is about, so it is big; the score and the
/// band sit to the right of it, in the colours of the result page, so that it
/// can be read at a glance; the place is small, under the address, with the
/// flag of the country, the use of the address and the brand of the site.
fn report_view(state: &IpReportState, cx: &mut Context<PanelView>) -> AnyElement {
    let Some(report) = state.report.as_ref() else {
        return div()
            .text_sm()
            .child(match (state.error.as_deref(), state.loading) {
                (Some(error), _) => format!("报告没有读出来：{error}"),
                (None, true) => "正在读取报告…".to_string(),
                (None, false) => "还没有报告。".to_string(),
            })
            .into_any_element();
    };

    let place = report.place.clone();

    // The flag follows the country code IPOK gives ✓.
    let flag_picture = ip_report::flag(report, cx);

    div()
        .id(SharedString::from("panel-report"))
        .flex()
        .flex_col()
        .gap_2()
        // Clicking the report opens the main window on the overview, where the
        // card of the report is marked.
        .cursor_pointer()
        .on_click(|_, _, cx| {
            // The main window opens on the overview, and the card of the report
            // there is marked.
            crate::tray::show_report(cx);
        })
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .min_w_0()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_xl()
                        .font_semibold()
                        .truncate()
                        .child(report.ip.clone()),
                )
                .child(ip_report::risk_compact(report, cx)),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .min_w_0()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .min_w_0()
                        .flex_1()
                        .children(flag_picture.map(|image| {
                            img(ImageSource::Render(image))
                                .size(px(14.))
                                .object_fit(ObjectFit::Contain)
                                .into_any_element()
                        }))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .truncate()
                                .child(place),
                        )
                        .children(usage_code_badge(report, cx)),
                )
                .child(ip_report::site_brand_short(cx)),
        )
        .into_any_element()
}

/// The delay of a member as text and the colour of its band.
fn delay_style(delay: Option<u64>, cx: &mut App) -> (String, Hsla) {
    let color = match delay {
        Some(ms) => match band(Duration::from_millis(ms)) {
            Band::Fast => cx.theme().success,
            Band::Medium => cx.theme().warning,
            Band::Slow => cx.theme().danger,
        },
        None => cx.theme().muted_foreground,
    };
    (groups::delay_label(delay), color)
}

/// One switch of the controls: its label on the left of its half and the
/// switch on the right, so the two halves line up with the rest of the panel.
fn switch_column(
    id: &'static str,
    label: &'static str,
    checked: bool,
    disabled: bool,
    cx: &mut Context<PanelView>,
    on_change: fn(&mut gpui_kit::App, bool),
) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    let foreground = cx.theme().foreground;
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_2()
        .flex_1()
        .min_w_0()
        .child(
            div()
                .text_xs()
                .font_medium()
                .text_color(if checked { foreground } else { muted })
                .child(label),
        )
        .child(
            Switch::new(SharedString::from(id))
                .small()
                .checked(checked)
                .disabled(disabled)
                .accessibility_label(label)
                .on_click(move |checked, _, cx| on_change(cx, *checked)),
        )
        .into_any_element()
}

/// The controls of the panel: TUN, the system proxy, the mode of the core,
/// and the two things the core can be asked to do.
///
/// The block keeps its height whether the status line carries words or not,
/// so the panel does not jump when an action finishes.
fn controls_view(state: &PanelControlsState, cx: &mut Context<PanelView>) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    let danger = cx.theme().danger;
    let busy = state.busy.is_some();

    let first_row = div()
        .flex()
        .items_center()
        .gap_3()
        .child(switch_column(
            "panel-tun-switch",
            "TUN",
            state.tun,
            busy,
            cx,
            controls::set_tun,
        ))
        .child(switch_column(
            "panel-proxy-switch",
            "系统代理",
            state.system_proxy,
            busy,
            cx,
            controls::set_system_proxy,
        ));

    let modes = CoreMode::ALL.into_iter().map(|mode| {
        Toggle::new(SharedString::from(format!("panel-mode-{}", mode.as_str())))
            .label(mode.label())
            .checked(state.mode == Some(mode))
            .min_w(px(52.))
    });
    let mode_group = ToggleGroup::new("panel-mode-group")
        .segmented()
        .single()
        .small()
        .disabled(busy)
        .accessibility_label("核心模式")
        .children(modes)
        .on_click(|checks, _, cx| {
            let selected = checks.iter().position(|checked| *checked);
            if let Some(mode) = selected.and_then(|index| CoreMode::ALL.get(index).copied()) {
                controls::set_mode(cx, mode);
            }
        });
    let second_row = div()
        .flex()
        .items_center()
        .justify_between()
        .gap_2()
        .child(
            div()
                .text_xs()
                .font_medium()
                .flex_shrink_0()
                .text_color(muted)
                .child("模式"),
        )
        .child(mode_group);

    let reload_busy = state.busy == Some(ControlAction::Reload);
    let restart_busy = state.busy == Some(ControlAction::Restart);
    let third_row = div()
        .flex()
        .items_center()
        .gap_2()
        .child(
            div().flex_1().child(
                Button::new("panel-reload")
                    .secondary()
                    .small()
                    .w_full()
                    .label("重载配置")
                    .icon(IconName::RefreshCw)
                    .loading(reload_busy)
                    .disabled(busy)
                    .on_click(|_, _, cx| controls::reload(cx)),
            ),
        )
        .child(
            div().flex_1().child(
                Button::new("panel-restart")
                    .secondary()
                    .small()
                    .w_full()
                    .label("重启核心")
                    .icon(IconName::RotateCw)
                    .loading(restart_busy)
                    .disabled(busy)
                    .on_click(|_, _, cx| controls::restart(cx)),
            ),
        );

    let (note, note_color) = if let Some(error) = state.error.as_deref() {
        (error.to_string(), danger)
    } else if let Some(status) = state.status.as_deref() {
        (status.to_string(), muted)
    } else if state.loading {
        ("正在读取核心配置…".to_string(), muted)
    } else if !state.live {
        ("核心未连接，显示已保存的设置".to_string(), muted)
    } else {
        (String::new(), muted)
    };
    let fourth_row = div()
        .h(px(16.))
        .w_full()
        .flex()
        .items_center()
        .text_xs()
        .text_color(note_color)
        .child(div().min_w_0().truncate().child(note));

    div()
        .id(SharedString::from("panel-controls"))
        .flex()
        .flex_col()
        .justify_between()
        .h(px(CONTROLS_HEIGHT))
        .w_full()
        .flex_shrink_0()
        .child(first_row)
        .child(second_row)
        .child(third_row)
        .child(fourth_row)
        .into_any_element()
}

/// The policy groups under the items of the panel.
///
/// One group can be opened to show its members: the members can be picked and
/// the group tested without opening the main window.
fn groups_view(
    state: &PanelGroupsState,
    group_scroll: &UniformListScrollHandle,
    member_scroll: &UniformListScrollHandle,
    cx: &mut Context<PanelView>,
) -> AnyElement {
    let refreshing = state.loading;
    let header = div()
        .flex()
        .items_center()
        .justify_between()
        .gap_2()
        .child(div().text_sm().font_semibold().child("策略组"))
        .child(
            Button::new("panel-groups-refresh")
                .secondary()
                .small()
                .icon(IconName::RefreshCw)
                .tooltip("刷新策略组")
                .loading(refreshing)
                .on_click(|_, _, cx| groups::refresh(cx)),
        );
    let opened = state
        .expanded
        .as_deref()
        .and_then(|name| state.groups.iter().position(|group| group.name == name));
    let body = match opened {
        Some(index) => group_detail_view(state, index, member_scroll, cx),
        None => group_list_view(state, group_scroll, member_scroll, cx),
    };
    div()
        .flex()
        .flex_col()
        .gap_2()
        .flex_1()
        .min_h_0()
        .w_full()
        .child(header)
        .child(body)
        .into_any_element()
}

/// The policy groups: every group with the member it points at.
///
/// The list is virtualized: only the rows in view are rendered. Every item is
/// one row tall plus the gap, the divider between two groups and the gap after
/// it, so the uniform list can lay the items out without measuring them. The
/// scrollbar lives in its own strip on the right, so it never covers the names
/// or the delays.
fn group_list_view(
    state: &PanelGroupsState,
    scroll: &UniformListScrollHandle,
    member_scroll: &UniformListScrollHandle,
    cx: &mut Context<PanelView>,
) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    let danger = cx.theme().danger;
    let accent = cx.theme().accent;
    let radius = cx.theme().radius;
    let border = cx.theme().border;
    let mut content = div()
        .id(SharedString::from("panel-group-list"))
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .gap_1();
    if let Some(error) = state.error.as_deref() {
        content = content.child(div().text_xs().text_color(danger).child(error.to_string()));
    }
    if state.groups.is_empty() {
        let message = if state.loading || !state.loaded {
            "正在读取策略组…"
        } else if state.error.is_some() {
            "暂时没有可显示的策略组。"
        } else {
            "还没有可用的策略组。"
        };
        return content
            .child(div().text_xs().text_color(muted).child(message))
            .into_any_element();
    }
    let groups = state.groups.clone();
    let count = groups.len();
    let reset_members = member_scroll.clone();
    let list = uniform_list(
        SharedString::from("panel-group-scroll"),
        count,
        move |range, _window, cx| {
            range
                .map(|index| {
                    let group = &groups[index];
                    let name = group.name.clone();
                    let current = groups::group_current_label(group);
                    let (delay, color) = delay_style(group.delay, cx);
                    let icon = group_icons::icon(group.icon.as_deref(), GROUP_ICON_SIZE, cx);
                    let last = index + 1 == count;
                    let row = div()
                        .id(SharedString::from(format!("panel-group-{}", group.name)))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .h(px(GROUP_ROW_HEIGHT))
                        .w_full()
                        .min_w_0()
                        .rounded(radius)
                        .cursor_pointer()
                        .hover(|this| this.bg(accent.opacity(0.08)))
                        .on_click({
                            let member_scroll = reset_members.clone();
                            move |_, _, cx| {
                                member_scroll.scroll_to_item(0, ScrollStrategy::Top);
                                groups::expand(cx, name.clone());
                            }
                        })
                        .child(icon)
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .flex_1()
                                .min_w_0()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_medium()
                                        .truncate()
                                        .child(group.name.clone()),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(muted)
                                        .truncate()
                                        .child(format!("当前：{current}")),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .flex_shrink_0()
                                .child(div().text_xs().text_color(color).child(delay))
                                .child(div().text_sm().text_color(muted).child("›")),
                        );
                    div()
                        .h(px(GROUP_ITEM_HEIGHT))
                        .w_full()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(row)
                        .child(div().h(px(LIST_GAP)).flex_shrink_0())
                        .child(
                            div()
                                .h(px(DIVIDER_HEIGHT))
                                .w_full()
                                .flex_shrink_0()
                                .when(!last, |this| this.bg(border)),
                        )
                        .child(div().h(px(LIST_GAP)).flex_shrink_0())
                })
                .collect::<Vec<_>>()
        },
    )
    .track_scroll(scroll)
    .flex_1()
    .min_w_0()
    .h_full();
    content
        .child(
            div().flex().flex_1().min_h_0().w_full().child(list).child(
                div()
                    .relative()
                    .w(px(SCROLLBAR_GUTTER))
                    .h_full()
                    .flex_shrink_0()
                    .child(
                        Scrollbar::vertical(scroll)
                            .id(SharedString::from("panel-group-scrollbar"))
                            .viewport_from_layout(),
                    ),
            ),
        )
        .into_any_element()
}

/// One open policy group: its members can be picked and the group tested.
///
/// The members are a virtualized list as well: only the rows in view are
/// rendered, every item is one row tall plus the gap after it, and the
/// scrollbar sits in its own strip on the right. A member that is an exit
/// group shows the node it points at, can be tested on its own and opens a
/// submenu of its nodes to pick one by hand.
fn group_detail_view(
    state: &PanelGroupsState,
    index: usize,
    scroll: &UniformListScrollHandle,
    cx: &mut Context<PanelView>,
) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    let danger = cx.theme().danger;
    let accent = cx.theme().accent;
    let radius = cx.theme().radius;
    let primary = cx.theme().primary;
    let foreground = cx.theme().foreground;
    let groups = state.groups.clone();
    let group = &groups[index];
    let testing = state.testing.iter().any(|name| name == &group.name);
    let test_name = group.name.clone();
    let icon = group_icons::icon(group.icon.as_deref(), GROUP_ICON_SIZE, cx);
    let top = div()
        .flex()
        .items_center()
        .gap_1()
        .child(
            Button::new("panel-group-back")
                .secondary()
                .small()
                .icon(IconName::ArrowLeft)
                .tooltip("返回")
                .on_click(|_, _, cx| groups::back(cx)),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .flex_1()
                .min_w_0()
                .child(icon)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_sm()
                        .font_semibold()
                        .truncate()
                        .child(group.name.clone()),
                ),
        )
        .child(
            Button::new("panel-group-test")
                .secondary()
                .small()
                .icon(IconName::Gauge)
                .tooltip(if testing { "测速中" } else { "测速" })
                .loading(testing)
                .disabled(testing)
                .on_click(move |_, _, cx| {
                    if !testing {
                        groups::test_group(cx, test_name.clone());
                    }
                }),
        );
    let current = groups::group_current_label(group);
    let current_line = div()
        .flex()
        .items_center()
        .gap_2()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_xs()
                .text_color(muted)
                .truncate()
                .child(format!("当前：{current}")),
        )
        .child(
            div()
                .text_xs()
                .text_color(muted)
                .child(format!("{} 个成员", group.members.len())),
        );
    let mut content = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .gap_2()
        .child(top)
        .child(current_line);
    if let Some(error) = state.error.as_deref() {
        content = content.child(div().text_xs().text_color(danger).child(error.to_string()));
    }
    if group.members.is_empty() {
        return content
            .child(div().text_xs().text_color(muted).child("这个组没有成员。"))
            .into_any_element();
    }
    let count = group.members.len();
    let selecting = state.selecting.clone();
    let testing_target = state.testing.clone();
    let list = uniform_list(
        SharedString::from("panel-group-members"),
        count,
        move |range, _window, cx| {
            range
                .map(|member_index| {
                    let group = &groups[index];
                    let member = &group.members[member_index];
                    let selected = group.current.as_deref() == Some(member.name.as_str());
                    let selecting_this = selecting.as_ref().is_some_and(|state| {
                        (state.group == group.name && state.member == member.name)
                            || (member.is_group && state.group == member.name)
                    });
                    let testing_this = testing_target.iter().any(|name| name == &member.name);
                    let member_name = member.name.clone();
                    let group_name = group.name.clone();
                    let (delay, color) = delay_style(member.delay, cx);
                    let name_color = if selected {
                        primary
                    } else if member.alive {
                        foreground
                    } else {
                        muted
                    };
                    let right: AnyElement = if selecting_this {
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child("切换中…")
                            .into_any_element()
                    } else {
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .flex_shrink_0()
                            .child(div().text_xs().text_color(color).child(delay))
                            .children(
                                selected.then(|| div().text_xs().text_color(primary).child("✓")),
                            )
                            .into_any_element()
                    };
                    let mut pick = div()
                        .id(SharedString::from(format!(
                            "panel-member-pick-{}-{}",
                            group.name, member.name
                        )))
                        .flex()
                        .items_center()
                        .gap_2()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .cursor_pointer()
                        .on_click(move |_, _, cx| {
                            cx.stop_propagation();
                            groups::select_member(cx, group_name.clone(), member_name.clone());
                        });
                    if member.is_group {
                        let current = member
                            .current
                            .clone()
                            .unwrap_or_else(|| "未选择".to_string());
                        pick = pick.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(1.))
                                .flex_1()
                                .min_w_0()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_medium()
                                        .truncate()
                                        .text_color(name_color)
                                        .child(member.name.clone()),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(muted)
                                        .truncate()
                                        .child(format!("当前：{current}")),
                                ),
                        );
                    } else {
                        pick = pick.child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_sm()
                                .truncate()
                                .text_color(name_color)
                                .child(member.name.clone()),
                        );
                    }
                    pick = pick.child(right);
                    let mut row = div()
                        .id(SharedString::from(format!(
                            "panel-member-{}-{}",
                            group.name, member.name
                        )))
                        .flex()
                        .items_center()
                        .gap_1()
                        .h(px(MEMBER_ROW_HEIGHT))
                        .w_full()
                        .min_w_0()
                        .rounded(radius)
                        .when(selected, |this| this.bg(accent.opacity(0.14)))
                        .hover(|this| this.bg(accent.opacity(0.08)))
                        .child(pick);
                    if member.is_group {
                        let test_exit_name = member.name.clone();
                        let test_button = Button::new(SharedString::from(format!(
                            "panel-exit-test-{}-{}",
                            group.name, member.name
                        )))
                        .secondary()
                        .small()
                        .icon(IconName::Gauge)
                        .tooltip(if testing_this {
                            "测速中"
                        } else {
                            "单独测速"
                        })
                        .loading(testing_this)
                        .disabled(testing_this)
                        .on_click(move |_, _, cx| {
                            cx.stop_propagation();
                            if !testing_this {
                                groups::test_exit(cx, test_exit_name.clone());
                            }
                        });
                        let exit_name = member.name.clone();
                        let nodes = member.nodes.clone();
                        let current_node = member.current.clone();
                        let menu_button = Button::new(SharedString::from(format!(
                            "panel-exit-menu-{}-{}",
                            group.name, member.name
                        )))
                        .secondary()
                        .small()
                        .icon(IconName::ChevronDown)
                        .tooltip("选择节点")
                        .dropdown_menu(move |menu, _window, _cx| {
                            let exit_name = exit_name.clone();
                            let nodes = nodes.clone();
                            let current_node = current_node.clone();
                            if nodes.is_empty() {
                                return menu
                                    .item(PopupMenuItem::new("没有可选的节点").disabled(true));
                            }
                            let mut menu = menu;
                            for node in &nodes {
                                let node_name = node.name.clone();
                                let selected = current_node.as_deref() == Some(node.name.as_str());
                                let exit_name = exit_name.clone();
                                menu = menu.item(
                                    PopupMenuItem::new(node.name.clone())
                                        .checked(selected)
                                        .on_click(move |_, _, cx| {
                                            cx.stop_propagation();
                                            groups::select_member(
                                                cx,
                                                exit_name.clone(),
                                                node_name.clone(),
                                            );
                                        }),
                                );
                            }
                            menu
                        });
                        row = row.child(test_button).child(menu_button);
                    }
                    div()
                        .h(px(MEMBER_ITEM_HEIGHT))
                        .w_full()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(row)
                        .child(div().h(px(LIST_GAP)).flex_shrink_0())
                })
                .collect::<Vec<_>>()
        },
    )
    .track_scroll(scroll)
    .flex_1()
    .min_w_0()
    .h_full();
    content
        .child(
            div().flex().flex_1().min_h_0().w_full().child(list).child(
                div()
                    .relative()
                    .w(px(SCROLLBAR_GUTTER))
                    .h_full()
                    .flex_shrink_0()
                    .child(
                        Scrollbar::vertical(scroll)
                            .id(SharedString::from("panel-group-members-scrollbar"))
                            .viewport_from_layout(),
                    ),
            ),
        )
        .into_any_element()
}

/// The short code of the use of the address, when IPOK gives one.
fn usage_code_badge(report: &Report, _cx: &mut Context<PanelView>) -> Option<AnyElement> {
    let code = report
        .usage_code
        .as_deref()
        .filter(|code| !code.is_empty())?;
    let color = ip_report::ink(ip_report::usage_hex(code));
    Some(
        div()
            .px_1p5()
            .py_0p5()
            .rounded_full()
            .bg(color.opacity(0.12))
            .text_xs()
            .font_medium()
            .text_color(color)
            .flex_shrink_0()
            .child(code.to_string())
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    // The parent's glob import brings in `gpui_kit::*`, whose `test` module
    // shadows the built-in `#[test]` attribute, so the imports are explicit.
    use super::{
        anchored_on, centered_on, groups_height, PanelTab, BRIEF_HEIGHT, CONTROLS_HEIGHT,
        DIVIDER_HEIGHT, GAP, GAP_BETWEEN, GROUP_ITEM_HEIGHT, GROUP_ROW_HEIGHT, LIST_GAP,
        MEMBER_ITEM_HEIGHT, MEMBER_ROW_HEIGHT, MEMORY_HEIGHT, PADDING, PANEL_HEIGHT, REPORT_HEIGHT,
        SIDE_GAP, TAB_BAR_HEIGHT, TRAFFIC_HEIGHT, WIDTH,
    };
    use gpui_kit::{point, px, size, Bounds, Size};

    /// The place of the icon of the menu bar, in physical pixels.
    fn icon(x: f64, width: f64, height: f64) -> tray_icon::Rect {
        tray_icon::Rect {
            position: tray_icon::dpi::PhysicalPosition::new(x, 0.0),
            size: tray_icon::dpi::PhysicalSize::new(width as u32, height as u32),
        }
    }

    /// The display the panel is on.
    fn display() -> Bounds<gpui_kit::Pixels> {
        Bounds::new(point(px(0.), px(0.)), size(px(1920.), px(1080.)))
    }

    #[test]
    fn the_panel_is_centered_on_the_icon() {
        let size = Size::new(px(WIDTH), px(200.));
        let place = centered_on(icon(876., 32., 30.), 1.0, size, display());
        // The icon is at 876..908, so its middle is 892; the panel is WIDTH
        // wide, so it starts at 892 - WIDTH / 2.
        assert_eq!(place.origin.x, px(892. - WIDTH / 2.0));
        assert_eq!(place.size, size);
    }

    #[test]
    fn the_panel_is_below_the_menu_bar() {
        let size = Size::new(px(WIDTH), px(200.));
        let place = centered_on(icon(876., 32., 30.), 1.0, size, display());
        // The menu bar is 30 points tall here, and the panel hangs a little
        // below it.
        assert_eq!(place.origin.y, px(30. + GAP));
    }

    #[test]
    fn the_icon_is_measured_in_physical_pixels() {
        let size = Size::new(px(WIDTH), px(200.));
        // On a display with two pixels per point, the icon is twice as far
        // from the left edge in pixels, and the panel lands on the same place
        // in points.
        let place = centered_on(icon(1752., 64., 60.), 2.0, size, display());
        assert_eq!(place.origin.x, px(892. - WIDTH / 2.0));
        assert_eq!(place.origin.y, px(30. + GAP));
    }

    #[test]
    fn the_panel_stays_on_the_display() {
        let size = Size::new(px(WIDTH), px(200.));
        // An icon at the right edge of the display: the panel would hang over
        // it, so it is moved back.
        let place = centered_on(icon(1888., 32., 30.), 1.0, size, display());
        assert_eq!(place.origin.x, px(1920. - WIDTH - SIDE_GAP));
    }

    #[test]
    fn the_tabs_are_the_brief_and_the_core_settings() {
        assert_eq!(PanelTab::ALL.map(|tab| tab.label()), ["简报", "内核设置"]);
        for (index, tab) in PanelTab::ALL.iter().enumerate() {
            assert_eq!(tab.index(), index);
            assert_eq!(PanelTab::from_index(index), Some(*tab));
        }
        assert_eq!(PanelTab::from_index(PanelTab::ALL.len()), None);
        assert_eq!(PanelTab::default(), PanelTab::Brief);
    }

    #[test]
    fn the_brief_tab_holds_the_three_items_fixed() {
        assert_eq!(
            BRIEF_HEIGHT,
            REPORT_HEIGHT
                + TRAFFIC_HEIGHT
                + MEMORY_HEIGHT
                + DIVIDER_HEIGHT * 2.0
                + GAP_BETWEEN * 4.0
        );
    }

    #[test]
    fn the_policy_groups_fill_the_room_the_tabs_leave() {
        // The old panel had a fixed 244 for the groups; both tabs give more
        // than that, and the core tab more than the brief.
        let brief = groups_height(PanelTab::Brief);
        let core = groups_height(PanelTab::Core);
        assert_eq!(
            brief,
            PANEL_HEIGHT
                - (PADDING * 2.0
                    + TAB_BAR_HEIGHT
                    + GAP_BETWEEN * 3.0
                    + DIVIDER_HEIGHT
                    + BRIEF_HEIGHT)
        );
        assert_eq!(
            core,
            PANEL_HEIGHT
                - (PADDING * 2.0
                    + TAB_BAR_HEIGHT
                    + GAP_BETWEEN * 3.0
                    + DIVIDER_HEIGHT
                    + CONTROLS_HEIGHT)
        );
        assert!(brief > 244.0, "brief gives the groups {brief}");
        assert!(core > brief, "core {core} is not taller than brief {brief}");
    }

    #[test]
    fn the_list_rows_keep_a_uniform_height_and_leave_room_for_the_scrollbar() {
        // A uniform list measures the first item and lays every other item out
        // with the same height: the row, the gap, the divider and the gap.
        assert_eq!(
            GROUP_ITEM_HEIGHT,
            GROUP_ROW_HEIGHT + LIST_GAP * 2.0 + DIVIDER_HEIGHT
        );
        assert_eq!(MEMBER_ITEM_HEIGHT, MEMBER_ROW_HEIGHT + LIST_GAP);
        // The scrollbar is 16 points wide; the strip beside the list holds it
        // without covering the content (checked at compile time beside the
        // constant).
    }

    #[test]
    fn the_panel_hangs_under_the_floating_window() {
        let panel_size = Size::new(px(WIDTH), px(400.));
        let anchor = Bounds::new(point(px(900.), px(300.)), Size::new(px(128.), px(46.)));
        let place = anchored_on(anchor, panel_size, display());
        // The middle of the floating window is 964, the panel starts at 804.
        assert_eq!(place.origin.x, px(964. - WIDTH / 2.0));
        assert_eq!(place.origin.y, px(346. + GAP));
    }

    #[test]
    fn the_panel_goes_above_a_floating_window_near_the_bottom() {
        let panel_size = Size::new(px(WIDTH), px(400.));
        let anchor = Bounds::new(point(px(900.), px(1000.)), Size::new(px(128.), px(46.)));
        let place = anchored_on(anchor, panel_size, display());
        assert_eq!(place.origin.y, px(1000. - GAP - 400.));
    }

    #[test]
    fn the_panel_stays_on_the_display_under_the_right_edge() {
        let panel_size = Size::new(px(WIDTH), px(400.));
        let anchor = Bounds::new(point(px(1900.), px(300.)), Size::new(px(128.), px(46.)));
        let place = anchored_on(anchor, panel_size, display());
        assert_eq!(place.origin.x, px(1920. - WIDTH - SIDE_GAP));
    }

    #[test]
    fn the_panel_goes_above_the_tray_when_the_screen_below_is_full() {
        let panel_size = Size::new(px(WIDTH), px(400.));
        let anchor = Bounds::new(point(px(876.), px(1000.)), Size::new(px(32.), px(30.)));
        let place = anchored_on(anchor, panel_size, display());
        assert_eq!(place.origin.y, px(1000. - GAP - 400.));
    }
}
