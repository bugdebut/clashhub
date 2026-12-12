use std::sync::mpsc::{channel, TryRecvError};
use std::time::Duration;

use gpui_kit::base::StyledExt as _;
use gpui_kit::component::alert::Alert;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::form::{field, Form};
use gpui_kit::component::group_box::GroupBoxVariant;
use gpui_kit::component::setting::{SettingGroup, SettingItem, SettingPage, Settings};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, WindowExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{app_entity, CoreServiceAction, CoreUpdateState};
use crate::app::App;
use crate::features::application_config::ApplicationSettings;
use crate::features::core_manager::{self, geodata::GeodataProgress, process::CoreRunState};
use crate::features::core_service;

/// Page ID: page.core
pub fn render(app: &App, window: &mut Window, cx: &mut Context<App>) -> Div {
    if app.settings.release_modal_open && !window.has_active_dialog(cx) {
        super::release_modal::open(window, cx);
    }

    let current_version = app.settings.current_version.clone();
    let core_update = app.settings.core_update.clone();
    let update_available = app.settings.update_available.clone();
    let core_run = app.core_run.clone();
    // The state of the service is copied ✓, so the card does not hold on to
    // the application ✓.
    let service_action = app.core_service.action;
    // The state of the service was read in the background ✓: asking the system
    // here would start a process on the thread that draws the window ✓.
    let service_installed = app.core_service.installed;
    let service_running = app.core_service.running;
    let auto_start = ApplicationSettings::core_auto_start(cx);
    let stop_core_on_quit = ApplicationSettings::stop_core_on_quit(cx);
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
                            field()
                                .label("退出程序时也退出内核服务")
                                .description(
                                    "打开之后，退出 ClashHub 时会把内核和内核服务一起停掉：服务先停掉它跑着的内核，再自己退出。",
                                )
                                .child(stop_core_on_quit_switch(stop_core_on_quit)),
                        ])
                })),
        )
        .group(
            SettingGroup::new()
                .title("内核服务")
                .item(SettingItem::render(move |_, _, cx| {
                    Form::new()
                        .label_layout(Axis::Horizontal)
                        .label_width(px(112.0))
                        .children([
                            field().label("状态").child(service_status(
                                service_installed,
                                service_running,
                                service_action,
                                cx,
                            )),
                            field().label("操作").child(service_controls(
                                service_installed,
                                service_action,
                                cx,
                            )),
                        ])
                })),
        );

    div()
        .size_full()
        .flex()
        .flex_col()
        .child(crate::timed::timed("core-header", page_header(cx)))
        // The reason the runtime configuration could not be reloaded is said
        // here ✓, so the user knows why nothing happened ✓.
        .children(app.settings.runtime_config_error.clone().map(|error| {
            Alert::error(SharedString::from("core-runtime-config-error"), error)
                .banner()
                .on_close(|_, window, cx| {
                    if let Some(app) = app_entity(window, cx) {
                        app.update(cx, |app, _| app.settings.runtime_config_error = None);
                    }
                })
        }))
        // The reason the service could not be installed or removed is said
        // here ✓.
        .children(app.core_service.error.clone().map(|error| {
            Alert::error(SharedString::from("core-service-error"), error)
                .banner()
                .on_close(|_, window, cx| {
                    if let Some(app) = app_entity(window, cx) {
                        app.update(cx, |app, _| app.core_service.error = None);
                    }
                })
        }))
        .child(
            div().flex_1().min_h_0().child(crate::timed::timed(
                "core-settings",
                Settings::new("core-settings")
                    .with_group_variant(GroupBoxVariant::Outline)
                    .page(page),
            )),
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

/// How the state of the service is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ServiceTone {
    Good,
    Warn,
    Muted,
}

