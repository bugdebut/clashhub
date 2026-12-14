//! The connections of the core, as the core reports them.
//!
//! The core pushes a snapshot of its active connections over the WebSocket
//! interface `/connections`, every second. The page shows them in a table, the
//! newest first.
//!
//! The page has two tabs. The first shows the connections that are open, the
//! second one the connections that are gone: the core only reports the open
//! ones, so a connection that is not in the snapshot any more is closed.

use std::cmp::Ordering;

use gpui_kit::base::plot::label::measure_text_width;
use gpui_kit::base::{ScrollbarMode, StyledExt as _};
use gpui_kit::component::button::Button;
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenuItem};
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::table::{ColumnSort, DataTable, TableDelegate, TableState};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, Size};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::{App, ConnectionsPageState, ACTIVE_CONNECTIONS_TAB, CLOSED_CONNECTIONS_TAB};
use crate::features::core_stats::connections::Connection;
use crate::features::core_stats::{ConnectionsReader, ConnectionsState};
use crate::pages::components::data_table::{
    cell, ShellDelegate, TableColumn, TableControls, TableShell,
};
use crate::pages::settings::app_entity;

/// The tabs of the page: the connections that are open and the ones that
/// are gone.
const TABS: [&str; 2] = ["活动连接", "已关闭连接"];

/// The columns of the table of the connections: the key, the name and the
/// width the column starts at.
const COLUMNS: [(&str, &str, f32); 8] = [
    ("start", "建立时间", 160.),
    ("source", "来源", 180.),
    ("destination", "目标", 200.),
    ("host", "域名", 200.),
    ("kind", "协议", 90.),
    ("chains", "链路", 200.),
    ("rule", "规则", 200.),
    ("traffic", "流量", 160.),
];

/// Page ID: page.connections
pub fn render(app: &App, window: &mut Window, cx: &mut Context<App>) -> Div {
    // The state of the core is taken out of the global, so the context can be
    // used again while the table is drawn.
    let state = cx.default_global::<ConnectionsReader>().state.clone();
    let tab = app.connections.tab;

    div()
        .size_full()
        .flex()
        .flex_col()
        .child(page_header(&state, tab, cx))
        .child(tab_bar(app, cx))
        .child(table(window, &state, tab, &app.connections, cx))
}

/// The tabs that switch between the connections that are open and the ones
/// that are gone.
fn tab_bar(app: &App, cx: &mut Context<App>) -> Div {
    div()
        .px_4()
        .pt_3()
        .border_b_1()
        .border_color(cx.theme().border)
        .child(
            TabBar::new("connections-tabs")
                .underline()
                .selected_index(app.connections.tab)
                .children(TABS.iter().map(|label| Tab::new().label(*label)))
                .on_click(move |index, window, cx| {
                    let tab = *index;
                    if let Some(app) = app_entity(window, cx) {
                        app.update(cx, |app, cx| app.select_connections_tab(tab, cx));
                    }
                }),
        )
}

/// The head of the page: what the page is and how the core is doing.
fn page_header(state: &ConnectionsState, tab: usize, cx: &mut Context<App>) -> Div {
    let status = match (&state.error, state.running) {
        (Some(reason), _) => format!("已断开：{reason}"),
        (None, true) => "通过内核的 WebSocket 接口读取".to_string(),
        (None, false) => "还没有连上内核".to_string(),
    };
    // The number of the rows is the number of the tab that is shown.
    let name = match tab {
        CLOSED_CONNECTIONS_TAB => "已关闭连接",
        _ => "活动连接",
    };
    let count = rows_of(state, tab).len();
    let totals = format!(
        "{name} {count} 条 · 上行 {} · 下行 {} · 内核内存 {}",
        format_bytes(state.upload_total),
        format_bytes(state.download_total),
        format_bytes(state.memory),
    );
    div()
        .flex()
        .flex_col()
        .gap_1()
        .p_4()
        .border_b_1()
        .border_color(cx.theme().border)
        .child(div().text_lg().font_semibold().child("连接"))
        .child(
            div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child("内核当前的活动连接和已经关闭的连接；默认按建立时间倒序，最新的在最上面。"),
        )
        .child(
            div().flex().items_center().justify_between().gap_3().child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .id("connections-status")
                            .aria_label("连接状态")
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(status),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(totals),
                    ),
            ),
        )
}

