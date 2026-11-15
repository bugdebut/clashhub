//! The log of the program and of the core.
//!
//! The page has two tabs. The first shows the log file of the program and the
//! files that were rotated away; the rules of the rotation are set in the
//! program settings. The second shows the log of the core, which arrives over
//! the WebSocket interface of the core while it runs.
//!
//! Both logs are shown in a table, so a long log does not slow the page down.

use std::cmp::Ordering;

use gpui_kit::assets::IconName;
use gpui_kit::base::plot::label::measure_text_width;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::table::{ColumnSort, DataTable, TableDelegate, TableState};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, Size};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::{App, CORE_LOG_TAB, PROGRAM_LOG_TAB};
use crate::features::core_logs;
use crate::features::logging::{self, LogRow};
use crate::pages::components::data_table::{
    table_height, ShellDelegate, TableColumn, TableControls, TableShell,
};
use crate::pages::settings::app_entity;

/// The tabs of the page.
const TABS: [&str; 2] = ["程序日志", "内核日志"];

/// The columns of the table of a log: the key, the name and the width the
/// column starts at.
const COLUMNS: [(&str, &str, f32); 4] = [
    // The time is a date and a time of day, so the column is wide enough for
    // both.
    ("time", "时间", 190.),
    ("level", "级别", 90.),
    ("scope", "来源", 130.),
    ("message", "内容", 600.),
];

/// The room the page needs around the table.
///
/// The head of the page, the tabs, the toolbar, the rules of the rotation and
/// the frame of the table take this much room; the table takes what is left
/// of the window. The number is a guess, because the height of the text
/// depends on the font of the system: what does not fit is read by scrolling
/// the page.
const ROOM_AROUND_TABLE: f32 = 507.;

/// The buttons of the level filter: the text on the button and the group of
/// the lines it keeps.
const LEVELS: [(&str, &str); 5] = [
    ("全部", ""),
    ("错误", "error"),
    ("警告", "warn"),
    ("信息", "info"),
    ("调试", "debug"),
];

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

