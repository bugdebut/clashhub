use gpui_kit::component::progress::Progress;
use gpui_kit::*;

use crate::app::App;

pub mod application_settings;
pub mod core;
pub mod global_settings;
pub mod interface_picker;
mod release_modal;
mod state;

pub use state::{
    CoreServiceAction, CoreServiceState, CoreUpdateState, ReleaseLoadState, SettingsState,
};

/// Page ID: page.settings
/// Aliases: 程序配置, 应用设置, 偏好设置
pub fn render(_app: &App, window: &mut Window, cx: &mut Context<App>) -> Div {
    application_settings::render(window, cx)
}

pub(crate) fn app_entity(window: &Window, cx: &gpui_kit::App) -> Option<Entity<App>> {
    gpui_kit::base::Root::read(window, cx)
        .view()
        .clone()
        .downcast::<App>()
        .ok()
}

pub(crate) fn download_progress(
    version: &str,
    progress: &crate::features::core_manager::DownloadProgress,
    cx: &mut gpui_kit::App,
) -> Div {
    use gpui_kit::component::ActiveTheme as _;

    let percent = progress.percent();
    let size = match progress.total {
        Some(total) => format!(
            "{} / {} ({:.1}%)",
            format_bytes(progress.downloaded as f64),
            format_bytes(total as f64),
            percent
        ),
        None => format!("{} 已下载", format_bytes(progress.downloaded as f64)),
    };

    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(div().text_sm().child(format!("正在安装 {version}")))
        .child(
            Progress::new(SharedString::from(format!(
                "core-download-progress-{version}"
            )))
            .accessibility_label("内核下载进度")
            .value(percent)
            .loading(progress.total.is_none()),
        )
        .child(
            div()
                .flex()
                .justify_between()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(size)
                .child(format!("{}/s", format_bytes(progress.bytes_per_second))),
        )
}

pub(crate) fn format_bytes(bytes: f64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes;
    let mut unit_index = 0;
    while value >= 1024.0 && unit_index < UNITS.len() - 1 {
        value /= 1024.0;
        unit_index += 1;
    }
    format!("{value:.2} {}", UNITS[unit_index])
}