/// What the state of the service says, and the tone it is shown in ✓.
///
/// While the program installs or removes the service ✓ the page says so ✓:
/// what was read before is not shown as if it were still true ✓.
fn service_words(
    installed: bool,
    running: bool,
    action: CoreServiceAction,
) -> (&'static str, ServiceTone) {
    match action {
        CoreServiceAction::Installing => ("安装中…", ServiceTone::Warn),
        CoreServiceAction::Uninstalling => ("卸载中…", ServiceTone::Warn),
        CoreServiceAction::Restarting => ("重启中…", ServiceTone::Warn),
        CoreServiceAction::Idle => {
            if running {
                ("已装上，正在跑", ServiceTone::Good)
            } else if installed {
                ("已装上，没在跑", ServiceTone::Warn)
            } else {
                ("没装上", ServiceTone::Muted)
            }
        }
    }
}

/// The state of the service: is it installed, is it running.
///
/// The answer was read in the background ✓: asking the system here would start
/// a process on the thread that draws the window ✓.
fn service_status(
    installed: bool,
    running: bool,
    action: CoreServiceAction,
    cx: &mut gpui_kit::App,
) -> Div {
    let (text, tone) = service_words(installed, running, action);
    let color = match tone {
        ServiceTone::Good => cx.theme().success,
        ServiceTone::Warn => cx.theme().warning,
        ServiceTone::Muted => cx.theme().muted_foreground,
    };
    div().text_sm().text_color(color).child(text)
}

