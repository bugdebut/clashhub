use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme as _, Sizable as _};
use gpui_kit::*;

use crate::app::App;
use crate::features::application_config::ApplicationSettings;
use crate::features::core_stats::StatsReader;
use crate::features::ipok::IpReportState;
use crate::features::mihomo_config::MihomoSettings;
use crate::pages::components::{core_charts, ip_report};
use crate::pages::Page;

/// Region ID: shell.status_bar
/// Aliases: 状态栏, 底栏, 状态信息
///
/// The height of the status bar. The workspace takes the room that is left
/// after the menu bar and the status bar.
pub const HEIGHT: f32 = 28.;

/// The width of the block of the score.
///
/// The block is as wide as its longest text ("IP 评分 检测中…"), so the bar
/// keeps its place when the numbers change ✓.
const SCORE_WIDTH: f32 = 96.;

/// The width of the block of the memory ("内核占用 1023.9 GB").
const MEMORY_WIDTH: f32 = 128.;

/// The width of the block of the speed
/// ("上传 1023.9 MB/s · 下载 1023.9 MB/s").
const TRAFFIC_WIDTH: f32 = 208.;

/// The status bar: the switches of the two things that decide where the
/// traffic goes, and what the machine is doing right now.
///
/// The switches write what the settings pages write ✓, so the two places can
/// never disagree ✓.
pub fn render(_current_page: Page, cx: &mut Context<App>) -> Div {
    // The globals are read first ✓: reading one of them needs the context
    // for itself ✓, and the theme borrows it afterwards ✓.
    let tun_on = MihomoSettings::bool_value(cx, "tun.enable");
    let proxy_on = ApplicationSettings::system_proxy(cx);
    let ip_report_state = cx.default_global::<IpReportState>().clone();
    let stats = cx.default_global::<StatsReader>().state.clone();
    let theme = cx.theme();
    // The score of the address, in the colour of the score ✓. Without a
    // score the text keeps the quiet colour of the bar ✓.
    let score = ip_report_state
        .report
        .as_ref()
        .and_then(|report| report.score);
    let score_text = match score {
        Some(score) => format!("IP 风险 {score}"),
        None if ip_report_state.loading => "IP 风险 检测中…".to_string(),
        None => "IP 风险 未检测".to_string(),
    };
    let score_color = match score {
        Some(score) => ip_report::risk_color(score, None, cx),
        None => theme.muted_foreground,
    };
    // The speed of the traffic, in two halves: the upload and the download,
    // each in the colour of its line on the chart ✓.
    let traffic = match core_charts::traffic_parts(&stats) {
        Some((up, down)) => div()
            .id("status-traffic")
            .w(px(TRAFFIC_WIDTH))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_end()
            .child(
                div()
                    .text_color(core_charts::upload_color(cx))
                    .truncate()
                    .child(up),
            )
            .child(div().truncate().child(" · "))
            .child(
                div()
                    .text_color(core_charts::download_color(cx))
                    .truncate()
                    .child(down),
            ),
        // The core cannot be reached: the bar says why, in the quiet colour ✓.
        None => div()
            .id("status-traffic")
            .w(px(TRAFFIC_WIDTH))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_end()
            .child(div().truncate().child(core_charts::traffic_text(&stats))),
    };

    div()
        .flex()
        .items_center()
        .justify_between()
        .h(px(HEIGHT))
        .px_3()
        .bg(theme.secondary)
        .border_t_1()
        .border_color(theme.border)
        .text_xs()
        .text_color(theme.muted_foreground)
        .child(
            div()
                .flex()
                .items_center()
                .gap_4()
                .child(toggle("status-tun", "TUN", tun_on, |checked, cx| {
                    MihomoSettings::set_bool(cx, "tun.enable", *checked)
                }))
                .child(toggle(
                    "status-system-proxy",
                    "系统代理",
                    proxy_on,
                    |checked, cx| ApplicationSettings::set_system_proxy(cx, *checked),
                )),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_4()
                // Every block has a width of its own ✓, and its text sits
                // on the right of it ✓, so the bar does not move when the
                // numbers change ✓.
                .child(
                    div()
                        .id("status-ip-score")
                        .w(px(SCORE_WIDTH))
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .justify_end()
                        .child(div().text_color(score_color).truncate().child(score_text)),
                )
                .child(
                    div()
                        .id("status-memory")
                        .w(px(MEMORY_WIDTH))
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .justify_end()
                        .child(div().truncate().child(core_charts::memory_text(&stats))),
                )
                .child(traffic),
        )
}

/// A switch with its name and whether it is on ✓.
fn toggle(
    id: &'static str,
    label: &'static str,
    on: bool,
    set: impl Fn(&bool, &mut gpui_kit::App) + 'static,
) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap_1p5()
        .child(
            Switch::new(SharedString::from(id))
                .small()
                .checked(on)
                .accessibility_label(label)
                .on_click(move |checked, _, cx| set(checked, cx)),
        )
        .child(
            div()
                .id(SharedString::from(format!("{id}-state")))
                .child(format!("{label} {}", if on { "开" } else { "关" })),
        )
}
