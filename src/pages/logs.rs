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
use gpui_kit::base::ScrollbarMode;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::table::{ColumnSort, DataTable, TableDelegate, TableState};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, Size};
use gpui_kit::*;

use crate::app::{App, CORE_LOG_TAB, PROGRAM_LOG_TAB};
use crate::features::core_logs;
use crate::features::logging::{self, LogRow};
use crate::pages::components::data_table::{
    GroupButton, GroupColor, ShellDelegate, TableColumn, TableControls, TableShell,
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

/// The buttons of the level filter: the text on the button, the group of the
/// lines it keeps, and the colour of that level.
///
/// The text of a button is the colour of the level it stands for ✓, so the
/// reader sees what the button filters by ✓.
const LEVELS: [GroupButton; 5] = [
    GroupButton::new("全部", ""),
    GroupButton::colored("错误", "error", GroupColor::Danger),
    GroupButton::colored("警告", "warn", GroupColor::Warning),
    GroupButton::new("信息", "info"),
    GroupButton::colored("调试", "debug", GroupColor::Muted),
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
        .items_start()
        .justify_between()
        .gap_4()
        .p_4()
        .border_b_1()
        .border_color(cx.theme().border)
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(div().text_lg().font_semibold().child("日志"))
                .child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child("程序运行日志与内核日志；轮转规则在「程序配置」里设置。"),
                ),
        )
        .child(open)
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
fn toolbar(
    app: &App,
    _window: &mut Window,
    cx: &mut Context<App>,
    controls: Entity<TableControls<LogDelegate>>,
) -> Div {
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
        .justify_between()
        .gap_2()
        .px_4()
        .py_2()
        .border_b_1()
        .border_color(cx.theme().border)
        .child(div().flex().items_center().gap_2().children(buttons))
        .child(controls)
}

/// The log that is shown.
///
/// The table of the log takes the room that is left in the window, so its
/// last rows are never covered by the status bar.
fn content(app: &App, window: &mut Window, cx: &mut Context<App>) -> Div {
    // The controls of the table: the keyword box and the level buttons. They
    // are in the row of the buttons, so the reader sees them in one place.
    let key = log_key(app);
    let table_state = log_table_state(window, cx, key);
    let controls = window.use_keyed_state(
        SharedString::from(format!("{key}-controls")),
        cx,
        |window, cx| TableControls::new(window, cx, table_state.clone(), key, &LEVELS),
    );
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .child(toolbar(app, window, cx, controls.clone()))
        .child(if app.logs.tab == PROGRAM_LOG_TAB {
            program_log(app, window, cx)
        } else {
            core_log(window, cx)
        })
}

/// The key of the table of the log that is shown.
fn log_key(app: &App) -> &'static str {
    if app.logs.tab == PROGRAM_LOG_TAB {
        "program-log-table"
    } else {
        "core-log-table"
    }
}

/// The state of the table of the log that is shown.
fn log_table_state(
    window: &mut Window,
    cx: &mut Context<App>,
    key: &'static str,
) -> Entity<TableState<LogDelegate>> {
    window.use_keyed_state(key, cx, |window, cx| {
        TableState::new(LogDelegate::new(), window, cx)
            .sortable(true)
            .row_selectable(true)
            .col_selectable(false)
    })
}

/// The log file of the program.
fn program_log(app: &App, window: &mut Window, cx: &mut Context<App>) -> Div {
    let file = app.logs.program.clone();
    let rows: Vec<LogRow> = file
        .lines
        .iter()
        .rev()
        .map(|line| logging::parse_line(line))
        .collect();
    log_table(window, "program-log-table", "程序日志", cx, |delegate| {
        delegate.set_rows(&rows)
    })
}

