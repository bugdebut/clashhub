//! The panel of the icon in the menu bar.
//!
//! Clicking the icon opens this panel: a small window with a few things about
//! the program at a glance — the report of the address the machine goes out by,
//! the traffic of the core and the memory it takes. Which of them are shown is
//! a preference of the program, so it is set in the program configuration.
//!
//! The panel is a window of its own, so it works whether the main window is
//! open or not. The numbers in it follow the core, because the program draws
//! every window again when a new sample of the traffic or of the memory
//! arrives.

use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::features::core_stats::{StatsReader, StatsState};
use crate::features::ipok::{IpReportState, Report};
use crate::features::node_latency::{band, Band};
use crate::features::panel::group_icons;
use crate::features::panel::groups::{self, PanelGroup, PanelGroupsState, GROUPS_HEIGHT};
use crate::features::panel::{self, PanelItem};
use crate::pages::components::core_charts;
use crate::pages::components::ip_report;

/// The width of the panel.
const WIDTH: f32 = 320.0;
/// The height of the item of the report: the address is big and the score has
/// the band beside it, so the item is taller than the others.
const REPORT_HEIGHT: f32 = 70.0;
/// The height of the item of the traffic: the plot of it and the rates.
const TRAFFIC_HEIGHT: f32 = 60.0;
/// The height of the item of the memory: one line of text.
const MEMORY_HEIGHT: f32 = 24.0;
/// The space between the items.
const GAP_BETWEEN: f32 = 12.0;
/// The space around the items.
const PADDING: f32 = 16.0;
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
}

impl Global for PanelTarget {}

/// Whether the panel is open.
pub fn is_open(cx: &mut App) -> bool {
    cx.default_global::<PanelTarget>().window.is_some()
}

