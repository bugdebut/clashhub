//! The overview of the program.
//!
//! The page is a grid of three cards: the report of the address the machine
//! goes out by, the memory the core takes, and the traffic of the core. The
//! grid is the one of GPUI Kit, so the cards can be dragged and resized.

use gpui_kit::assets::IconName;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::grid_layout::{grid_layout, GridArea, GridItem, GridLayoutState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::App;
use crate::features::core_stats::StatsReader;
use crate::features::ipok::{self, Report};
use crate::pages::components::core_charts;
use crate::pages::components::ip_report;
use crate::pages::settings::app_entity;

/// The id of the card with the report of the address.
const REPORT_ITEM: &str = "report";
/// The id of the card with the traffic of the core.
const TRAFFIC_ITEM: &str = "traffic";
/// The id of the card with the memory of the core.
const MEMORY_ITEM: &str = "memory";

/// Page ID: page.dashboard
/// Aliases: 概览页, 首页, 仪表盘
pub fn render(app: &App, window: &mut Window, cx: &mut Context<App>) -> Div {
    // The grid keeps its own state — where the cards sit — so it is kept in the
    // window and not made anew every frame.
    let grid = window.use_keyed_state("dashboard-grid", cx, |_, cx| {
        GridLayoutState::new(cx).default_areas([
            // The report is tall and narrow; the two charts sit beside it.
            GridArea::new(REPORT_ITEM)
                .col(0)
                .row(0)
                .col_span(4)
                .row_span(6),
            GridArea::new(TRAFFIC_ITEM)
                .col(4)
                .row(0)
                .col_span(8)
                .row_span(3),
            GridArea::new(MEMORY_ITEM)
                .col(4)
                .row(3)
                .col_span(8)
                .row_span(3),
        ])
    });

    div().size_full().child(
        div()
            .size_full()
            .p_6()
            .flex()
            .flex_col()
            .gap_4()
            .overflow_y_scrollbar()
            .child(div().text_xl().font_semibold().child("概览"))
            .child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child("内核的连接、流量与内存，以及本机的出口地址。"),
            )
            .child(
                grid_layout("dashboard-grid", &grid, cx)
                    .row_height(rems(6.))
                    .item(
                        GridItem::new(REPORT_ITEM)
                            .rounded(cx.theme().radius_lg)
                            .child(crate::timed::timed("report-card", report_card(app, cx))),
                    )
                    .item(
                        GridItem::new(TRAFFIC_ITEM)
                            .rounded(cx.theme().radius_lg)
                            .child(crate::timed::timed("traffic-card", traffic_card(cx))),
                    )
                    .item(
                        GridItem::new(MEMORY_ITEM)
                            .rounded(cx.theme().radius_lg)
                            .child(crate::timed::timed("memory-card", memory_card(cx))),
                    ),
            )
            .into_any_element(),
    )
}

/// The card with the traffic of the core.
///
/// The card fills the cell of the grid it sits in, so the chart takes the room
/// that is left under the title. The chart draws itself in that room, so it
/// follows the cell when the user resizes it.
fn traffic_card(cx: &mut Context<App>) -> impl IntoElement {
    let state = cx.default_global::<StatsReader>().state.clone();
    let points = core_charts::traffic_points(&state.traffic);

    let title = div()
        .w_full()
        .flex()
        .flex_col()
        .gap_1()
        .child(div().text_sm().font_semibold().child("流量信息"))
        .child(
            div()
                .w_full()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .id("core-traffic-status")
                        .aria_label("内核流量状态")
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(core_charts::traffic_text(&state)),
                )
                .child(core_charts::traffic_legend(cx)),
        );

    chart_card(title, core_charts::traffic_chart(points, cx), cx)
}

/// The card with the memory the core takes.
///
/// The card fills the cell of the grid it sits in, so the chart takes the room
/// that is left under the title.
fn memory_card(cx: &mut Context<App>) -> impl IntoElement {
    let state = cx.default_global::<StatsReader>().state.clone();
    let points = core_charts::memory_points(&state.memory);

    let title = div()
        .flex()
        .flex_col()
        .gap_1()
        .child(div().text_sm().font_semibold().child("内存占用"))
        .child(
            div()
                .id("core-memory-status")
                .aria_label("内核内存状态")
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(core_charts::memory_text(&state)),
        );

    chart_card(title, core_charts::memory_chart(points, cx), cx)
}

