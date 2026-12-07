use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme as _, Sizable as _};
use gpui_kit::*;

use crate::app::App;
use crate::features::application_config::ApplicationSettings;
use crate::features::cleanip::CleanIpState;
use crate::features::core_stats::StatsReader;
use crate::features::mihomo_config::MihomoSettings;
use crate::pages::components::core_charts;
use crate::pages::Page;

/// Region ID: shell.status_bar
/// Aliases: 状态栏, 底栏, 状态信息
///
/// The height of the status bar. The workspace takes the room that is left
/// after the menu bar and the status bar.
pub const HEIGHT: f32 = 28.;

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
    let cleanip = cx.default_global::<CleanIpState>().clone();
    let stats = cx.default_global::<StatsReader>().state.clone();
    let theme = cx.theme();
    let score = match cleanip.report.as_ref().and_then(|report| report.score) {
        Some(score) => format!("IP 评分 {score}"),
        None if cleanip.loading => "IP 评分 检测中…".to_string(),
        None => "IP 评分 未检测".to_string(),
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
                .child(div().id("status-ip-score").child(score))
                .child(
                    div()
                        .id("status-memory")
                        .child(core_charts::memory_text(&stats)),
                )
                .child(
                    div()
                        .id("status-traffic")
                        .child(core_charts::traffic_text(&stats)),
                ),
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