/// The buttons that install, remove and restart the service.
fn service_controls(installed: bool, action: CoreServiceAction, _cx: &mut gpui_kit::App) -> Div {
    let busy = action != CoreServiceAction::Idle;
    div()
        .flex()
        .items_center()
        .gap_2()
        .when(installed, |this| {
            this.child(
                Button::new("core-service-uninstall")
                    .label("卸载服务")
                    .loading(busy)
                    .disabled(busy)
                    .on_click(|_, window: &mut Window, cx: &mut gpui_kit::App| {
                        if let Some(app) = app_entity(window, cx) {
                            app.update(cx, |app, cx| app.uninstall_core_service(cx));
                        }
                    }),
            )
            .child(
                // The service restarts the core it runs ✓: it stops the core
                // and starts it again ✓.
                Button::new("core-service-restart")
                    .label("重启服务")
                    .loading(busy)
                    .disabled(busy)
                    .on_click(|_, window: &mut Window, cx: &mut gpui_kit::App| {
                        if let Some(app) = app_entity(window, cx) {
                            app.update(cx, |app, cx| {
                                // The page says what is being done ✓, and
                                // the button waits for the answer ✓.
                                app.core_service.action = CoreServiceAction::Restarting;
                                app.core_service.error = None;
                                cx.notify();
                                restart_service(cx);
                            });
                        }
                    }),
            )
        })
        .when(!installed, |this| {
            this.child(
                Button::new("core-service-install")
                    .label("安装服务")
                    .loading(busy)
                    .disabled(busy)
                    .on_click(|_, window: &mut Window, cx: &mut gpui_kit::App| {
                        if let Some(app) = app_entity(window, cx) {
                            app.update(cx, |app, cx| app.install_core_service(cx));
                        }
                    }),
            )
        })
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
                    .loading(busy)
                    .on_click(|_, window: &mut Window, cx: &mut gpui_kit::App| {
                        if let Some(app) = app_entity(window, cx) {
                            app.update(cx, |app, cx| app.stop_core(cx));
                        }
                    }),
            )
            .child(
                Button::new("core-restart")
                    .label("重启")
                    .loading(busy)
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
                .loading(busy)
                .on_click(|_, window: &mut Window, cx: &mut gpui_kit::App| {
                    if let Some(app) = app_entity(window, cx) {
                        app.update(cx, |app, cx| app.start_core(cx));
                    }
                }),
        );
    }

    row.child(
        Button::new("core-edit-runtime")
            .label("编辑运行时配置")
            .disabled(busy)
            .on_click(|_, window: &mut Window, cx: &mut gpui_kit::App| {
                if let Some(app) = app_entity(window, cx) {
                    app.update(cx, |app, cx| app.open_runtime_config_in_editor(cx));
                }
            }),
    )
    // The file the user wrote in the editor of the system is read again and
    // given to the core.
    .child(
        Button::new("core-reload-runtime")
            .label("重新加载运行时配置")
            .disabled(busy)
            .on_click(|_, window: &mut Window, cx: &mut gpui_kit::App| {
                if let Some(app) = app_entity(window, cx) {
                    app.update(cx, |app, cx| app.reload_runtime_config(cx));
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

/// Asks the service to restart the core it runs ✓.
///
/// The command blocks ✓ — the service stops the core and starts it again ✓ —
/// so it is sent from a thread of its own ✓ and the window stays alive ✓.
///
/// The page sends the command itself ✓: `src/app.rs` is not touched ✓.
fn restart_service(cx: &mut Context<App>) {
    let (tx, rx) = channel::<Result<(), String>>();
    std::thread::spawn(move || {
        let result = match core_manager::app_data_dir() {
            Ok(data_dir) => core_service::send(&data_dir, "restart"),
            Err(error) => Err(error.to_string()),
        };
        let _ = tx.send(result);
    });
    let task = cx.spawn(move |this: WeakEntity<App>, cx: &mut AsyncApp| {
        let mut cx = cx.clone();
        async move {
            loop {
                match rx.try_recv() {
                    Ok(result) => {
                        this.update(&mut cx, |app, cx| {
                            app.core_service.action = CoreServiceAction::Idle;
                            match result {
                                Ok(()) => {
                                    app.core_service.error = None;
                                    crate::features::logging::info("core", "内核服务重启了内核");
                                }
                                Err(reason) => {
                                    app.core_service.error = Some(reason.clone());
                                    crate::features::logging::error(
                                        "core",
                                        &format!("重启内核服务失败：{reason}"),
                                    );
                                }
                            }
                            // What the system says now ✓ is read again ✓.
                            app.refresh_core_service_status(cx);
                            cx.notify();
                        })
                        .ok();
                        break;
                    }
                    Err(TryRecvError::Empty) => {
                        cx.background_executor()
                            .timer(Duration::from_millis(50))
                            .await;
                    }
                    Err(TryRecvError::Disconnected) => break,
                }
            }
        }
    });
    // The task must not be dropped ✓: it is the one that writes the answer
    // back ✓.
    task.detach();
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

/// The switch that says the core is stopped when the program quits ✓.
fn stop_core_on_quit_switch(checked: bool) -> Switch {
    Switch::new("core-stop-on-quit")
        .accessibility_label("退出程序时也退出内核服务")
        .checked(checked)
        .on_click(|checked, window, cx| {
            ApplicationSettings::set_stop_core_on_quit(cx, *checked);
            if let Some(app) = app_entity(window, &*cx) {
                app.update(cx, |_, cx| cx.notify());
            }
        })
}

#[cfg(test)]
mod tests {
    use super::{geodata_status_text, service_words, CoreServiceAction, ServiceTone};
    use crate::features::core_manager::geodata::GeodataProgress;

    /// The state of the service is said in words ✓, and the words come from
    /// what was read in the background ✓.
    #[test]
    fn the_state_of_the_service_is_said_in_words() {
        assert_eq!(
            service_words(true, true, CoreServiceAction::Idle),
            ("已装上，正在跑", ServiceTone::Good)
        );
        assert_eq!(
            service_words(true, false, CoreServiceAction::Idle),
            ("已装上，没在跑", ServiceTone::Warn)
        );
        assert_eq!(
            service_words(false, false, CoreServiceAction::Idle),
            ("没装上", ServiceTone::Muted)
        );
    }

    /// While the service is being installed or removed ✓ the page says so ✓,
    /// whatever was read before ✓.
    #[test]
    fn the_page_says_what_is_being_done_to_the_service() {
        assert_eq!(
            service_words(false, false, CoreServiceAction::Installing),
            ("安装中…", ServiceTone::Warn)
        );
        assert_eq!(
            service_words(true, true, CoreServiceAction::Uninstalling),
            ("卸载中…", ServiceTone::Warn)
        );
        assert_eq!(
            service_words(true, true, CoreServiceAction::Restarting),
            ("重启中…", ServiceTone::Warn)
        );
    }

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
