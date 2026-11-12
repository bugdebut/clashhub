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

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;

use crate::features::cleanip::CleanIpState;
use crate::features::core_stats::{StatsReader, StatsState};
use crate::features::panel::{self, PanelItem};
use crate::pages::components::core_charts;

/// The width of the panel.
const WIDTH: f32 = 320.0;
/// The height of one item of the panel.
const ITEM_HEIGHT: f32 = 56.0;
/// The space around the items.
const PADDING: f32 = 16.0;
/// The space between the icon of the menu bar and the panel.
const GAP: f32 = 6.0;
/// The space between the icon of the menu bar and the edge of the panel.
const SIDE_GAP: f32 = 8.0;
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
}

impl Global for PanelTarget {}

/// Opens the panel, or closes it when it is already open.
pub fn toggle(cx: &mut App) {
    let handle = cx.default_global::<PanelTarget>().window.take();
    if let Some(handle) = handle {
        // The window may be closed already; then a new one is opened.
        if handle
            .update(cx, |_, window, _| window.remove_window())
            .is_ok()
        {
            return;
        }
    }
    open(cx);
}

/// Opens the panel in a window of its own.
fn open(cx: &mut App) {
    let items = panel::enabled_items(cx);
    let bounds = panel_bounds(cx, items.len());
    let options = WindowOptions {
        // The panel floats above the other windows and does not take the
        // focus: it is read, not used.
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
        focus: false,
        show: true,
        is_resizable: false,
        is_movable: false,
        ..WindowOptions::default()
    };
    let Ok((handle, _)) = gpui_kit::open_window(options, cx, |_, cx| {
        let view: Entity<PanelView> = cx.new(|_| PanelView::new());
        view
    }) else {
        return;
    };
    cx.default_global::<PanelTarget>().window = Some(handle);
}

/// Where the panel is opened: under the icon of the menu bar.
fn panel_bounds(cx: &mut App, items: usize) -> Bounds<Pixels> {
    let size = Size::new(px(WIDTH), px(PADDING * 2.0 + items as f32 * ITEM_HEIGHT));
    let display = cx.primary_display().map(|display| display.bounds());
    let Some(display) = display else {
        return Bounds::new(point(px(0.), px(0.)), size);
    };

    // The icon of the menu bar, in physical pixels.
    let Some(rect) = crate::tray::icon_rect(cx) else {
        return top_right(display, size);
    };
    let scale = rect.size.height as f32 / MENU_BAR_THICKNESS;
    if !(0.5..=4.0).contains(&scale) {
        return top_right(display, size);
    }
    let right = px((rect.position.x + rect.size.width as f64) as f32 / scale);
    let bottom = px((rect.position.y + rect.size.height as f64) as f32 / scale);
    let x = right - size.width;
    let y = bottom + px(GAP);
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
struct PanelView;

impl PanelView {
    fn new() -> Self {
        Self
    }
}

impl Render for PanelView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let items = panel::enabled_items(cx);
        let report = cx.default_global::<CleanIpState>().clone();
        let stats = cx.default_global::<StatsReader>().state.clone();

        div()
            .flex()
            .flex_col()
            .gap_3()
            .px(px(PADDING))
            .py(px(PADDING))
            .bg(cx.theme().background)
            .border_1()
            .border_color(cx.theme().border)
            .rounded(cx.theme().radius_lg)
            .children(
                items
                    .into_iter()
                    .map(|item| item_view(item, &report, &stats, cx)),
            )
            .into_any_element()
    }
}

/// One item of the panel: its name and the one line that says it.
fn item_view(
    item: PanelItem,
    report: &CleanIpState,
    stats: &StatsState,
    cx: &mut Context<PanelView>,
) -> impl IntoElement {
    let value = match item {
        PanelItem::Report => report_line(report),
        PanelItem::Traffic => core_charts::traffic_text(stats),
        PanelItem::Memory => core_charts::memory_text(stats),
    };
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(item.label()),
        )
        .child(div().text_sm().child(value))
}

/// The report in one line: the address, where it is and the score.
///
/// The network the address belongs to is left out: the line has to stay on one
/// line, and the place says more than the network does.
fn report_line(state: &CleanIpState) -> String {
    let Some(report) = state.report.as_ref() else {
        return match (state.error.as_deref(), state.loading) {
            (Some(error), _) => format!("报告没有读出来：{error}"),
            (None, true) => "正在读取报告…".to_string(),
            (None, false) => "还没有报告。".to_string(),
        };
    };
    let mut parts = vec![report.ip.clone()];
    if !report.location.is_empty() {
        parts.push(report.location.clone());
    }
    let score = match report.score {
        Some(score) => [report.grade.clone(), Some(score.to_string())]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" "),
        None => report.score_note.clone().unwrap_or_default(),
    };
    if !score.is_empty() {
        parts.push(score);
    }
    parts.join(" · ")
}
