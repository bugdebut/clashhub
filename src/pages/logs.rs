//! The log of the program and of the core.
//!
//! The page has two tabs. The first shows the log file of the program and the
//! files that were rotated away; the rules of the rotation are set in the
//! program settings. The second shows the log of the core, which arrives over
//! the WebSocket interface of the core while it runs.

use gpui_kit::assets::IconName;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{ActiveTheme as _, Icon};
use gpui_kit::*;

use crate::app::{App, CORE_LOG_TAB, PROGRAM_LOG_TAB};
use crate::features::core_logs;
use crate::features::logging;
use crate::pages::settings::app_entity;

/// The tabs of the page.
const TABS: [&str; 2] = ["程序日志", "内核日志"];

/// Page ID: page.logs
pub fn render(app: &App, window: &mut Window, cx: &mut Context<App>) -> Div {
    div()
        .size_full()
        .flex()
        .flex_col()
        .child(page_header(cx))
        .child(tab_bar(app, cx))
        .child(content(app, window, cx))
}

fn page_header(cx: &mut Context<App>) -> Div {
    let open = Button::new("logs-open-directory")
        .label("打开日志目录")
        .ghost()
        .on_click(|_, _, cx| open_log_directory(cx));
    div()
        .flex()
        .flex_col()
        .gap_1()
        .p_4()
        .border_b_1()
        .border_color(cx.theme().border)
        .child(div().text_lg().font_semibold().child("日志"))
        .child(
            div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child("程序运行日志与内核日志；轮转规则在「程序配置」里设置。"),
        )
        .child(div().flex().items_center().gap_2().child(open))
}

/// The tabs that switch between the two logs.
fn tab_bar(app: &App, cx: &mut Context<App>) -> Div {
    div()
        .px_4()
        .pt_3()
        .border_b_1()
        .border_color(cx.theme().border)
        .child(
            TabBar::new("logs-tabs")
                .underline()
                .selected_index(app.logs.tab)
                .children(TABS.iter().map(|label| Tab::new().label(*label)))
                .on_click(move |index, window, cx| {
                    let tab = *index;
                    if let Some(app) = app_entity(window, cx) {
                        app.update(cx, |app, cx| app.select_log_tab(tab, cx));
                    }
                }),
        )
}

/// The toolbar of the tab that is shown.
fn toolbar(app: &App, _window: &mut Window, cx: &mut Context<App>) -> Div {
    let tab = app.logs.tab;
    let mut buttons = Vec::new();

    if tab == CORE_LOG_TAB {
        let paused = cx.default_global::<core_logs::CoreLogReader>().state.paused;
        buttons.push(
            Button::new("logs-core-pause")
                .label(if paused { "继续" } else { "暂停" })
                .icon(Icon::new(if paused {
                    IconName::Play
                } else {
                    IconName::Pause
                }))
                .ghost()
                .on_click(move |_, window, cx| {
                    if let Some(app) = app_entity(window, cx) {
                        app.update(cx, |app, cx| app.toggle_core_log_pause(cx));
                    }
                }),
        );
    }

    let refresh = Button::new("logs-refresh")
        .label("刷新")
        .icon(Icon::new(IconName::RefreshCw))
        .ghost()
        .on_click(move |_, window, cx| {
            if let Some(app) = app_entity(window, cx) {
                app.update(cx, |app, cx| app.refresh_log(tab, cx));
            }
        });
    buttons.push(refresh);

    div()
        .flex()
        .items_center()
        .gap_2()
        .px_4()
        .py_2()
        .border_b_1()
        .border_color(cx.theme().border)
        .children(buttons)
}

fn content(app: &App, window: &mut Window, cx: &mut Context<App>) -> Div {
    let body = if app.logs.tab == PROGRAM_LOG_TAB {
        program_log(app, cx)
    } else {
        core_log(cx)
    };
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .child(toolbar(app, window, cx))
        .child(
            div()
                .flex_1()
                .min_h_0()
                .overflow_y_scrollbar()
                .p_4()
                .child(body),
        )
}

/// The log file of the program and the rules it is rotated by.
fn program_log(app: &App, cx: &mut Context<App>) -> Div {
    let policy = logging::current_policy(cx);
    div()
        .flex()
        .flex_col()
        .gap_4()
        .child(rules_card(&policy, cx))
        .child(log_file_card(&app.logs.program, "程序日志", cx))
}

