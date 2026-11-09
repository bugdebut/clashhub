//! The log of the program and of the core.
//!
//! The page has two tabs. The first shows the log file of the program and the
//! files that were rotated away; the rules of the rotation are set in the
//! program settings. The second shows the log of the core, which arrives over
//! the WebSocket interface of the core while it runs.
//!
//! Both logs are shown in a table, so a long log does not slow the page down.

use gpui_kit::assets::IconName;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::table::{Column, ColumnSort, DataTable, TableDelegate, TableState};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, Size};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::{App, CORE_LOG_TAB, PROGRAM_LOG_TAB};
use crate::features::core_logs;
use crate::features::logging::{self, LogRow};
use crate::pages::settings::app_entity;

/// The tabs of the page.
const TABS: [&str; 2] = ["程序日志", "内核日志"];

/// The keys of the columns, in the order they are drawn.
const COLUMNS: [&str; 4] = ["time", "level", "scope", "message"];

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
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .child(toolbar(app, window, cx))
        .child(div().flex_1().min_h_0().overflow_y_scrollbar().p_4().child(
            if app.logs.tab == PROGRAM_LOG_TAB {
                program_log(app, window, cx)
            } else {
                core_log(window, cx)
            },
        ))
}

/// The log file of the program and the rules it is rotated by.
fn program_log(app: &App, window: &mut Window, cx: &mut Context<App>) -> Div {
    let policy = logging::current_policy(cx);
    let file = app.logs.program.clone();
    let rows: Vec<LogRow> = file
        .lines
        .iter()
        .rev()
        .map(|line| logging::parse_line(line))
        .collect();
    div()
        .flex()
        .flex_col()
        .gap_4()
        .child(rules_card(&policy, cx))
        .child(log_table(
            window,
            "program-log-table",
            "程序日志",
            rows,
            file.path.as_ref().map(|path| path.display().to_string()),
            Some(format!(
                "{} · {}",
                file.path
                    .as_ref()
                    .map(|path| path.display().to_string())
                    .unwrap_or_default(),
                logging::format_bytes(file.size)
            )),
            cx,
        ))
        .child(rotated_card(&file.rotated, cx))
}

/// The log of the core, which arrives over the WebSocket interface.
fn core_log(window: &mut Window, cx: &mut Context<App>) -> Div {
    // The state is taken out of the global, so the context can be used again
    // while the table is drawn.
    let state = cx
        .default_global::<core_logs::CoreLogReader>()
        .state
        .clone();

    let status = match (&state.error, state.paused) {
        (Some(reason), _) => format!("已断开：{reason}"),
        (None, true) => "已暂停收集；连接还在".to_string(),
        (None, false) => "通过内核的 WebSocket 接口读取".to_string(),
    };

    let rows: Vec<LogRow> = state.lines.iter().rev().map(LogRow::of_core_line).collect();

    div()
        .flex()
        .flex_col()
        .gap_4()
        .child(
            div().text_sm().font_semibold().child("内核日志").child(
                div()
                    .id("core-log-status")
                    .aria_label("内核日志状态")
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(status),
            ),
        )
        .child(log_table(
            window,
            "core-log-table",
            "内核日志",
            rows,
            None,
            None,
            cx,
        ))
}

/// The table of the lines of a log.
///
/// The table keeps its own state — the scroll position and the order of the
/// columns — so it is kept in the window and not made anew every frame.
fn log_table(
    window: &mut Window,
    key: &'static str,
    title: &str,
    rows: Vec<LogRow>,
    path: Option<String>,
    info: Option<String>,
    cx: &mut Context<App>,
) -> Div {
    let table_state = window.use_keyed_state(key, cx, |window, cx| {
        TableState::new(LogDelegate::new(), window, cx)
            .sortable(true)
            .row_selectable(true)
            .col_selectable(false)
    });
    table_state.update(cx, |table, cx| {
        table.delegate_mut().set_rows(rows);
        table.refresh(cx);
    });

    let mut header = div().text_sm().font_semibold().child(title.to_string());
    if let Some(info) = info {
        header = header.child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(info),
        );
    }

    div()
        .flex()
        .flex_col()
        .gap_2()
        .rounded_lg()
        .border_1()
        .border_color(cx.theme().border)
        .p_3()
        .child(header)
        .child(
            div()
                .id(SharedString::from(format!("{key}-content")))
                .aria_label(format!("{title}内容"))
                .h(px(560.))
                .rounded_md()
                .border_1()
                .border_color(cx.theme().border)
                .child(
                    DataTable::new(&table_state)
                        .stripe(true)
                        .bordered(true)
                        .with_size(Size::Small)
                        .accessibility_label(title.to_string()),
                ),
        )
        .when_some(path, |this, path| {
            this.child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(path),
            )
        })
}

