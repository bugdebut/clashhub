use gpui_kit::assets::IconName;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::group_box::{GroupBox, GroupBoxVariant, GroupBoxVariants as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::App;
use crate::features::cleanip::{self, Report};
use crate::features::core_stats::StatsReader;
use crate::pages::components::core_charts;
use crate::pages::settings::app_entity;

/// Page ID: page.dashboard
/// Aliases: 概览页, 首页, 仪表盘
pub fn render(app: &App, cx: &mut Context<App>) -> Div {
    // The content can be longer than the window, so the frame scrolls.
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
                    .child("查看项目状态、最近活动和当前工作流。"),
            )
            .child(core_stats_card(cx))
            .child(info_card(
                "Agent 工作流",
                "规划 → 设计 → 编码 → 测试 → 文档",
                cx,
            ))
            .child(info_card(
                "模块导航",
                "侧边栏、工作区和各业务页面分别维护。",
                cx,
            ))
            .child(report_card(app, cx))
            .into_any_element(),
    )
}

/// The card with the traffic and the memory of the core.
///
/// The numbers come from the core over its WebSocket interface, one sample a
/// second; the charts draw the samples that came in.
fn core_stats_card(cx: &mut Context<App>) -> GroupBox {
    // The state is taken out of the global, so the context can be used again
    // while the charts are drawn.
    let state = cx.default_global::<StatsReader>().state.clone();

    let traffic = core_charts::traffic_points(&state.traffic);
    let memory = core_charts::memory_points(&state.memory);

    let status = match (&state.error, state.running) {
        (Some(reason), _) => format!("已断开：{reason}"),
        (None, true) => "通过内核的 WebSocket 接口读取".to_string(),
        (None, false) => "还没有连上内核".to_string(),
    };

    let rates = match (state.traffic.last(), state.memory.last()) {
        (Some(traffic), Some(memory)) => format!(
            "上传 {}/s · 下载 {}/s · 内存 {}",
            core_charts::format_bytes(traffic.up as f64),
            core_charts::format_bytes(traffic.down as f64),
            core_charts::format_bytes(memory.inuse as f64),
        ),
        _ => "还没有数据。".to_string(),
    };

    let title = div()
        .flex()
        .flex_col()
        .gap_1()
        .child(div().text_sm().font_semibold().child("内核的流量与内存"))
        .child(
            div()
                .id("core-stats-status")
                .aria_label("内核流量与内存状态")
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(status),
        )
        .child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(rates),
        );

    let content = div()
        .flex()
        .flex_col()
        .gap_4()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(div().text_xs().font_semibold().child("流量（每秒）"))
                .child(core_charts::traffic_chart(traffic, cx)),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(div().text_xs().font_semibold().child("内存占用"))
                .child(core_charts::memory_chart(memory, cx)),
        );

    GroupBox::new()
        .with_variant(GroupBoxVariant::Fill)
        .title(title)
        .child(content)
}

fn info_card(title: &'static str, body: &'static str, cx: &mut Context<App>) -> GroupBox {
    GroupBox::new()
        .with_variant(GroupBoxVariant::Fill)
        .title(title)
        .child(
            div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(body),
        )
}

/// The card of the CleanIP report: the address the machine goes out by, the
/// score it has and what the report says about it.
///
/// The report is drawn compactly: one line for the address, and one line for
/// every section of it. The values are coloured by how good they are.
fn report_card(app: &App, cx: &mut Context<App>) -> GroupBox {
    let state = app.cleanip.clone();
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

    GroupBox::new()
        .with_variant(GroupBoxVariant::Fill)
        .title(title)
        .child(content)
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
///
/// A number is coloured like a score; a word says how good the thing is, so
/// the word decides the colour.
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
        // How well the address fits the scene.
        "不宜" => Some(cx.theme().danger),
        "谨慎" => Some(cx.theme().warning),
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
