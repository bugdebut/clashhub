use gpui_kit::base::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::form::{field, Form};
use gpui_kit::component::group_box::GroupBoxVariant;
use gpui_kit::component::input::{Editor, EditorState};
use gpui_kit::component::setting::{SettingGroup, SettingItem, SettingPage, Settings};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Placement, WindowExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{app_entity, CoreUpdateState};
use crate::app::App;
use crate::features::application_config::ApplicationSettings;
use crate::features::core_manager::geodata::GeodataProgress;
use crate::features::core_manager::process::CoreRunState;

/// Page ID: page.core
pub fn render(app: &App, window: &mut Window, cx: &mut Context<App>) -> Div {
    if app.settings.release_modal_open && !window.has_active_dialog(cx) {
        super::release_modal::open(window, cx);
    }
    if app.settings.runtime_config_open && !window.has_active_sheet(cx) {
        open_runtime_config_sheet(app.settings.runtime_config_text.clone(), window, cx);
    }

    let current_version = app.settings.current_version.clone();
    let core_update = app.settings.core_update.clone();
    let update_available = app.settings.update_available.clone();
    let core_run = app.core_run.clone();
    let auto_start = ApplicationSettings::core_auto_start(cx);
    let page = SettingPage::new("内核管理")
        .default_open(true)
        .group(
            SettingGroup::new()
                .title("版本")
                .item(SettingItem::render(move |_, _, cx| {
                    Form::new()
                        .label_layout(Axis::Horizontal)
                        .label_width(px(112.0))
                        .children([
                            field()
                                .label("当前版本")
                                .child(div().font_semibold().child(current_version.clone())),
                            field()
                                .label("版本选择")
                                .child(version_selector(update_available.clone(), cx)),
                            field().label("安装状态").child(install_status(
                                &core_update,
                                &current_version,
                                cx,
                            )),
                        ])
                })),
        )
        .group(
            SettingGroup::new()
                .title("运行")
                .item(SettingItem::render(move |_, _, cx| {
                    Form::new()
                        .label_layout(Axis::Horizontal)
                        .label_width(px(112.0))
                        .children([
                            field().label("运行状态").child(run_status(&core_run, cx)),
                            field().label("操作").child(run_controls(&core_run)),
                            field()
                                .label("应用启动时自动启动内核")
                                .child(auto_start_switch(auto_start)),
                        ])
                })),
        );

    div()
        .size_full()
        .flex()
        .flex_col()
        .child(page_header(cx))
        .child(
            div().flex_1().min_h_0().child(
                Settings::new("core-settings")
                    .with_group_variant(GroupBoxVariant::Outline)
                    .page(page),
            ),
        )
}

fn page_header(cx: &mut Context<App>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .p_4()
        .border_b_1()
        .border_color(cx.theme().border)
        .child(div().text_lg().font_semibold().child("内核管理"))
        .child(
            div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child("查看当前 mihomo 版本，或安装其他 Release。"),
        )
}

fn version_selector(update_available: Option<String>, cx: &mut gpui_kit::App) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap_2()
        .child(
            Button::new("select-core-version")
                .label("版本选择")
                .on_click(|_, window: &mut Window, cx: &mut gpui_kit::App| {
                    if let Some(app) = app_entity(window, cx) {
                        app.update(cx, |app, cx| app.open_release_modal(cx));
                    }
                }),
        )
        .when_some(update_available, |this, version| {
            this.child(update_badge(&version, cx))
        })
}

fn update_badge(version: &str, cx: &gpui_kit::App) -> Div {
    div()
        .rounded_full()
        .bg(cx.theme().danger.opacity(0.12))
        .text_color(cx.theme().danger)
        .px_2()
        .py_0p5()
        .text_xs()
        .font_medium()
        .child(format!("更新内核 {version}"))
}