/// The button that asks the core to close every connection ✓.
///
/// It sits next to the filter of the table ✓, on the tab of the connections
/// that are open ✓: those are the ones it acts on ✓, and the page says
/// nothing about what came of it ✓ — the rows that are gone are what the
/// click did ✓.
///
/// The button is not taken twice while the answer of the core is on its way
/// ✓, and not at all while the core is not connected ✓: there is nothing to
/// close then ✓.
fn close_all_button(page: &ConnectionsPageState, running: bool) -> Button {
    let closing = page.closing;
    Button::new("connections-close-all")
        .label("断开全部连接")
        .disabled(closing || !running)
        .on_click(|_, window: &mut Window, cx: &mut gpui_kit::App| {
            if let Some(app) = app_entity(window, cx) {
                app.update(cx, |app, cx| app.close_all_connections(cx));
            }
        })
}

/// The table of the connections.
///
/// The table only draws the rows that are on the screen, so a core with
/// hundreds of connections costs the same as one with ten.
fn table(
    window: &mut Window,
    state: &ConnectionsState,
    tab: usize,
    page: &ConnectionsPageState,
    cx: &mut Context<App>,
) -> Div {
    // The table keeps its own state — the scroll position, the order of the
    // columns and the widths of them — so it is kept in the window and not
    // made anew every frame.
    let table_state = window.use_keyed_state("connections-table", cx, |window, cx| {
        TableState::new(ConnectionsDelegate::new(), window, cx)
            .sortable(true)
            .row_selectable(true)
            .col_selectable(false)
    });
    // The controls of the table: the filter, and the memory of the columns.
    let controls = window.use_keyed_state("connections-controls", cx, |window, cx| {
        TableControls::new(window, cx, table_state.clone(), "connections", &[])
    });

    // The rows are the ones of the tab that is shown: the connections
    // that are open, or the ones that are gone.
    let rows = rows_of(state, tab);

    // The rows come from the core, so the delegate is given the newest ones.
    // The table is not refreshed: the columns do not change, and refreshing
    // them would throw the widths the user dragged out away.
    table_state.update(cx, |table, cx| {
        let delegate = table.delegate_mut();
        // The table is only redrawn when something in it changed.
        let mut changed = delegate.set_connections(rows);
        // Only a connection that is open can be closed, so the menu is not
        // offered for a connection that is gone.
        if delegate.set_closable(tab != CLOSED_CONNECTIONS_TAB) {
            changed = true;
        }
        if changed {
            cx.notify();
        }
    });

    div()
        .flex_1()
        .min_h_0()
        .p_4()
        .flex()
        .flex_col()
        .gap_3()
        // The filter sits above the table with room to breathe, so the two
        // do not read as one block.
        .child(
            div()
                .mb_4()
                .flex()
                .items_center()
                .gap_3()
                .child(controls)
                // The connections that are open are the ones the button acts
                // on ✓, so it only shows on that tab ✓, right next to the
                // filter ✓.
                .when(tab == ACTIVE_CONNECTIONS_TAB, |this| {
                    this.child(close_all_button(page, state.running))
                }),
        )
        // The table takes the room that is left, so its last rows are never
        // covered by the status bar.
        .child(
            div()
                .id(SharedString::from("connections-table-content"))
                .aria_label("内核的连接")
                .flex_1()
                .min_h_0()
                .child(
                    DataTable::new(&table_state)
                        .stripe(true)
                        .bordered(true)
                        .with_size(Size::Small)
                        // The scrollbars are always there ✓, so the columns
                        // that do not fit are seen without scrolling first ✓.
                        .scrollbar_mode(ScrollbarMode::Always)
                        .accessibility_label("内核的连接"),
                ),
        )
}

/// The data of the table of the connections.
///
/// The delegate holds the connections it shows, so the table can sort and
/// filter them without touching the state of the program.
pub struct ConnectionsDelegate {
    /// All the connections the core reported.
    rows: Vec<Connection>,
    /// The rows that are shown, in the order they are shown. They are indexes
    /// into `rows`, so filtering and sorting do not undo each other.
    visible: Vec<usize>,
    /// The columns, their order and widths, the sort and the filter.
    shell: TableShell,
    /// Whether the connection of a row can be closed.
    ///
    /// Only a connection that is open can be closed, so the menu is not
    /// offered for a connection that is gone.
    closable: bool,
}