/// A card of the grid that holds a chart.
///
/// The card is a column that fills the cell of the grid: the title sits at the
/// top, and the chart takes the room that is left. The chart draws itself in
/// the room it is given, so it follows the cell when the user resizes it.
fn chart_card(
    title: impl IntoElement,
    chart: impl IntoElement,
    cx: &mut Context<App>,
) -> impl IntoElement {
    div()
        .size_full()
        .flex()
        .flex_col()
        .gap_2()
        .overflow_hidden()
        .rounded(cx.theme().radius_lg)
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().background)
        .p_4()
        .child(title)
        .child(div().flex_1().min_h_0().child(chart))
}

/// A card of the grid that holds text.
///
/// The card fills the cell of the grid, and the text scrolls in it when it is
/// longer than the cell. A marked card is drawn with the colour of the theme,
/// so the user sees which card is meant.
fn text_card(
    title: impl IntoElement,
    text: impl IntoElement,
    marked: bool,
    cx: &mut Context<App>,
) -> impl IntoElement {
    div()
        .size_full()
        .flex()
        .flex_col()
        .gap_2()
        .overflow_hidden()
        .rounded(cx.theme().radius_lg)
        .border_1()
        .border_color(cx.theme().border)
        .when(marked, |this| {
            // The primary colour of the theme is a brand colour, so the mark
            // shows whatever the theme is.
            this.border_color(cx.theme().primary)
                .shadow(vec![BoxShadow::new(
                    px(0.),
                    px(0.),
                    cx.theme().primary.opacity(0.7),
                )
                .blur_radius(px(12.))
                .spread_radius(px(1.))])
        })
        .bg(cx.theme().background)
        .p_4()
        .child(title)
        .child(div().flex_1().min_h_0().overflow_y_scrollbar().child(text))
}

/// The card of the CleanIP report: the address the machine goes out by, the
/// score it has and what the report says about it.
///
/// The report is drawn compactly: one line for the address, and one line for
/// every section of it. The values are coloured by how good they are.
fn report_card(app: &App, cx: &mut Context<App>) -> impl IntoElement {
    // The report belongs to the program, so it is read from the global.
    let state = cx.default_global::<ipok::IpReportState>().clone();
    let title = div()
        .flex()
        .items_center()
        .justify_between()
        .w_full()
        .gap_2()
        .child(div().text_sm().font_semibold().child("IP 综合报告"))
        .child(
            div()
                .flex()
                .items_center()
                .gap_1()
                .child(
                    Button::new("ipok-refresh")
                        .ghost()
                        .small()
                        .icon(IconName::RefreshCw)
                        .tooltip(refresh_tip(&state.quota_remaining))
                        // While the report is read, the button shows a spinner.
                        .loading(state.loading)
                        .on_click(|_, window, cx| {
                            if let Some(entity) = app_entity(window, cx) {
                                entity.update(cx, |app, cx| app.refresh_ip_report(cx));
                            }
                        }),
                )
                .child(ip_report::site_brand(cx)),
        );

    let content = match state.report.clone() {
        Some(report) => {
            // A report that could not be read again is still shown: it is the
            // last thing the site said, and the reason it was not read again is
            // written above it.
            let notice = state.error.clone().map(|error| {
                div()
                    .text_xs()
                    .text_color(cx.theme().warning)
                    .child(format!("{error}；下面是上一次的结果"))
                    .into_any_element()
            });
            div()
                .flex()
                .flex_col()
                .gap_2()
                .children(notice)
                .child(report_view(&report, cx))
                .into_any_element()
        }
        None => div()
            .text_sm()
            .text_color(cx.theme().muted_foreground)
            .child(match (&state.error, state.loading) {
                (Some(error), _) => format!("报告没有读出来：{error}"),
                (None, true) => "正在读取报告…".to_string(),
                (None, false) => "还没有报告。".to_string(),
            })
            .into_any_element(),
    };

    // The report is longer than the cell, so it scrolls in it.
    text_card(title, content, app.highlight_report, cx)
}

