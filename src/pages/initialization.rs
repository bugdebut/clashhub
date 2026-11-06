//! Page ID: page.initialization
//! Aliases: 初始化页面, 核心初始化, 下载页面
//!
//! Renders the mihomo core download and installation progress.

use gpui_kit::base::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::group_box::{GroupBox, GroupBoxVariant, GroupBoxVariants as _};
use gpui_kit::component::progress::Progress;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;

use crate::{
    app::App,
    features::core_manager::{DownloadProgress, InitializationState},
};

/// Renders the initialization page bound to the current `App` state.
pub fn render(app: &App, cx: &mut Context<App>) -> Div {
    let state = app.initialization.clone();

    div()
        .size_full()
        .p_6()
        .flex()
        .flex_col()
        .gap_4()
        .child(div().text_xl().font_semibold().child("初始化"))
        .child(
            div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child("首次运行需要下载 mihomo 核心组件。"),
        )
        .child(render_state(&state, cx))
}

fn render_state(state: &InitializationState, cx: &mut Context<App>) -> Div {
    match state {
        InitializationState::NotNeeded | InitializationState::Checking => {
            status_card("检查核心组件中…", "请稍候", cx)
        }
        InitializationState::Downloading { progress, version } => {
            download_card(progress, version, cx)
        }
        InitializationState::Failed(error) => error_card(error, cx),
    }
}

fn status_card(title: &str, detail: &str, cx: &mut Context<App>) -> Div {
    div().child(
        card().title(title.to_string()).child(
            div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(detail.to_string()),
        ),
    )
}

fn download_card(progress: &DownloadProgress, version: &str, cx: &mut Context<App>) -> Div {
    let percent = progress.percent();
    let label = match progress.total {
        Some(total) => format!(
            "{} / {} ({:.1}%)",
            bytes_to_human(progress.downloaded),
            bytes_to_human(total),
            percent
        ),
        None => format!("{} 已下载", bytes_to_human(progress.downloaded)),
    };
    let theme = cx.theme();

    div().child(
        card()
            .title(format!("正在下载 mihomo {version}"))
            .child(
                Progress::new("initialization-download-progress")
                    .accessibility_label("Mihomo 下载进度")
                    .value(percent)
                    .loading(progress.total.is_none()),
            )
            .child(
                div()
                    .flex()
                    .justify_between()
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme.muted_foreground)
                            .child(label),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme.muted_foreground)
                            .child(format!(
                                "{}/s",
                                bytes_to_human(progress.bytes_per_second as u64)
                            )),
                    ),
            ),
    )
}

fn error_card(error: &str, cx: &mut Context<App>) -> Div {
    let retry = Button::new("retry-initialization")
        .primary()
        .label("重试")
        .on_click(cx.listener(|app, _, _, cx| {
            app.start_initialization(cx);
        }));

    div().child(
        card()
            .title("初始化失败")
            .child(
                div()
                    .text_sm()
                    .text_color(cx.theme().danger)
                    .child(error.to_string()),
            )
            .child(div().flex().justify_end().child(retry)),
    )
}

fn card() -> GroupBox {
    GroupBox::new()
        .with_variant(GroupBoxVariant::Outline)
        .w(px(480.0))
}

fn bytes_to_human(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit_index = 0;
    while value >= 1024.0 && unit_index < UNITS.len() - 1 {
        value /= 1024.0;
        unit_index += 1;
    }
    format!("{value:.2} {}", UNITS[unit_index])
}