/// The log of the core, which arrives over the WebSocket interface.
fn core_log(cx: &mut Context<App>) -> Div {
    // The state is taken out of the global, so the context can be used again
    // while the lines are drawn.
    let state = cx
        .default_global::<core_logs::CoreLogReader>()
        .state
        .clone();

    let status = match (&state.error, state.paused) {
        (Some(reason), _) => format!("已断开：{reason}"),
        (None, true) => "已暂停收集；连接还在".to_string(),
        (None, false) => "通过内核的 WebSocket 接口读取".to_string(),
    };
    let mut content = div().text_sm().font_semibold().child("内核日志").child(
        div()
            .id("core-log-status")
            .aria_label("内核日志状态")
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child(status),
    );

    if let Some(reason) = &state.error {
        content = content.child(
            div()
                .text_sm()
                .text_color(cx.theme().danger)
                .child(format!("无法读取内核日志：{reason}")),
        );
    }

    if state.lines.is_empty() {
        content = content.child(
            div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(if state.error.is_some() {
                    "还没有内容。"
                } else {
                    "内核还没有推送日志。"
                }),
        );
    } else {
        let family = cx.theme().mono_font_family.clone();
        content = content.child(
            div()
                .id("core-log-content")
                .aria_label("内核日志内容")
                .max_h(px(560.0))
                .overflow_y_scrollbar()
                .rounded_md()
                .border_1()
                .border_color(cx.theme().border)
                .p_2()
                // The newest line is on top, so the log is read from there.
                .children(state.lines.iter().rev().map(|line| {
                    div()
                        .text_xs()
                        .font_family(family.clone())
                        .whitespace_nowrap()
                        .child(line.text())
                })),
        );
    }
    card(content, cx)
}

/// The rules the log files are rotated by.
fn rules_card(policy: &logging::RotationPolicy, cx: &mut Context<App>) -> Div {
    let rules = if !policy.enabled {
        "已关闭：日志写进同一个文件，不再轮转".to_string()
    } else {
        let mut parts = Vec::new();
        if policy.by_date {
            parts.push("按日期".to_string());
        }
        if policy.by_size {
            parts.push(format!("按大小（上限 {} MB）", policy.max_size_mb()));
        }
        if parts.is_empty() {
            "已开启，但没有选择轮转的条件".to_string()
        } else {
            format!("{}；最多保留 {} 个文件", parts.join("、"), policy.max_files)
        }
    };
    card(
        div().text_sm().font_semibold().child("轮转规则").child(
            div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(rules),
        ),
        cx,
    )
}

/// One log file: the file that is written to and the files that were rotated away.
fn log_file_card(file: &logging::LogFile, title: &str, cx: &mut Context<App>) -> Div {
    let where_ = match &file.path {
        Some(path) => format!("{} · {}", path.display(), logging::format_bytes(file.size)),
        None => "日志目录不可用".to_string(),
    };
    let mut content = div()
        .text_sm()
        .font_semibold()
        .child(title.to_string())
        .child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(where_),
        );
    if file.lines.is_empty() {
        content = content.child(
            div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child("还没有内容。"),
        );
    } else {
        let family = cx.theme().mono_font_family.clone();
        content = content.child(
            div()
                .id("program-log-content")
                .aria_label("程序日志内容")
                .max_h(px(560.0))
                .overflow_y_scrollbar()
                .rounded_md()
                .border_1()
                .border_color(cx.theme().border)
                .p_2()
                // The newest line is on top, so the log is read from there.
                .children(file.lines.iter().rev().map(|line| {
                    div()
                        .text_xs()
                        .font_family(family.clone())
                        .whitespace_nowrap()
                        .child(line.clone())
                })),
        );
    }
    if !file.rotated.is_empty() {
        content = content.child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(format!("已轮转 {} 个文件：", file.rotated.len())),
        );
        content = content.child(div().children(file.rotated.iter().map(|(name, size)| {
            div()
                .text_xs()
                .font_family(cx.theme().mono_font_family.clone())
                .whitespace_nowrap()
                .child(format!("{name} · {}", logging::format_bytes(*size)))
        })));
    }
    card(content, cx)
}

/// A card with a border around it.
fn card(content: Div, cx: &mut Context<App>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .rounded_lg()
        .border_1()
        .border_color(cx.theme().border)
        .p_3()
        .child(content)
}

fn open_log_directory(cx: &mut gpui_kit::App) {
    match logging::log_directory() {
        Ok(path) => cx.open_with_system(&path),
        Err(error) => {
            crate::features::application_config::ApplicationSettings::set_persistence_error(
                cx,
                format!("无法确定日志目录：{error}"),
            )
        }
    }
}