/// The report itself: the address, the score and what the report says.
///
/// The address is big, because it is what the report is about; the grade and
/// the score sit to the right of it, the score in a circle. Under it is where
/// the address is, with the flag of the country. What the report says about
/// the address is under that, every section of it.
fn report_view(report: &Report, cx: &mut Context<App>) -> impl IntoElement {
    // The place, the network and what the address is: one line, because the
    // card has one line for it.
    let mut parts = vec![report.place.clone(), report.network.clone()];
    parts.extend(report.kind.clone());
    parts.extend(report.usage.clone());
    let place = parts
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");

    // The flag follows the country code IPOK gives ✓, drawn from the icon set
    // the rest of the program draws flags with ✓.
    let flag_picture = ip_report::flag(report, cx);
    div()
        .flex()
        .flex_col()
        .gap_2()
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
                .gap_2()
                .min_w_0()
                .children(flag_picture.map(|image| {
                    img(ImageSource::Render(image))
                        .size(px(16.0))
                        .object_fit(ObjectFit::Contain)
                        .into_any_element()
                }))
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .truncate()
                        .child(place),
                ),
        )
        .when(!report.dimensions.is_empty(), |this| {
            this.child(items_view("参考维度", &report.dimensions, cx))
        })
        .when(!report.risks.is_empty(), |this| {
            this.child(items_view("风险检测", &report.risks, cx))
        })
        .when(!report.scenes.is_empty(), |this| {
            this.child(items_view("场景适配", &report.scenes, cx))
        })
        .when(!report.services.is_empty(), |this| {
            this.child(items_view("服务可用性", &report.services, cx))
        })
        .when(!report.notes.is_empty(), |this| {
            this.child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(report.notes.join(" · ")),
            )
        })
        // The interface requires the source to be named and linked wherever its
        // data is shown ✓; the time says how old the judgement is ✓.
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(assessed_text(report)),
                )
                .child(ip_report::site_brand(cx)),
        )
}

/// When IPOK judged the address.
fn assessed_text(report: &Report) -> String {
    match report.assessed_at.as_deref() {
        // The time is written the way the rest of the program writes one:
        // "2026-12-14 12:23".
        Some(at) => format!("评估于 {}", at.get(..16).unwrap_or(at).replace('T', " ")),
        None => String::new(),
    }
}

/// What the button that reads the report again says it will cost.
fn refresh_tip(quota_remaining: &Option<u32>) -> String {
    match quota_remaining {
        Some(remaining) => format!("刷新报告（今天还能查 {remaining} 次）"),
        None => "刷新报告".to_string(),
    }
}

/// One section of the report: the name of it and what it found.
///
/// The values are coloured by how good they are, so the section can be read
/// at a glance.
fn items_view(title: &str, items: &[(String, String)], cx: &mut Context<App>) -> impl IntoElement {
    // Every item is a small block: the name of the item above, what was found
    // below. The blocks stand next to each other as long as there is room, and
    // the one that does not fit goes to the next line. The block has a fixed
    // width, so the findings line up in a column.
    let mut blocks = div().flex().flex_wrap().gap_x_4().gap_y_2();
    for (label, value) in items {
        let color = value_color(value, cx).unwrap_or(cx.theme().foreground);
        blocks = blocks.child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap_0p5()
                .w(px(ITEM_WIDTH))
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(label.clone()),
                )
                .child(
                    div()
                        .text_sm()
                        .font_semibold()
                        .text_color(color)
                        .child(value.clone()),
                ),
        );
    }
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .text_sm()
                .font_semibold()
                .text_color(cx.theme().foreground)
                .child(title.to_string()),
        )
        .child(blocks)
}

/// The width of one item of a section of the report.
///
/// The name of the item is above the finding, so the block only has to be as
/// wide as the longest name.
const ITEM_WIDTH: f32 = 72.0;

/// The colour of a value of the report.
fn value_color(value: &str, cx: &mut Context<App>) -> Option<Hsla> {
    let text = value.trim();
    if let Ok(number) = text.parse::<u32>() {
        // The number is a risk: the higher it is, the worse the address.
        return Some(ip_report::risk_color(number, None, cx));
    }
    // A count of something ("2 项").
    if let Some(count) = text
        .split_whitespace()
        .next()
        .and_then(|first| first.parse::<u32>().ok())
    {
        return Some(if count == 0 {
            cx.theme().success
        } else {
            cx.theme().danger
        });
    }
    match text {
        // Nothing was found: that is good news.
        "未检出" | "未命中" => Some(cx.theme().success),
        "未测" | "—" => Some(cx.theme().muted_foreground),
        // Not suitable.
        "不宜" => Some(cx.theme().danger),
        // Use with care.
        "谨慎" => Some(cx.theme().warning),
        // Fine.
        "可试" | "适合" => Some(cx.theme().success),
        _ => None,
    }
}