/// The files that were rotated away.
fn rotated_card(rotated: &[(String, u64)], cx: &mut Context<App>) -> Div {
    let mut content = div().text_sm().font_semibold().child("已轮转的文件");
    if rotated.is_empty() {
        content = content.child(
            div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child("还没有轮转过的文件。"),
        );
    } else {
        content = content.child(
            div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(format!("共 {} 个文件：", rotated.len())),
        );
        content = content.child(div().children(rotated.iter().map(|(name, size)| {
            div()
                .text_xs()
                .font_family(cx.theme().mono_font_family.clone())
                .whitespace_nowrap()
                .child(format!("{name} · {}", logging::format_bytes(*size)))
        })));
    }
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

/// The data of the table of a log.
///
/// The delegate holds the lines it shows, so the table can sort them without
/// touching the state of the program.
pub struct LogDelegate {
    /// The lines, in the order they are shown.
    rows: Vec<LogRow>,
    /// The columns of the table.
    columns: Vec<Column>,
}

impl LogDelegate {
    /// A delegate over no lines.
    pub fn new() -> Self {
        Self {
            rows: Vec::new(),
            columns: columns(),
        }
    }

    /// Puts the given lines in place of the old ones.
    pub fn set_rows(&mut self, rows: Vec<LogRow>) {
        if self.rows == rows {
            return;
        }
        self.rows = rows;
    }
}

/// The columns of the table of a log.
fn columns() -> Vec<Column> {
    vec![
        Column::new("time", "时间").width(px(170.)).fixed_left(),
        Column::new("level", "级别").width(px(90.)),
        Column::new("scope", "来源").width(px(130.)),
        Column::new("message", "内容").width(px(600.)),
    ]
}

impl TableDelegate for LogDelegate {
    fn columns_count(&self, _: &gpui_kit::App) -> usize {
        self.columns.len()
    }

    fn rows_count(&self, _: &gpui_kit::App) -> usize {
        self.rows.len()
    }

    fn column(&self, col_ix: usize, _: &gpui_kit::App) -> Column {
        self.columns[col_ix].clone()
    }

    /// Sorts the lines by the column that was clicked.
    fn perform_sort(
        &mut self,
        col_ix: usize,
        sort: ColumnSort,
        _: &mut Window,
        _: &mut Context<TableState<Self>>,
    ) {
        let key = COLUMNS.get(col_ix).copied().unwrap_or_default();
        match sort {
            ColumnSort::Default => {}
            ColumnSort::Ascending => sort_by(&mut self.rows, key, true),
            ColumnSort::Descending => sort_by(&mut self.rows, key, false),
        }
    }

    fn render_td(
        &mut self,
        row_ix: usize,
        col_ix: usize,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let Some(row) = self.rows.get(row_ix) else {
            return div().into_any_element();
        };
        let key = COLUMNS.get(col_ix).copied().unwrap_or_default();
        let text = match key {
            "time" => row.time.clone(),
            "level" => row.level.clone(),
            "scope" => row.scope.clone(),
            "message" => row.message.clone(),
            _ => String::new(),
        };
        let level_color = level_color(&row.level, cx);
        // The level is coloured, so an error is seen at once.
        if key == "level" {
            return div().text_color(level_color).child(text).into_any_element();
        }
        if key == "message" {
            return div()
                .font_family(cx.theme().mono_font_family.clone())
                .child(text)
                .into_any_element();
        }
        text.into_any_element()
    }

    /// The text a screen reader reads for the cell.
    fn cell_label(&self, row_ix: usize, col_ix: usize, _: &gpui_kit::App) -> Option<SharedString> {
        let row = self.rows.get(row_ix)?;
        let key = COLUMNS.get(col_ix).copied().unwrap_or_default();
        let text = match key {
            "time" => row.time.clone(),
            "level" => row.level.clone(),
            "scope" => row.scope.clone(),
            "message" => row.message.clone(),
            _ => String::new(),
        };
        (!text.is_empty()).then(|| text.into())
    }
}

/// The colour of the level of a line.
fn level_color(level: &str, cx: &mut Context<TableState<LogDelegate>>) -> Hsla {
    match level.to_ascii_uppercase().as_str() {
        "ERROR" | "错误" => cx.theme().danger,
        "WARNING" | "WARN" | "警告" => cx.theme().warning,
        "DEBUG" | "调试" => cx.theme().muted_foreground,
        _ => cx.theme().foreground,
    }
}

/// Sorts the lines by the given column.
fn sort_by(rows: &mut [LogRow], key: &str, ascending: bool) {
    match key {
        "time" => rows.sort_by(|left, right| left.time.cmp(&right.time)),
        "level" => rows.sort_by(|left, right| left.level.cmp(&right.level)),
        "scope" => rows.sort_by(|left, right| left.scope.cmp(&right.scope)),
        "message" => rows.sort_by(|left, right| left.message.cmp(&right.message)),
        _ => return,
    }
    if !ascending {
        rows.reverse();
    }
}

#[cfg(test)]
mod tests {
    use super::{sort_by, LogDelegate};
    use crate::features::logging::LogRow;

    fn row(time: &str, level: &str, message: &str) -> LogRow {
        LogRow {
            time: time.to_string(),
            level: level.to_string(),
            scope: "core".to_string(),
            message: message.to_string(),
        }
    }

    #[test]
    fn the_table_has_a_column_for_every_key() {
        let delegate = LogDelegate::new();
        assert_eq!(delegate.columns.len(), super::COLUMNS.len());
    }

    #[test]
    fn the_lines_are_sorted_by_the_given_column() {
        let mut rows = vec![
            row("2026-11-10 00:00:02", "INFO", "b"),
            row("2026-11-10 00:00:01", "ERROR", "a"),
            row("2026-11-10 00:00:03", "WARN", "c"),
        ];
        sort_by(&mut rows, "time", true);
        let times: Vec<&str> = rows.iter().map(|row| row.time.as_str()).collect();
        assert_eq!(
            times,
            vec![
                "2026-11-10 00:00:01",
                "2026-11-10 00:00:02",
                "2026-11-10 00:00:03"
            ]
        );

        sort_by(&mut rows, "time", false);
        let times: Vec<&str> = rows.iter().map(|row| row.time.as_str()).collect();
        assert_eq!(
            times,
            vec![
                "2026-11-10 00:00:03",
                "2026-11-10 00:00:02",
                "2026-11-10 00:00:01"
            ]
        );
    }
}