impl ConnectionsDelegate {
    /// A delegate over no connections.
    pub fn new() -> Self {
        let mut shell = TableShell::new(columns());
        // The newest connection is first, so the time starts out descending.
        shell.sort_by_key("start", ColumnSort::Descending);
        Self {
            rows: Vec::new(),
            visible: Vec::new(),
            shell,
            closable: true,
        }
    }

    /// Puts the given connections in place of the old ones.
    ///
    /// The order of the core is kept: the newest connection is first.
    ///
    /// Returns whether anything changed, so the table is only redrawn when it
    /// has to be.
    pub fn set_connections(&mut self, connections: &[Connection]) -> bool {
        if self.rows == connections {
            return false;
        }
        self.rows = connections.to_vec();
        self.rebuild_rows();
        true
    }

    /// Says whether the connection of a row can be closed.
    ///
    /// Returns whether anything changed, so the table is only redrawn when it
    /// has to be.
    pub fn set_closable(&mut self, closable: bool) -> bool {
        if self.closable == closable {
            return false;
        }
        self.closable = closable;
        true
    }

    /// The text of a cell.
    fn cell_text(&self, row_ix: usize, key: &str) -> String {
        let Some(connection) = self.rows.get(row_ix) else {
            return String::new();
        };
        match key {
            "start" => connection.start.clone(),
            "source" => connection.source.clone(),
            "destination" => connection.destination.clone(),
            "host" => connection.host.clone(),
            "kind" => connection.kind.clone(),
            "chains" => chain_text(connection),
            "rule" => rule_text(connection),
            "traffic" => format!(
                "↑ {} ↓ {}",
                format_bytes(connection.upload),
                format_bytes(connection.download)
            ),
            _ => String::new(),
        }
    }

    /// Whether the connection is kept by the filter.
    fn keeps(&self, connection: &Connection) -> bool {
        if self.shell.keyword().is_empty() {
            return true;
        }
        self.shell.matches(&connection.source)
            || self.shell.matches(&connection.destination)
            || self.shell.matches(&connection.host)
            || self.shell.matches(&connection.kind)
            || self.shell.matches(&chain_text(connection))
            || self.shell.matches(&rule_text(connection))
    }
}

/// The rows of the tab that is shown: the connections that are open, or
/// the ones that are gone.
///
/// A tab that is not there is the first one.
fn rows_of(state: &ConnectionsState, tab: usize) -> &[Connection] {
    match tab {
        ACTIVE_CONNECTIONS_TAB => &state.connections[..],
        CLOSED_CONNECTIONS_TAB => &state.closed[..],
        _ => &state.connections[..],
    }
}

/// The chain of a connection, the way the traffic went through it.
///
/// The core lists the chain from the exit outwards: the first name is the exit
/// the traffic left by, the last one the policy group the rule matched. The
/// table reads it the other way round, so the arrow says which way the traffic
/// went.
fn chain_text(connection: &Connection) -> String {
    connection
        .chains
        .iter()
        .rev()
        .map(String::as_str)
        .collect::<Vec<&str>>()
        .join(" → ")
}

/// The columns of the table of the connections.
fn columns() -> Vec<TableColumn> {
    COLUMNS
        .iter()
        .map(|(key, name, width)| {
            let column = TableColumn::new(key, name, *width);
            match *key {
                // The time stays in sight when the table is scrolled sideways.
                "start" => column.fixed_left(),
                "traffic" => column.right(),
                _ => column,
            }
        })
        .collect()
}

impl ShellDelegate for ConnectionsDelegate {
    fn shell(&self) -> &TableShell {
        &self.shell
    }

    fn shell_mut(&mut self) -> &mut TableShell {
        &mut self.shell
    }

    /// Works out which rows are shown, and in which order.
    ///
    /// The rows are filtered first and sorted after, so the sort is on the
    /// rows the table shows and not on all of them.
    fn rebuild_rows(&mut self) {
        let visible: Vec<usize> = self
            .rows
            .iter()
            .enumerate()
            .filter(|(_, connection)| self.keeps(connection))
            .map(|(ix, _)| ix)
            .collect();
        self.visible = visible;
        self.sort_rows();
    }
}