/// Opens the panel, or closes it when it is already open.
pub fn toggle(cx: &mut App) {
    let handle = cx.default_global::<PanelTarget>().window.take();
    if let Some(handle) = handle {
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
    open(cx);
}

/// Opens the panel in a window of its own.
fn open(cx: &mut App) {
    // The policy groups are shown under the items of the panel; opening the
    // panel reads them again in the background.
    groups::open(cx);
    let items = panel::enabled_items(cx);
    let bounds = panel_bounds(cx, &items);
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

/// Where the panel is opened: under the icon of the menu bar.
fn panel_bounds(cx: &mut App, items: &[PanelItem]) -> Bounds<Pixels> {
    let size = Size::new(px(WIDTH), px(panel_height(items)));
    let display = cx.primary_display().map(|display| display.bounds());
    let Some(display) = display else {
        return Bounds::new(point(px(0.), px(0.)), size);
    };

    // The icon of the menu bar, in physical pixels.
    let Some(rect) = crate::tray::icon_rect(cx) else {
        return top_right(display, size);
    };
    // The icon is in physical pixels, the panel is in points: the scale of the
    // display tells how many pixels a point is.
    let scale = crate::tray::icon_scale();
    if !(0.5..=4.0).contains(&scale) {
        return top_right(display, size);
    }
    centered_on(rect, scale, size, display)
}

/// The height of the panel with the given items and the policy groups.
///
/// The policy groups sit under the items and always take the same height, so
/// the last child is one more than the list of items: there is a gap between
/// every item and the groups as well.
fn panel_height(items: &[PanelItem]) -> f32 {
    PADDING * 2.0
        + items.iter().map(|item| item_height(*item)).sum::<f32>()
        + GROUPS_HEIGHT
        + GAP_BETWEEN * items.len() as f32
}

/// The height of one item of the panel.
fn item_height(item: PanelItem) -> f32 {
    match item {
        PanelItem::Report => REPORT_HEIGHT,
        PanelItem::Traffic => TRAFFIC_HEIGHT,
        PanelItem::Memory => MEMORY_HEIGHT,
    }
}

/// The place of the panel: centered on the icon of the menu bar.
///
/// The middle of the panel is the middle of the icon. The panel still has to
/// stay on the display, so it is moved back to the display when it would hang
/// over its edge.
fn centered_on(
    icon: tray_icon::Rect,
    scale: f32,
    size: Size<Pixels>,
    display: Bounds<Pixels>,
) -> Bounds<Pixels> {
    // The middle of the icon.
    let middle = px((icon.position.x + icon.size.width as f64 / 2.0) as f32 / scale);
    // The bottom of the menu bar is the bottom of the icon.
    let bottom = px(icon.size.height as f32 / scale);
    let x = middle - size.width / 2.0;
    let y = bottom + px(GAP);
    // The panel has to stay on the display.
    let left = display.left() + px(SIDE_GAP);
    let right = display.right() - size.width - px(SIDE_GAP);
    let x = x.max(left).min(right);
    Bounds::new(point(x, y), size)
}

/// The place of the panel when the icon of the menu bar is not known: the top
/// right corner of the display.
fn top_right(display: Bounds<Pixels>, size: Size<Pixels>) -> Bounds<Pixels> {
    let x = display.right() - size.width - px(SIDE_GAP);
    let y = display.top() + px(MENU_BAR_THICKNESS) + px(GAP);
    Bounds::new(point(x, y), size)
}

/// The content of the panel.
struct PanelView {
    /// Whether the panel was the window the user was in.
    ///
    /// The user clicks somewhere else to get rid of the panel; the panel is
    /// not the active window any more then, and that is when it closes. The
    /// panel can also lose the focus right after it was opened (when the
    /// program was in the background), and that must not close it at once.
    was_active: bool,
    /// The one that hears that the panel lost the focus.
    ///
    /// It has to live as long as the panel: dropping it would stop the
    /// program from hearing anything.
    activation: Option<Subscription>,
}

impl PanelView {
    fn new() -> Self {
        Self {
            was_active: false,
            activation: None,
        }
    }
}

impl Render for PanelView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Clicking somewhere else closes the panel: the panel is not the
        // active window any more then.
        if self.activation.is_none() {
            self.activation = Some(cx.observe_window_activation(window, |view, window, cx| {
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
        self.was_active = window.is_window_active();

        let items = panel::enabled_items(cx);
        let report = cx.default_global::<IpReportState>().clone();
        let stats = cx.default_global::<StatsReader>().state.clone();
        let groups_state = cx.default_global::<PanelGroupsState>().clone();

        div()
            .flex()
            .flex_col()
            .gap(px(GAP_BETWEEN))
            .px(px(PADDING))
            .py(px(PADDING))
            .bg(cx.theme().background)
            .rounded(cx.theme().radius_lg)
            .children(
                items
                    .into_iter()
                    .map(|item| item_view(item, &report, &stats, cx)),
            )
            .child(groups_view(&groups_state, cx))
            .into_any_element()
    }
}

/// One item of the panel: what it says.
fn item_view(
    item: PanelItem,
    report: &IpReportState,
    stats: &StatsState,
    cx: &mut Context<PanelView>,
) -> AnyElement {
    match item {
        PanelItem::Report => report_view(report, cx),
        PanelItem::Traffic => traffic_view(stats, cx),
        PanelItem::Memory => div()
            .text_sm()
            .child(core_charts::memory_text(stats))
            .into_any_element(),
    }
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
                .gap_3()
                .min_w_0()
                .child(
                    div()
                        .text_xl()
                        .font_semibold()
                        .truncate()
                        .child(report.ip.clone()),
                )
                .child(ip_report::risk_with_band(report, cx)),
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
fn delay_style(delay: Option<u64>, cx: &mut Context<PanelView>) -> (String, Hsla) {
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

/// The policy groups under the items of the panel.
///
/// One group can be opened to show its members: the members can be picked and
/// the group tested without opening the main window.
fn groups_view(state: &PanelGroupsState, cx: &mut Context<PanelView>) -> AnyElement {
    let refreshing = state.loading;
    let header = div()
        .flex()
        .items_center()
        .justify_between()
        .gap_2()
        .child(div().text_sm().font_semibold().child("策略组"))
        .child(
            Button::new("panel-groups-refresh")
                .ghost()
                .small()
                .icon(IconName::RefreshCw)
                .tooltip("刷新策略组")
                .loading(refreshing)
                .on_click(|_, _, cx| groups::refresh(cx)),
        );
    let body = match state
        .expanded
        .as_deref()
        .and_then(|name| state.groups.iter().find(|group| group.name == name))
    {
        Some(group) => group_detail_view(state, group, cx),
        None => group_list_view(state, cx),
    };
    div()
        .flex()
        .flex_col()
        .gap_2()
        .h(px(GROUPS_HEIGHT))
        .flex_shrink_0()
        .child(header)
        .child(body)
        .into_any_element()
}

/// The policy groups: every group with the member it points at.
fn group_list_view(state: &PanelGroupsState, cx: &mut Context<PanelView>) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    let danger = cx.theme().danger;
    let accent = cx.theme().accent;
    let radius = cx.theme().radius;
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
    let rows = state.groups.iter().map(|group| {
        let name = group.name.clone();
        let current = group
            .current
            .clone()
            .unwrap_or_else(|| "未选择".to_string());
        let (delay, color) = delay_style(group.delay, cx);
        let icon = group_icons::icon(group.icon.as_deref(), GROUP_ICON_SIZE, cx);
        div()
            .id(SharedString::from(format!("panel-group-{}", group.name)))
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .px_2()
            .py_1p5()
            .rounded(radius)
            .cursor_pointer()
            .hover(|this| this.bg(accent.opacity(0.08)))
            .on_click(move |_, _, cx| groups::expand(cx, name.clone()))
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
            )
    });
    content
        .child(
            div()
                .id(SharedString::from("panel-group-scroll"))
                .flex()
                .flex_col()
                .gap_1()
                .flex_1()
                .min_h_0()
                .overflow_y_scrollbar()
                .children(rows),
        )
        .into_any_element()
}

/// One open policy group: its members can be picked and the group tested.
fn group_detail_view(
    state: &PanelGroupsState,
    group: &PanelGroup,
    cx: &mut Context<PanelView>,
) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    let danger = cx.theme().danger;
    let accent = cx.theme().accent;
    let radius = cx.theme().radius;
    let primary = cx.theme().primary;
    let foreground = cx.theme().foreground;
    let testing = state.testing.as_deref() == Some(group.name.as_str());
    let can_test = state.testing.is_none();
    let test_name = group.name.clone();
    let icon = group_icons::icon(group.icon.as_deref(), GROUP_ICON_SIZE, cx);
    let top = div()
        .flex()
        .items_center()
        .gap_1()
        .child(
            Button::new("panel-group-back")
                .ghost()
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
                .ghost()
                .small()
                .icon(IconName::Gauge)
                .tooltip(if testing { "测速中" } else { "测速" })
                .loading(testing)
                .on_click(move |_, _, cx| {
                    if can_test {
                        groups::test_group(cx, test_name.clone());
                    }
                }),
        );
    let current = group
        .current
        .clone()
        .unwrap_or_else(|| "未选择".to_string());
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
    let rows = group.members.iter().map(|member| {
        let selected = group.current.as_deref() == Some(member.name.as_str());
        let selecting = state.selecting.as_deref() == Some(member.name.as_str());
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
        let right: AnyElement = if selecting {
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
                .children(selected.then(|| div().text_xs().text_color(primary).child("✓")))
                .into_any_element()
        };
        div()
            .id(SharedString::from(format!(
                "panel-member-{}-{}",
                group.name, member.name
            )))
            .flex()
            .items_center()
            .gap_2()
            .px_2()
            .py_1p5()
            .rounded(radius)
            .cursor_pointer()
            .when(selected, |this| this.bg(accent.opacity(0.14)))
            .hover(|this| this.bg(accent.opacity(0.08)))
            .on_click(move |_, _, cx| {
                groups::select_member(cx, group_name.clone(), member_name.clone())
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_sm()
                    .truncate()
                    .text_color(name_color)
                    .child(member.name.clone()),
            )
            .child(right)
    });
    content
        .child(
            div()
                .id(SharedString::from("panel-group-members"))
                .flex()
                .flex_col()
                .gap_1()
                .flex_1()
                .min_h_0()
                .overflow_y_scrollbar()
                .children(rows),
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
        centered_on, item_height, panel_height, PanelItem, GAP, GAP_BETWEEN, GROUPS_HEIGHT,
        PADDING, SIDE_GAP, WIDTH,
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
        // The icon is at 876..908, so its middle is 892; the panel is 320
        // wide, so it starts at 892 - 160.
        assert_eq!(place.origin.x, px(732.));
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
    fn the_panel_has_room_for_the_policy_groups() {
        assert_eq!(
            panel_height(&[PanelItem::Report]),
            PADDING * 2.0 + item_height(PanelItem::Report) + GROUPS_HEIGHT + GAP_BETWEEN
        );
        assert_eq!(
            panel_height(&[PanelItem::Report, PanelItem::Traffic, PanelItem::Memory]),
            PADDING * 2.0
                + item_height(PanelItem::Report)
                + item_height(PanelItem::Traffic)
                + item_height(PanelItem::Memory)
                + GROUPS_HEIGHT
                + GAP_BETWEEN * 3.0
        );
    }
}
