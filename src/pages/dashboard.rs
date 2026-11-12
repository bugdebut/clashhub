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
use crate::features::cleanip::{self, Report};
use crate::features::core_stats::StatsReader;
use crate::pages::components::core_charts;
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
                            .child(report_card(app, cx)),
                    )
                    .item(
                        GridItem::new(TRAFFIC_ITEM)
                            .rounded(cx.theme().radius_lg)
                            .child(traffic_card(cx)),
                    )
                    .item(
                        GridItem::new(MEMORY_ITEM)
                            .rounded(cx.theme().radius_lg)
                            .child(memory_card(cx)),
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
/// longer than the cell.
fn text_card(
    title: impl IntoElement,
    text: impl IntoElement,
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
        .child(div().flex_1().min_h_0().overflow_y_scrollbar().child(text))
}

/// The card of the CleanIP report: the address the machine goes out by, the
/// score it has and what the report says about it.
///
/// The report is drawn compactly: one line for the address, and one line for
/// every section of it. The values are coloured by how good they are.
fn report_card(_app: &App, cx: &mut Context<App>) -> impl IntoElement {
    // The report belongs to the program, so it is read from the global.
    let state = cx.default_global::<cleanip::CleanIpState>().clone();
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
                    Button::new("cleanip-refresh")
                        .ghost()
                        .small()
                        .icon(IconName::RefreshCw)
                        .tooltip("刷新报告")
                        // While the report is read, the button shows a spinner.
                        .loading(state.loading)
                        .on_click(|_, window, cx| {
                            if let Some(entity) = app_entity(window, cx) {
                                entity.update(cx, |app, cx| app.refresh_cleanip(cx));
                            }
                        }),
                )
                .child(site_link(cx)),
        );

    let content = match state.report.clone() {
        Some(report) => report_view(&report, state.flag.clone(), cx).into_any_element(),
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
    text_card(title, content, cx)
}

/// The link to the site of the report, with the icon of the site.
fn site_link(cx: &mut Context<App>) -> impl IntoElement {
    let icon = match cleanip::cached_favicon() {
        Some(path) => img(path)
            .size(px(14.0))
            .object_fit(ObjectFit::Contain)
            .into_any_element(),
        None => div().size(px(14.0)).into_any_element(),
    };
    div()
        .id(SharedString::from("cleanip-site"))
        .flex()
        .items_center()
        .gap_1()
        .px_1()
        .rounded(cx.theme().radius)
        .cursor_pointer()
        .hover(|this| this.bg(cx.theme().accent.opacity(0.1)))
        .on_click(|_, _, cx| {
            cx.open_with_system(std::path::Path::new(cleanip::SITE_URL));
        })
        .child(icon)
        .child(div().text_xs().child("cleanip.io"))
}

/// The report itself: the address, the score and what the report says.
fn report_view(
    report: &Report,
    flag: Option<std::path::PathBuf>,
    cx: &mut Context<App>,
) -> impl IntoElement {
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
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .min_w_0()
                        .child(
                            div()
                                .text_lg()
                                .font_semibold()
                                .truncate()
                                .child(report.ip.clone()),
                        )
                        .children(flag.map(|path| {
                            img(path)
                                .size(px(16.0))
                                .object_fit(ObjectFit::Contain)
                                .into_any_element()
                        }))
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .truncate()
                                .child(
                                    [report.location.clone(), report.network.clone()]
                                        .into_iter()
                                        .filter(|part| !part.is_empty())
                                        .collect::<Vec<_>>()
                                        .join(" · "),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(
                            div()
                                .text_sm()
                                .font_semibold()
                                .text_color(match report.score {
                                    Some(score) => score_color(score, cx),
                                    // The site has no score for this address.
                                    None => cx.theme().muted_foreground,
                                })
                                .child(match report.score {
                                    Some(score) => [report.grade.clone(), Some(score.to_string())]
                                        .into_iter()
                                        .flatten()
                                        .collect::<Vec<_>>()
                                        .join(" "),
                                    None => report.score_note.clone().unwrap_or_default(),
                                }),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child("CleanIP 评分"),
                        ),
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
}

/// One section of the report: the name of it and what it found.
///
/// The values are coloured by how good they are, so the section can be read
/// at a glance.
fn items_view(title: &str, items: &[(String, String)], cx: &mut Context<App>) -> impl IntoElement {
    let mut row = div().flex().flex_wrap().items_center().gap_x_2();
    for (index, (label, value)) in items.iter().enumerate() {
        row = row.child(
            div()
                .flex()
                .items_center()
                .gap_1()
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(label.clone()),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(value_color(value, cx).unwrap_or(cx.theme().foreground))
                        .child(value.clone()),
                ),
        );
        if index + 1 < items.len() {
            row = row.child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child("·"),
            );
        }
    }
    div()
        .flex()
        .items_center()
        .gap_2()
        .child(
            div()
                .text_xs()
                .font_semibold()
                .text_color(cx.theme().muted_foreground)
                .flex_shrink_0()
                .child(title.to_string()),
        )
        .child(row)
}

/// The colour of a value of the report.
fn value_color(value: &str, cx: &mut Context<App>) -> Option<Hsla> {
    let text = value.trim();
    if let Ok(number) = text.parse::<u32>() {
        return Some(score_color(number, cx));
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

/// The colour of a score: green when it is high, orange in the middle, red when
/// it is low.
fn score_color(score: u32, cx: &mut Context<App>) -> Hsla {
    match score {
        80..=100 => cx.theme().success,
        50..=79 => cx.theme().warning,
        _ => cx.theme().danger,
    }
}
