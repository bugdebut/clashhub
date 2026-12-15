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

/// The report itself, laid out the way the result page of ipok.io lays it
/// out: the address and its use, the conclusion, the score with the band and
/// its consequence, where the address is, the signals that were found, what the
/// score is made of, the scenes, the sources, the services and the streaming
/// reference.
fn report_view(report: &Report, cx: &mut Context<App>) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap_3()
        .min_w_0()
        .child(header_row(report, cx))
        .children(verdict_banner(report, cx))
        .child(score_card(report, cx))
        .children(location_row(report, cx))
        .child(signals_section(report, cx))
        .children(breakdown_section(report, cx))
        .children(scenes_section(report, cx))
        .children(sources_section(report, cx))
        .children(services_section(
            "AI 服务地区快照与 IP 证据",
            &report.services,
            cx,
        ))
        .children(media_section(report, cx))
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

/// The address and the badge of its use: one line, because the card has one
/// line for it.
fn header_row(report: &Report, cx: &mut Context<App>) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_3()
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
        .children(usage_badge(report, cx))
}

/// The badge of the use of the address: the short code in its colour and the
/// words of the report beside it.
///
/// A report kept by an older run has no code; its words are shown in slate.
fn usage_badge(report: &Report, cx: &mut Context<App>) -> Option<AnyElement> {
    let (code, text) = match report.usage_code.as_deref().filter(|code| !code.is_empty()) {
        Some(code) => (
            code.to_string(),
            report.usage.clone().filter(|text| !text.is_empty()),
        ),
        None => {
            let text = report
                .usage
                .clone()
                .or_else(|| report.kind.clone())
                .filter(|text| !text.is_empty())?;
            (String::new(), Some(text))
        }
    };
    let color = if code.is_empty() {
        ip_report::ink(0x94a3b8)
    } else {
        ip_report::ink(ip_report::usage_hex(&code))
    };
    let mut badge = div()
        .flex()
        .items_center()
        .gap_2()
        .min_w_0()
        .flex_shrink_0();
    if !code.is_empty() {
        badge = badge.child(
            div()
                .px_2()
                .py_0p5()
                .rounded_full()
                .border_1()
                .border_color(color.opacity(0.3))
                .bg(color.opacity(0.1))
                .text_xs()
                .font_medium()
                .text_color(color)
                .child(code),
        );
    }
    if let Some(text) = text {
        badge = badge.child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(text),
        );
    }
    Some(badge.into_any_element())
}

/// The conclusion of the result page, in a banner of the colour of the band.
fn verdict_banner(report: &Report, cx: &mut Context<App>) -> Option<AnyElement> {
    let text = report.verdict.as_deref()?.trim();
    if text.is_empty() {
        return None;
    }
    let color = ip_report::report_color(report, cx);
    Some(
        div()
            .w_full()
            .px_3()
            .py_2()
            .rounded(cx.theme().radius)
            .border_1()
            .border_color(color.opacity(0.25))
            .bg(color.opacity(0.05))
            .text_xs()
            .text_color(color)
            .child(text.to_string())
            .into_any_element(),
    )
}

/// The score: the number, the band, a bar as far as the risk goes and what the
/// band means for the address.
fn score_card(report: &Report, cx: &mut Context<App>) -> impl IntoElement {
    let color = ip_report::report_color(report, cx);
    let fraction = report.score.unwrap_or(0).min(100) as f32 / 100.0;
    let muted = cx.theme().muted_foreground;
    let border = cx.theme().border;
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap_2()
        .p_3()
        .rounded(cx.theme().radius)
        .border_1()
        .border_color(color.opacity(0.25))
        .bg(color.opacity(0.05))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(div().text_xs().text_color(muted).child("风险分 · 越低越好"))
                .child(ip_report::risk_with_band(report, cx)),
        )
        .when(report.score.is_some(), |this| {
            this.child(
                div()
                    .w_full()
                    .h(px(6.))
                    .rounded_full()
                    .bg(border)
                    .overflow_hidden()
                    .child(
                        div()
                            .h(px(6.))
                            .rounded_full()
                            .bg(color)
                            .w(relative(fraction)),
                    ),
            )
        })
        .child(
            div()
                .text_xs()
                .text_color(muted)
                .child(ip_report::consequence(report)),
        )
}

/// Where the address is and what network it belongs to.
fn location_row(report: &Report, cx: &mut Context<App>) -> Option<AnyElement> {
    let mut parts = Vec::new();
    if !report.place.is_empty() {
        parts.push(report.place.clone());
    }
    if !report.network.is_empty() {
        parts.push(report.network.clone());
    }
    let flag_picture = ip_report::flag(report, cx);
    if parts.is_empty() && flag_picture.is_none() {
        return None;
    }
    let text = parts.join(" · ");
    Some(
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
            .when(!text.is_empty(), |this| {
                this.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(text),
                )
            })
            .into_any_element(),
    )
}