fn install_status(state: &CoreUpdateState, installed: &str, cx: &mut gpui_kit::App) -> Div {
    match state {
        CoreUpdateState::Downloading { version, .. } => div()
            .text_sm()
            .text_color(cx.theme().muted_foreground)
            .child(format!("正在安装 {version}，进度见版本选择窗口")),
        CoreUpdateState::Failed { version, message } => div()
            .text_sm()
            .text_color(cx.theme().danger)
            .child(format!("{version} 安装失败：{message}")),
        CoreUpdateState::Succeeded(version) => div()
            .text_sm()
            .text_color(cx.theme().success)
            .child(format!("已安装 {version}")),
        CoreUpdateState::Idle => div()
            .text_sm()
            .text_color(cx.theme().muted_foreground)
            .child(format!("已安装 {installed}")),
    }
}

fn run_status(state: &CoreRunState, cx: &mut gpui_kit::App) -> Div {
    let (text, color) = match state {
        CoreRunState::Stopped => ("已停止".to_string(), cx.theme().muted_foreground),
        CoreRunState::Starting { geodata: None }
        | CoreRunState::Starting {
            geodata: Some(GeodataProgress { total_files: 0, .. }),
        } => ("启动中…".to_string(), cx.theme().muted_foreground),
        CoreRunState::Starting {
            geodata: Some(progress),
        } => (geodata_status_text(progress), cx.theme().muted_foreground),
        CoreRunState::Running { pid } => (format!("运行中（PID {pid}）"), cx.theme().success),
        CoreRunState::Stopping => ("停止中…".to_string(), cx.theme().muted_foreground),
        CoreRunState::Exited { code, .. } => (
            match code {
                Some(code) => format!("已退出（退出码 {code}）"),
                None => "已退出（退出码未知，详见内核日志）".to_string(),
            },
            cx.theme().danger,
        ),
        CoreRunState::Failed(message) => (format!("启动失败：{message}"), cx.theme().danger),
    };
    div().text_sm().text_color(color).child(text)
}

fn geodata_status_text(progress: &GeodataProgress) -> String {
    let header = format!(
        "正在下载 geodata（{}/{}）：{}",
        progress.index, progress.total_files, progress.file
    );
    if progress.downloaded == 0 {
        return header;
    }
    let amount = match progress.total {
        Some(total) => format!(
            "{} / {}",
            super::format_bytes(progress.downloaded as f64),
            super::format_bytes(total as f64)
        ),
        None => format!("{} 已下载", super::format_bytes(progress.downloaded as f64)),
    };
    format!(
        "{header}（{amount}，{}/s）",
        super::format_bytes(progress.bytes_per_second)
    )
}

fn run_controls(state: &CoreRunState) -> Div {
    let busy = state.is_busy();
    let running = state.running_pid().is_some();
    let mut row = div().flex().items_center().gap_2();

    if running {
        row = row
            .child(
                Button::new("core-stop")
                    .label("停止")
                    .disabled(busy)
                    .on_click(|_, window: &mut Window, cx: &mut gpui_kit::App| {
                        if let Some(app) = app_entity(window, cx) {
                            app.update(cx, |app, cx| app.stop_core(cx));
                        }
                    }),
            )
            .child(
                Button::new("core-restart")
                    .label("重启")
                    .disabled(busy)
                    .on_click(|_, window: &mut Window, cx: &mut gpui_kit::App| {
                        if let Some(app) = app_entity(window, cx) {
                            app.update(cx, |app, cx| app.restart_core(cx));
                        }
                    }),
            );
    } else {
        row = row.child(
            Button::new("core-start")
                .label("启动")
                .disabled(busy)
                .on_click(|_, window: &mut Window, cx: &mut gpui_kit::App| {
                    if let Some(app) = app_entity(window, cx) {
                        app.update(cx, |app, cx| app.start_core(cx));
                    }
                }),
        );
    }

    row.child(
        Button::new("core-view-runtime")
            .label("查看运行时配置")
            .disabled(busy)
            .on_click(|_, window: &mut Window, cx: &mut gpui_kit::App| {
                if let Some(app) = app_entity(window, cx) {
                    app.update(cx, |app, cx| app.open_runtime_config(cx));
                }
            }),
    )
    .child(
        Button::new("core-open-directory")
            .label("打开内核目录")
            .ghost()
            .on_click(|_, window: &mut Window, cx: &mut gpui_kit::App| {
                if let Some(app) = app_entity(window, cx) {
                    app.update(cx, |app, cx| app.open_core_directory(cx));
                }
            }),
    )
}