impl ConnectionsDelegate {
    /// Sorts the rows that are shown.
    fn sort_rows(&mut self) {
        let Some((key, order)) = self.shell.sort() else {
            return;
        };
        let rows = &self.rows;
        match order {
            // The order the core gave the connections in.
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

impl TableDelegate for ConnectionsDelegate {
    fn columns_count(&self, _: &gpui_kit::App) -> usize {
        self.shell.columns_count()
    }

    fn rows_count(&self, _: &gpui_kit::App) -> usize {
        self.visible.len()
    }

    fn column(&self, col_ix: usize, _: &gpui_kit::App) -> gpui_kit::component::table::Column {
        self.shell.column(col_ix)
    }

    /// Sorts the connections by the column that was clicked.
    ///
    /// The newest connection is first by default, so the column of the time
    /// starts out descending.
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
        _: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let Some(&row) = self.visible.get(row_ix) else {
            return div().into_any_element();
        };
        let key = self.shell.key_at(col_ix);
        let id = self.rows[row].id.clone();
        let closable = self.closable;
        // The text is drawn so it can be selected and copied ✓.
        let text = crate::pages::components::data_table::cell_text(
            format!("connection-cell-text-{row_ix}-{col_ix}"),
            self.cell_text(row, key),
            None,
        );
        let cell_id = SharedString::from(format!("connection-cell-{row_ix}-{col_ix}"));
        if !closable {
            // A connection that is gone cannot be closed any more ✓, so there
            // is no menu on it ✓.
            return cell(cell_id, text);
        }
        // The cell stands in the middle of the row ✓.
        cell(
            cell_id,
            div()
                .id(SharedString::from(format!(
                    "connection-cell-menu-{row_ix}-{col_ix}"
                )))
                .child(text)
                // The connection of the row can be closed from here ✓.
                .context_menu(move |menu, _, _| {
                    menu.item(PopupMenuItem::new("断开连接").on_click({
                        let id = id.clone();
                        move |_, window, cx| {
                            if let Some(app) = app_entity(window, cx) {
                                app.update(cx, |app, _| app.close_connection(id.clone()));
                            }
                        }
                    }))
                })
                .into_any_element(),
        )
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

/// The rule the connection matched, with what it matched.
fn rule_text(connection: &Connection) -> String {
    if connection.rule_payload.is_empty() {
        connection.rule.clone()
    } else {
        format!("{} · {}", connection.rule, connection.rule_payload)
    }
}

/// Compares two connections by the given column.
fn compare(rows: &[Connection], key: &str, left: usize, right: usize) -> Ordering {
    let (Some(left), Some(right)) = (rows.get(left), rows.get(right)) else {
        return Ordering::Equal;
    };
    match key {
        "start" => left.start.cmp(&right.start),
        "source" => left.source.cmp(&right.source),
        "destination" => left.destination.cmp(&right.destination),
        "host" => left.host.cmp(&right.host),
        "kind" => left.kind.cmp(&right.kind),
        "chains" => chain_text(left).cmp(&chain_text(right)),
        "rule" => left.rule.cmp(&right.rule),
        "traffic" => left
            .upload
            .cmp(&right.upload)
            .then(left.download.cmp(&right.download)),
        _ => Ordering::Equal,
    }
}

/// A number of bytes as the page shows it.
fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} {}", UNITS[unit])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

#[cfg(test)]
mod tests {
    use super::{compare, ConnectionsDelegate};
    use crate::features::core_stats::connections::Connection;
    use crate::pages::components::data_table::ShellDelegate;
    use gpui_kit::component::table::ColumnSort;
    use std::cmp::Ordering;

    fn connection(start: &str, source: &str, upload: u64) -> Connection {
        Connection {
            id: start.to_string(),
            source: source.to_string(),
            start: start.to_string(),
            upload,
            ..Default::default()
        }
    }

    #[test]
    fn the_table_has_a_column_for_every_key() {
        let delegate = ConnectionsDelegate::new();
        assert_eq!(delegate.shell().columns_count(), super::COLUMNS.len());
    }

    #[test]
    fn the_connections_are_sorted_by_the_given_column() {
        let rows = vec![
            connection("2026-11-10T09:00:00Z", "10.0.0.3", 30),
            connection("2026-11-10T09:00:00Z", "10.0.0.1", 10),
            connection("2026-11-10T09:00:00Z", "10.0.0.2", 20),
        ];
        let mut left = 0;
        let mut right = 1;
        assert_eq!(
            compare(&rows, "source", left, right),
            Ordering::Greater,
            "10.0.0.3 comes after 10.0.0.1"
        );
        left = 1;
        right = 0;
        assert_eq!(compare(&rows, "source", left, right), Ordering::Less);
    }

    #[test]
    fn the_filter_keeps_the_rows_that_hold_the_keyword() {
        let mut delegate = ConnectionsDelegate::new();
        delegate.set_connections(&[
            connection("2026-11-10T09:00:00Z", "10.0.0.1", 10),
            connection("2026-11-10T09:00:01Z", "10.0.0.2", 20),
        ]);
        assert_eq!(delegate.visible.len(), 2);

        delegate.shell_mut().set_keyword("10.0.0.2");
        delegate.rebuild_rows();
        assert_eq!(delegate.visible.len(), 1);
        assert_eq!(delegate.visible.first(), Some(&1));

        delegate.shell_mut().set_keyword("");
        delegate.rebuild_rows();
        assert_eq!(delegate.visible.len(), 2);
    }

    #[test]
    fn the_sort_is_on_the_rows_the_table_shows() {
        let mut delegate = ConnectionsDelegate::new();
        delegate.set_connections(&[
            connection("2026-11-10T09:00:02Z", "10.0.0.3", 30),
            connection("2026-11-10T09:00:01Z", "10.0.0.2", 20),
            connection("2026-11-10T09:00:00Z", "10.0.0.1", 10),
        ]);
        // The newest connection is first to begin with.
        assert_eq!(delegate.visible, vec![0, 1, 2]);

        delegate.shell_mut().set_sort(0, ColumnSort::Ascending);
        delegate.rebuild_rows();
        assert_eq!(delegate.visible, vec![2, 1, 0]);

        // The filter and the sort do not undo each other.
        delegate.shell_mut().set_keyword("10.0.0.1");
        delegate.rebuild_rows();
        assert_eq!(delegate.visible, vec![2]);
    }

    /// The chain is written the way the traffic went: the core lists it from
    /// the exit outwards.
    #[test]
    fn the_chain_is_written_the_way_the_traffic_went() {
        let mut row = connection("2026-11-10T09:00:00Z", "10.0.0.1", 10);
        row.chains = vec![
            "HK 01".to_string(),
            "香港".to_string(),
            "我的策略".to_string(),
        ];
        assert_eq!(super::chain_text(&row), "我的策略 → 香港 → HK 01");
    }

    #[test]
    fn the_bytes_are_shown_with_a_unit() {
        assert_eq!(super::format_bytes(0), "0 B");
        assert_eq!(super::format_bytes(512), "512 B");
        assert_eq!(super::format_bytes(2048), "2.0 KB");
        assert_eq!(super::format_bytes(5 * 1024 * 1024), "5.0 MB");
    }
    /// A connection that is gone cannot be closed any more, so the table is
    /// told that the menu is not offered for it.
    #[test]
    fn the_table_is_told_whether_a_row_can_be_closed() {
        let mut delegate = ConnectionsDelegate::new();
        assert!(delegate.closable, "the rows are open to begin with");
        assert!(!delegate.set_closable(true), "nothing changed");
        assert!(delegate.set_closable(false), "the menu is gone");
        assert!(!delegate.closable);
    }

    #[test]
    fn the_table_is_told_to_redraw_only_when_the_connections_changed() {
        let mut delegate = ConnectionsDelegate::new();
        let rows = vec![connection("2026-11-10T09:00:00Z", "10.0.0.1", 10)];
        assert!(delegate.set_connections(&rows), "the rows are new");
        assert!(!delegate.set_connections(&rows), "nothing changed");
        let other = vec![connection("2026-11-10T09:00:01Z", "10.0.0.2", 20)];
        assert!(delegate.set_connections(&other), "the rows changed");
    }
}