/// The signals of the report, as the chips of the result page.
fn signals_section(report: &Report, cx: &mut Context<App>) -> impl IntoElement {
    let mut chips = div().flex().flex_wrap().items_center().gap_1p5();
    if !report.scored() {
        chips = chips.child(chip(
            "暂无足够的现时风险证据",
            ip_report::ink(ip_report::signal_slate_hex()),
        ));
    } else {
        let signals = report.signal_rows();
        if signals.is_empty() {
            chips = chips.child(chip(
                "✓ 本次返回数据未发现风险信号",
                ip_report::ink(ip_report::signal_hex(true)),
            ));
        } else {
            for signal in signals {
                chips = chips.child(chip(
                    &signal.label,
                    ip_report::ink(ip_report::signal_hex(signal.good)),
                ));
            }
        }
    }
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(section_title("风险信号", cx))
        .child(chips)
}

/// A chip of a signal or of a mark.
fn chip(text: &str, color: Hsla) -> impl IntoElement {
    div()
        .px_2()
        .py_0p5()
        .rounded_full()
        .bg(color.opacity(0.15))
        .text_xs()
        .text_color(color)
        .child(text.to_string())
}

/// The title of a section of the report.
fn section_title(title: &str, cx: &mut Context<App>) -> impl IntoElement {
    div()
        .text_sm()
        .font_semibold()
        .text_color(cx.theme().foreground)
        .child(title.to_string())
}

/// What the score is made of, as pills, and the lists the address is on.
fn breakdown_section(report: &Report, cx: &mut Context<App>) -> Option<AnyElement> {
    if report.dimensions.is_empty() && report.blocklist_hits.is_empty() {
        return None;
    }
    let mut section = div()
        .flex()
        .flex_col()
        .gap_2()
        .child(section_title("评分依据", cx));
    if !report.dimensions.is_empty() {
        let mut pills = div().flex().flex_wrap().gap_1p5();
        for (label, value) in &report.dimensions {
            let color = value_color(value, cx).unwrap_or(cx.theme().foreground);
            pills = pills.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .px_2()
                    .py_1()
                    .rounded(cx.theme().radius)
                    .border_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().accent.opacity(0.08))
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(label.clone()),
                    )
                    .child(
                        div()
                            .text_xs()
                            .font_medium()
                            .text_color(color)
                            .child(value.clone()),
                    ),
            );
        }
        section = section.child(pills);
    }
    if !report.blocklist_hits.is_empty() {
        section = section.child(
            div()
                .text_xs()
                .text_color(ip_report::ink(0xffd236))
                .child(format!("命中黑名单：{}", report.blocklist_hits.join(" · "))),
        );
    }
    Some(section.into_any_element())
}

/// The scenes of the address, with their stars and verdicts.
///
/// A report kept by an older run has only the verdict words; they are shown as
/// the list they were.
fn scenes_section(report: &Report, cx: &mut Context<App>) -> Option<AnyElement> {
    if !report.scene_rows.is_empty() {
        let muted = cx.theme().muted_foreground;
        let border = cx.theme().border;
        let background = cx.theme().background;
        let radius = cx.theme().radius;
        let star = ip_report::ink(0xeab308);
        let mut cards = div().flex().flex_wrap().gap_2();
        for row in &report.scene_rows {
            let color = ip_report::ink(ip_report::scene_hex(&row.tone));
            let stars = row.stars.min(5) as usize;
            let mut star_row = div()
                .flex()
                .items_center()
                .gap_0p5()
                .flex_shrink_0()
                .child(div().text_xs().text_color(star).child("★".repeat(stars)));
            if stars < 5 {
                star_row = star_row.child(
                    div()
                        .text_xs()
                        .text_color(muted)
                        .child("☆".repeat(5 - stars)),
                );
            }
            cards = cards.child(
                div()
                    .w(px(SCENE_WIDTH))
                    .flex()
                    .flex_col()
                    .gap_1()
                    .px_2()
                    .py_2()
                    .rounded(radius)
                    .border_1()
                    .border_color(border)
                    .bg(background)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .min_w_0()
                            .child(
                                div()
                                    .text_xs()
                                    .font_semibold()
                                    .truncate()
                                    .child(row.name.clone()),
                            )
                            .child(star_row),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .flex_wrap()
                            .gap_1()
                            .child(
                                div()
                                    .px_2()
                                    .py_0p5()
                                    .rounded_full()
                                    .bg(color.opacity(0.1))
                                    .text_xs()
                                    .font_medium()
                                    .text_color(color)
                                    .child(row.verdict.clone()),
                            )
                            .when(row.cap.is_some(), |this| {
                                this.child(
                                    div()
                                        .text_xs()
                                        .text_color(muted)
                                        .child(row.cap.clone().unwrap_or_default()),
                                )
                            }),
                    ),
            );
        }
        return Some(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(section_title("场景 IP 层参考", cx))
                .child(cards)
                .into_any_element(),
        );
    }
    if !report.scenes.is_empty() {
        return Some(items_view("场景 IP 层参考", &report.scenes, cx).into_any_element());
    }
    None
}

/// The width of one card of a scene.
const SCENE_WIDTH: f32 = 150.0;