/// The log that is shown.
///
/// The window can be too short for the whole log, so the content scrolls:
/// the table keeps the room it needs, and the user scrolls the page to it.
fn content(app: &App, window: &mut Window, cx: &mut Context<App>) -> impl IntoElement {
    div()
        .flex_1()
        .min_h_0()
        .overflow_y_scrollbar()
        .child(toolbar(app, window, cx))
        .child(if app.logs.tab == PROGRAM_LOG_TAB {
            program_log(app, window, cx)
        } else {
            core_log(window, cx)
        })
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
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .gap_4()
        .p_4()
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
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .gap_4()
        .p_4()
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
/// The table keeps its own state — the scroll position, the order of the
/// columns and the widths of them — so it is kept in the window and not made
/// anew every frame.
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
    // The controls of the table: the filter, and the memory of the columns.
    let controls = window.use_keyed_state(
        SharedString::from(format!("{key}-controls")),
        cx,
        |window, cx| TableControls::new(window, cx, table_state.clone(), key, &LEVELS),
    );

    // The lines come from the file or from the core, so the delegate is given
    // the newest ones. The table is not refreshed: the columns do not change,
    // and refreshing them would throw the widths the user dragged out away.
    table_state.update(cx, |table, cx| {
        table.delegate_mut().set_rows(&rows);
        cx.notify();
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
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .gap_2()
        .rounded_lg()
        .border_1()
        .border_color(cx.theme().border)
        .p_3()
        .child(header)
        .child(controls)
        .child(
            div()
                .id(SharedString::from(format!("{key}-content")))
                .aria_label(format!("{title}内容"))
                // The table takes the room of the window that is left, so its
                // last rows are never covered by the status bar.
                .h(table_height(window, ROOM_AROUND_TABLE))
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
fn rotated_card(rotated: &[(String, u64)], cx: &mut Context<App>) -> impl IntoElement {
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
/// The delegate holds the lines it shows, so the table can sort and filter
/// them without touching the state of the program.
pub struct LogDelegate {
    /// All the lines the table has.
    rows: Vec<LogRow>,
    /// The lines that are shown, in the order they are shown. They are indexes
    /// into `rows`, so filtering and sorting do not undo each other.
    visible: Vec<usize>,
    /// The columns, their order and widths, the sort and the filter.
    shell: TableShell,
}

impl LogDelegate {
    /// A delegate over no lines.
    pub fn new() -> Self {
        let mut shell = TableShell::new(columns());
        // The newest line is first, so the time starts out descending.
        shell.sort_by_key("time", ColumnSort::Descending);
        Self {
            rows: Vec::new(),
            visible: Vec::new(),
            shell,
        }
    }

    /// Puts the given lines in place of the old ones.
    pub fn set_rows(&mut self, rows: &[LogRow]) {
        if self.rows == rows {
            return;
        }
        self.rows = rows.to_vec();
        self.rebuild_rows();
    }

    /// The text of a cell.
    fn cell_text(&self, row_ix: usize, key: &str) -> String {
        let Some(row) = self.rows.get(row_ix) else {
            return String::new();
        };
        match key {
            "time" => row.time.clone(),
            "level" => row.level.clone(),
            "scope" => row.scope.clone(),
            "message" => row.message.clone(),
            _ => String::new(),
        }
    }

    /// Whether the line is kept by the filter.
    fn keeps(&self, row: &LogRow) -> bool {
        if !self.shell.keyword().is_empty()
            && !self.shell.matches(&row.time)
            && !self.shell.matches(&row.level)
            && !self.shell.matches(&row.scope)
            && !self.shell.matches(&row.message)
        {
            return false;
        }
        self.shell.in_groups(level_group(&row.level))
    }
}

/// The columns of the table of a log.
fn columns() -> Vec<TableColumn> {
    COLUMNS
        .iter()
        .map(|(key, name, width)| {
            let column = TableColumn::new(key, name, *width);
            match *key {
                // The time stays in sight when the table is scrolled sideways.
                "time" => column.fixed_left(),
                _ => column,
            }
        })
        .collect()
}

/// The group a level belongs to.
///
/// The program writes its levels in capitals and the core writes them in
/// small letters, and the core says "warning" where the program says "WARN".
fn level_group(level: &str) -> &'static str {
    match level {
        "ERROR" | "error" | "Error" | "FATAL" | "fatal" | "错误" => "error",
        "WARN" | "warn" | "Warn" | "WARNING" | "warning" | "Warning" | "警告" => "warn",
        "DEBUG" | "debug" | "Debug" | "TRACE" | "trace" | "调试" => "debug",
        _ => "info",
    }
}

impl ShellDelegate for LogDelegate {
    fn shell(&self) -> &TableShell {
        &self.shell
    }

    fn shell_mut(&mut self) -> &mut TableShell {
        &mut self.shell
    }

    /// Works out which lines are shown, and in which order.
    ///
    /// The lines are filtered first and sorted after, so the sort is on the
    /// lines the table shows and not on all of them.
    fn rebuild_rows(&mut self) {
        let visible: Vec<usize> = self
            .rows
            .iter()
            .enumerate()
            .filter(|(_, row)| self.keeps(row))
            .map(|(ix, _)| ix)
            .collect();
        self.visible = visible;
        self.sort_rows();
    }
}

impl LogDelegate {
    /// Sorts the lines that are shown.
    fn sort_rows(&mut self) {
        let Some((key, order)) = self.shell.sort() else {
            return;
        };
        let rows = &self.rows;
        match order {
            // The order the lines came in.
            ColumnSort::Default => self.visible.sort_unstable(),
            ColumnSort::Ascending => self
                .visible
                .sort_by(|left, right| compare(rows, key, *left, *right)),
            ColumnSort::Descending => self
                .visible
                .sort_by(|left, right| compare(rows, key, *right, *left)),
        }
    }
}

impl TableDelegate for LogDelegate {
    fn columns_count(&self, _: &gpui_kit::App) -> usize {
        self.shell.columns_count()
    }

    fn rows_count(&self, _: &gpui_kit::App) -> usize {
        self.visible.len()
    }

    fn column(&self, col_ix: usize, _: &gpui_kit::App) -> gpui_kit::component::table::Column {
        self.shell.column(col_ix)
    }

    /// Sorts the lines by the column that was clicked.
    fn perform_sort(
        &mut self,
        col_ix: usize,
        sort: ColumnSort,
        _: &mut Window,
        _: &mut Context<TableState<Self>>,
    ) {
        self.shell.set_sort(col_ix, sort);
        self.sort_rows();
    }

    fn render_td(
        &mut self,
        row_ix: usize,
        col_ix: usize,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let Some(&row) = self.visible.get(row_ix) else {
            return div().into_any_element();
        };
        let key = self.shell.key_at(col_ix);
        let text = self.cell_text(row, key);
        let level_color = level_color(&self.rows[row].level, cx);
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
        let row = *self.visible.get(row_ix)?;
        let key = self.shell.key_at(col_ix);
        let text = self.cell_text(row, key);
        (!text.is_empty()).then(|| text.into())
    }

    /// The width the column needs to show its content whole.
    ///
    /// It is what a double-click on the resize handle asks for.
    fn fit_column(
        &mut self,
        col_ix: usize,
        window: &mut Window,
        _: &mut Context<TableState<Self>>,
    ) -> Option<Pixels> {
        let key = self.shell.key_at(col_ix);
        let mut widest = 0.0f32;
        for &row in &self.visible {
            let text = self.cell_text(row, key);
            widest = widest.max(measure_text_width(&text.into(), px(14.), window));
        }
        // The header is at least as wide as its name, and a column that can
        // be sorted holds the arrows of the table as well.
        let header = self.shell.name_at(col_ix);
        let mut header_width = measure_text_width(&header.into(), px(14.), window);
        if self.shell.sortable_at(col_ix) {
            // The arrows are a 0.75rem icon with 2 px of padding on each side.
            header_width += 16.;
        }
        widest = widest.max(header_width);
        Some(px(widest))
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

/// Compares two lines by the given column.
fn compare(rows: &[LogRow], key: &str, left: usize, right: usize) -> Ordering {
    let (Some(left), Some(right)) = (rows.get(left), rows.get(right)) else {
        return Ordering::Equal;
    };
    match key {
        "time" => left.time.cmp(&right.time),
        "level" => left.level.cmp(&right.level),
        "scope" => left.scope.cmp(&right.scope),
        "message" => left.message.cmp(&right.message),
        _ => Ordering::Equal,
    }
}

#[cfg(test)]
mod tests {
    use super::{compare, level_group, LogDelegate};
    use crate::features::logging::LogRow;
    use crate::pages::components::data_table::ShellDelegate;
    use gpui_kit::component::table::ColumnSort;
    use std::cmp::Ordering;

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
        assert_eq!(delegate.shell().columns_count(), super::COLUMNS.len());
    }

    #[test]
    fn the_lines_are_sorted_by_the_given_column() {
        let rows = vec![
            row("2026-11-10 00:00:02", "INFO", "b"),
            row("2026-11-10 00:00:01", "ERROR", "a"),
            row("2026-11-10 00:00:03", "WARN", "c"),
        ];
        assert_eq!(
            compare(&rows, "time", 0, 1),
            Ordering::Greater,
            "00:00:02 comes after 00:00:01"
        );
        assert_eq!(compare(&rows, "time", 1, 0), Ordering::Less);
        assert_eq!(
            compare(&rows, "message", 0, 1),
            Ordering::Greater,
            "b comes after a"
        );
    }

    #[test]
    fn the_levels_of_the_program_and_of_the_core_are_the_same_group() {
        assert_eq!(level_group("ERROR"), "error");
        assert_eq!(level_group("error"), "error");
        assert_eq!(level_group("WARN"), "warn");
        assert_eq!(level_group("warning"), "warn");
        assert_eq!(level_group("DEBUG"), "debug");
        assert_eq!(level_group("debug"), "debug");
        assert_eq!(level_group("INFO"), "info");
        assert_eq!(level_group("info"), "info");
    }

    #[test]
    fn the_filter_keeps_the_lines_that_hold_the_keyword() {
        let mut delegate = LogDelegate::new();
        delegate.set_rows(&[
            row("2026-11-10 00:00:01", "INFO", "first"),
            row("2026-11-10 00:00:02", "ERROR", "second"),
        ]);
        assert_eq!(delegate.visible.len(), 2);

        delegate.shell_mut().set_keyword("second");
        delegate.rebuild_rows();
        assert_eq!(delegate.visible, vec![1]);

        delegate.shell_mut().set_keyword("");
        delegate.rebuild_rows();
        assert_eq!(delegate.visible.len(), 2);
    }

    #[test]
    fn the_level_filter_keeps_the_lines_of_that_level() {
        let mut delegate = LogDelegate::new();
        delegate.set_rows(&[
            row("2026-11-10 00:00:01", "INFO", "first"),
            row("2026-11-10 00:00:02", "ERROR", "second"),
            row("2026-11-10 00:00:03", "error", "third"),
        ]);
        // The newest line is first, so the errors come in that order.
        delegate.shell_mut().set_groups(vec!["error".to_string()]);
        delegate.rebuild_rows();
        assert_eq!(delegate.visible, vec![2, 1]);

        delegate.shell_mut().set_groups(Vec::new());
        delegate.rebuild_rows();
        assert_eq!(delegate.visible.len(), 3);
    }

    #[test]
    fn the_sort_is_on_the_lines_the_table_shows() {
        let mut delegate = LogDelegate::new();
        delegate.set_rows(&[
            row("2026-11-10 00:00:03", "INFO", "c"),
            row("2026-11-10 00:00:01", "INFO", "a"),
            row("2026-11-10 00:00:02", "INFO", "b"),
        ]);
        delegate.shell_mut().set_sort(0, ColumnSort::Ascending);
        delegate.rebuild_rows();
        assert_eq!(delegate.visible, vec![1, 2, 0]);

        // The filter and the sort do not undo each other.
        delegate.shell_mut().set_groups(vec!["info".to_string()]);
        delegate.shell_mut().set_keyword("b");
        delegate.rebuild_rows();
        assert_eq!(delegate.visible, vec![2]);
    }
}