fn open_runtime_config_sheet(
    text: Option<Result<String, String>>,
    window: &mut Window,
    cx: &mut Context<App>,
) {
    let editor = match &text {
        Some(Ok(content)) => Some(cx.new(|cx| {
            EditorState::new(window, cx)
                .language("yaml")
                .line_number(true)
                .soft_wrap(true)
                .default_value(content.clone())
        })),
        _ => None,
    };

    window.open_sheet_at(Placement::Right, cx, move |sheet, _, cx| {
        let body = match (&text, &editor) {
            (Some(Ok(_)), Some(editor)) => div()
                .flex_1()
                .min_h_0()
                .child(
                    Editor::new(editor)
                        .readonly(true)
                        .h_full()
                        .aria_label("运行时配置"),
                )
                .into_any_element(),
            (Some(Err(message)), _) => div()
                .text_sm()
                .text_color(cx.theme().danger)
                .child(message.clone())
                .into_any_element(),
            _ => div().text_sm().child("正在加载…").into_any_element(),
        };
        sheet
            .title("运行时配置")
            .size(relative(0.6))
            .resizable(true)
            .on_close(|_, window, cx| {
                if let Some(app) = app_entity(window, &*cx) {
                    app.update(cx, |app, cx| app.close_runtime_config_dialog(cx));
                }
            })
            .child(div().size_full().flex().flex_col().p_2().child(body))
            .footer(
                div().flex().justify_end().child(
                    Button::new("close-runtime-config")
                        .label("关闭")
                        .on_click(|_, window, cx| {
                            if let Some(app) = app_entity(window, &*cx) {
                                app.update(cx, |app, cx| app.close_runtime_config_dialog(cx));
                            }
                            window.defer(cx, |window, cx| window.close_sheet(cx));
                        }),
                ),
            )
    });
}

fn auto_start_switch(checked: bool) -> Switch {
    Switch::new("core-auto-start")
        .accessibility_label("应用启动时自动启动内核")
        .checked(checked)
        .on_click(|checked, window, cx| {
            ApplicationSettings::set_core_auto_start(cx, *checked);
            if let Some(app) = app_entity(window, &*cx) {
                app.update(cx, |_, cx| cx.notify());
            }
        })
}

#[cfg(test)]
mod tests {
    use super::geodata_status_text;
    use crate::features::core_manager::geodata::GeodataProgress;

    fn progress(downloaded: u64, total: Option<u64>) -> GeodataProgress {
        GeodataProgress {
            file: "geoip.dat".to_string(),
            index: 1,
            total_files: 3,
            downloaded,
            total,
            bytes_per_second: 2048.0,
        }
    }

    #[test]
    fn geodata_status_shows_only_the_file_before_data_arrives() {
        assert_eq!(
            geodata_status_text(&progress(0, Some(100))),
            "正在下载 geodata（1/3）：geoip.dat"
        );
    }

    #[test]
    fn geodata_status_shows_amount_and_speed_when_total_is_known() {
        assert_eq!(
            geodata_status_text(&progress(1024, Some(4096))),
            "正在下载 geodata（1/3）：geoip.dat（1.00 KB / 4.00 KB，2.00 KB/s）"
        );
    }

    #[test]
    fn geodata_status_shows_downloaded_amount_when_total_is_unknown() {
        assert_eq!(
            geodata_status_text(&progress(1024, None)),
            "正在下载 geodata（1/3）：geoip.dat（1.00 KB 已下载，2.00 KB/s）"
        );
    }
}