/// The width of one card of a service. It is a little wider than a scene so
/// that the longer status words stay on one line.
const SERVICE_WIDTH: f32 = 176.0;

/// What each source of the report found, with its dot and its marks.
///
/// A report kept by an older run has only the findings; they are shown as the
/// list they were.
fn sources_section(report: &Report, cx: &mut Context<App>) -> Option<AnyElement> {
    if !report.source_rows.is_empty() {
        let muted = cx.theme().muted_foreground;
        let border = cx.theme().border;
        let radius = cx.theme().radius;
        let bad = ip_report::ink(ip_report::signal_hex(false));
        let good = ip_report::ink(ip_report::status_hex("可用"));
        let mut rows = div().flex().flex_col().gap_2();
        for row in &report.source_rows {
            let color = ip_report::ink(ip_report::source_hex(
                row.risk, row.ok, row.stale, &row.flags,
            ));
            let risk_text = match row.risk {
                Some(risk) => format!("风险 {risk}"),
                None => "未返回风险值".to_string(),
            };
            let mut marks = div().flex().flex_wrap().items_center().gap_1();
            let mut has_mark = false;
            if row.whitelisted {
                marks = marks.child(
                    div()
                        .px_1p5()
                        .py_0p5()
                        .rounded_full()
                        .bg(good.opacity(0.15))
                        .text_xs()
                        .text_color(good)
                        .child("可信白名单"),
                );
                has_mark = true;
            }
            for flag in &row.flags {
                marks = marks.child(
                    div()
                        .px_1p5()
                        .py_0p5()
                        .rounded_full()
                        .bg(bad.opacity(0.15))
                        .text_xs()
                        .text_color(bad)
                        .child(flag.clone()),
                );
                has_mark = true;
            }
            if row.stale {
                marks = marks.child(div().text_xs().text_color(muted).child("过期"));
                has_mark = true;
            }
            if !row.ok {
                marks = marks.child(div().text_xs().text_color(muted).child("未返回"));
                has_mark = true;
            }
            if !has_mark {
                marks = marks.child(
                    div()
                        .text_xs()
                        .text_color(muted)
                        .child("本来源未返回阳性标记"),
                );
            }
            rows = rows.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .px_2()
                    .py_2()
                    .rounded(radius)
                    .border_1()
                    .border_color(border)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .min_w_0()
                            .child(div().size(px(8.)).rounded_full().bg(color).flex_shrink_0())
                            .child(
                                div()
                                    .text_xs()
                                    .font_semibold()
                                    .truncate()
                                    .child(row.source.clone()),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_medium()
                                    .text_color(color)
                                    .child(risk_text),
                            ),
                    )
                    .child(marks),
            );
        }
        let title = format!("风险源明细（{} 个数据源）", report.source_rows.len());
        return Some(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(section_title(&title, cx))
                .child(rows)
                .into_any_element(),
        );
    }
    if !report.risks.is_empty() {
        return Some(items_view("风险检测", &report.risks, cx).into_any_element());
    }
    None
}

/// The services the address was judged by, with their status mark and words.
fn services_section(
    title: &str,
    items: &[(String, String)],
    cx: &mut Context<App>,
) -> Option<AnyElement> {
    if items.is_empty() {
        return None;
    }
    let mut cards = div().flex().flex_wrap().gap_2();
    for (name, status) in items {
        let color = ip_report::ink(ip_report::status_hex(status));
        let mark = ip_report::status_mark(status);
        cards = cards.child(
            div()
                .w(px(SERVICE_WIDTH))
                .flex()
                .flex_col()
                .gap_1()
                .px_2()
                .py_2()
                .rounded(cx.theme().radius)
                .border_1()
                .border_color(color.opacity(0.25))
                .bg(color.opacity(0.05))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .min_w_0()
                        .child(
                            div()
                                .text_xs()
                                .font_semibold()
                                .text_color(color)
                                .child(mark),
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_semibold()
                                .truncate()
                                .child(name.clone()),
                        ),
                )
                .child(div().text_xs().text_color(color).child(status.clone())),
        );
    }
    Some(
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(section_title(title, cx))
            .child(cards)
            .into_any_element(),
    )
}

/// The streaming services as a region reference.
///
/// The result page leaves the section out when every service is unknown; the
/// card does the same.
fn media_section(report: &Report, cx: &mut Context<App>) -> Option<AnyElement> {
    if report.media.is_empty() {
        return None;
    }
    let any_known = report
        .media
        .iter()
        .any(|(_, status)| !matches!(status.as_str(), "未知" | "未测" | "—" | ""));
    if !any_known {
        return None;
    }
    services_section("流媒体地区参考", &report.media, cx)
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

/// One section of a report kept by an older run: the name of it and what it
/// found.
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
        .child(section_title(title, cx))
        .child(blocks)
}

/// The width of one item of a section of a report kept by an older run.
const ITEM_WIDTH: f32 = 72.0;

/// The colour of a value of the report.
fn value_color(value: &str, _cx: &mut Context<App>) -> Option<Hsla> {
    ip_report::value_hex(value).map(ip_report::ink)
}