/// The log of the core, which arrives over the WebSocket interface.
fn core_log(window: &mut Window, cx: &mut Context<App>) -> Div {
    // The state is taken out of the global, so the context can be used again
    // while the table is drawn.
    let state = cx
        .default_global::<core_logs::CoreLogReader>()
        .state
        .clone();

    // The rows are only built when the log changed, not on every frame.
    log_table(window, "core-log-table", "内核日志", cx, |delegate| {
        delegate.set_core_lines(&state.lines, state.version)
    })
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
    cx: &mut Context<App>,
    apply: impl FnOnce(&mut LogDelegate) -> bool,
) -> Div {
    let table_state = log_table_state(window, cx, key);
    // The lines come from the file or from the core, so the delegate is given
    // the newest ones. The table is not refreshed: the columns do not change,
    // and refreshing them would throw the widths the user dragged out away.
    table_state.update(cx, |table, cx| {
        // The table is only redrawn when something in it changed.
        if apply(table.delegate_mut()) {
            cx.notify();
        }
    });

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
        .child(
            div()
                .id(SharedString::from(format!("{key}-content")))
                .aria_label(format!("{title}内容"))
                // The table takes the room that is left, so its last rows are
                // never covered by the status bar.
                .flex_1()
                .min_h_0()
                .rounded_md()
                .border_1()
                .border_color(cx.theme().border)
                .child(
                    DataTable::new(&table_state)
                        .stripe(true)
                        .bordered(true)
                        // The scrollbars are always there ✓, so the reader sees
                        // there is more to scroll to ✓.
                        .scrollbar_mode(ScrollbarMode::Always)
                        .with_size(Size::Small)
                        .accessibility_label(title.to_string()),
                ),
        )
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
    /// The version of the log of the core the rows were built from.
    core_version: u64,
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
            core_version: 0,
        }
    }

    /// Puts the given lines in place of the old ones.
    ///
    /// Returns whether anything changed, so the table is only redrawn when it
    /// has to be.
    pub fn set_rows(&mut self, rows: &[LogRow]) -> bool {
        if self.rows == rows {
            return false;
        }
        self.rows = rows.to_vec();
        self.rebuild_rows();
        true
    }

    /// Puts the lines of the log of the core in place of the old ones.
    ///
    /// The lines are turned into rows only when the log changed: the version
    /// of the log says so, so a frame that shows the same lines builds
    /// nothing. Returns whether anything changed.
    pub fn set_core_lines(
        &mut self,
        lines: &[crate::features::core_logs::CoreLogLine],
        version: u64,
    ) -> bool {
        if version == self.core_version {
            return false;
        }
        self.core_version = version;
        let rows: Vec<LogRow> = lines.iter().rev().map(LogRow::of_core_line).collect();
        self.set_rows(&rows)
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
        let id = format!("log-cell-{row_ix}-{col_ix}");
        let level_color = level_color(&self.rows[row].level, cx);
        // The level is coloured, so an error is seen at once.
        if key == "level" {
            return crate::pages::components::data_table::cell_text(
                id,
                text,
                Some(TextStyleRefinement {
                    color: Some(level_color),
                    ..Default::default()
                }),
            );
        }
        if key == "message" {
            return crate::pages::components::data_table::cell_text(
                id,
                text,
                Some(TextStyleRefinement {
                    font_family: Some(cx.theme().mono_font_family.clone()),
                    ..Default::default()
                }),
            );
        }
        crate::pages::components::data_table::cell_text(id, text, None)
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
    #[test]
    fn the_table_is_told_to_redraw_only_when_the_lines_changed() {
        let mut delegate = LogDelegate::new();
        let rows = vec![row("2026-11-10 00:00:01", "INFO", "a")];
        assert!(delegate.set_rows(&rows), "the rows are new");
        assert!(!delegate.set_rows(&rows), "nothing changed");
        let other = vec![row("2026-11-10 00:00:02", "WARN", "b")];
        assert!(delegate.set_rows(&other), "the rows changed");
    }
    /// The lines of the core are turned into rows only when they changed ✓.
    #[test]
    fn the_lines_of_the_core_are_turned_into_rows_only_when_they_change() {
        use crate::features::core_logs::CoreLogLine;

        let line = |message: &str| CoreLogLine {
            time: None,
            level: "info".to_string(),
            message: message.to_string(),
        };
        let lines = vec![line("a"), line("b")];
        let mut delegate = LogDelegate::new();
        assert!(delegate.set_core_lines(&lines, 1), "the lines are new");
        assert!(!delegate.set_core_lines(&lines, 1), "nothing changed");
        assert_eq!(delegate.rows.len(), 2);
        // The newest line comes first ✓.
        assert_eq!(delegate.rows[0].message, "b");
        // The log says it changed, but the lines are the same ones: there is
        // nothing to draw ✓.
        assert!(!delegate.set_core_lines(&lines, 2), "the same lines");
        // Lines that are really new are drawn ✓.
        let more = vec![line("a"), line("b"), line("c")];
        assert!(delegate.set_core_lines(&more, 3), "a line was added");
        assert_eq!(delegate.rows[0].message, "c");
    }
}
