//! The connections of the core, as the core reports them.
//!
//! The core pushes a snapshot of its active connections over the WebSocket
//! interface `/connections`, every second. The page shows them in a table, the
//! newest first.

use gpui_kit::base::StyledExt as _;
use gpui_kit::component::table::{Column, ColumnSort, DataTable, TableDelegate, TableState};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, Size};
use gpui_kit::*;

use crate::app::App;
use crate::features::core_stats::connections::Connection;
use crate::features::core_stats::{ConnectionsReader, ConnectionsState};

/// The keys of the columns, in the order they are drawn.
const COLUMNS: [&str; 8] = [
    "start",
    "source",
    "destination",
    "host",
    "kind",
    "chains",
    "rule",
    "traffic",
];

/// Page ID: page.connections
pub fn render(window: &mut Window, cx: &mut Context<App>) -> Div {
    // The state of the core is taken out of the global, so the context can be
    // used again while the table is drawn.
    let state = cx.default_global::<ConnectionsReader>().state.clone();

    div()
        .size_full()
        .flex()
        .flex_col()
        .child(page_header(&state, cx))
        .child(table(window, &state, cx))
}

/// The head of the page: what the page is and how the core is doing.
fn page_header(state: &ConnectionsState, cx: &mut Context<App>) -> Div {
    let status = match (&state.error, state.running) {
        (Some(reason), _) => format!("已断开：{reason}"),
        (None, true) => "通过内核的 WebSocket 接口读取".to_string(),
        (None, false) => "还没有连上内核".to_string(),
    };
    let totals = format!(
        "共 {} 条连接 · 上行 {} · 下行 {} · 内核内存 {}",
        state.connections.len(),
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
                .child("内核当前的活动连接；默认按建立时间倒序，最新的在最上面。"),
        )
        .child(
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
        )
}

/// The table of the connections.
///
/// The table only draws the rows that are on the screen, so a core with
/// hundreds of connections costs the same as one with ten.
fn table(window: &mut Window, state: &ConnectionsState, cx: &mut Context<App>) -> Div {
    // The table keeps its own state — the scroll position and the order of the
    // columns — so it is kept in the window and not made anew every frame.
    let table_state = window.use_keyed_state("connections-table", cx, |window, cx| {
        TableState::new(ConnectionsDelegate::new(), window, cx)
            .sortable(true)
            .row_selectable(true)
            .col_selectable(false)
    });

    // The rows come from the core, so the delegate is given the newest ones.
    table_state.update(cx, |table, cx| {
        table
            .delegate_mut()
            .set_connections(state.connections.clone());
        table.refresh(cx);
    });

    div().flex_1().min_h_0().p_4().child(
        DataTable::new(&table_state)
            .stripe(true)
            .bordered(true)
            .with_size(Size::Small)
            .accessibility_label("内核的连接"),
    )
}

/// The data of the table of the connections.
///
/// The delegate holds the connections it shows, so the table can sort them
/// without touching the state of the program.
pub struct ConnectionsDelegate {
    /// The connections, in the order they are shown.
    connections: Vec<Connection>,
    /// The columns of the table.
    columns: Vec<Column>,
}

impl ConnectionsDelegate {
    /// A delegate over the given connections.
    pub fn new() -> Self {
        Self {
            connections: Vec::new(),
            columns: columns(),
        }
    }

    /// Puts the given connections in place of the old ones.
    ///
    /// The order of the core is kept: the newest connection is first.
    pub fn set_connections(&mut self, connections: Vec<Connection>) {
        if self.connections == connections {
            return;
        }
        self.connections = connections;
    }
}

/// The columns of the table of the connections.
fn columns() -> Vec<Column> {
    vec![
        Column::new("start", "建立时间")
            .width(px(160.))
            .fixed_left()
            .descending(),
        Column::new("source", "来源").width(px(180.)),
        Column::new("destination", "目标").width(px(200.)),
        Column::new("host", "域名").width(px(200.)),
        Column::new("kind", "协议").width(px(90.)),
        Column::new("chains", "链路").width(px(200.)),
        Column::new("rule", "规则").width(px(200.)),
        Column::new("traffic", "流量").width(px(160.)).text_right(),
    ]
}

impl TableDelegate for ConnectionsDelegate {
    fn columns_count(&self, _: &gpui_kit::App) -> usize {
        self.columns.len()
    }

    fn rows_count(&self, _: &gpui_kit::App) -> usize {
        self.connections.len()
    }

    fn column(&self, col_ix: usize, _: &gpui_kit::App) -> Column {
        self.columns[col_ix].clone()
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
        let key = COLUMNS.get(col_ix).copied().unwrap_or_default();
        match sort {
            ColumnSort::Default => {
                self.connections
                    .sort_by(|left, right| right.start.cmp(&left.start));
            }
            ColumnSort::Ascending => sort_by(&mut self.connections, key, true),
            ColumnSort::Descending => sort_by(&mut self.connections, key, false),
        }
    }

    fn render_td(
        &mut self,
        row_ix: usize,
        col_ix: usize,
        _: &mut Window,
        _: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let Some(connection) = self.connections.get(row_ix) else {
            return div().into_any_element();
        };
        let key = COLUMNS.get(col_ix).copied().unwrap_or_default();
        match key {
            "start" => connection.start.clone(),
            "source" => connection.source.clone(),
            "destination" => connection.destination.clone(),
            "host" => connection.host.clone(),
            "kind" => connection.kind.clone(),
            "chains" => connection.chains.join(" → "),
            "rule" => rule_text(connection),
            "traffic" => format!(
                "↑ {} ↓ {}",
                format_bytes(connection.upload),
                format_bytes(connection.download)
            ),
            _ => String::new(),
        }
        .into_any_element()
    }

    /// The text a screen reader reads for the cell.
    fn cell_label(&self, row_ix: usize, col_ix: usize, _: &gpui_kit::App) -> Option<SharedString> {
        let connection = self.connections.get(row_ix)?;
        let key = COLUMNS.get(col_ix).copied().unwrap_or_default();
        let text = match key {
            "start" => connection.start.clone(),
            "source" => connection.source.clone(),
            "destination" => connection.destination.clone(),
            "host" => connection.host.clone(),
            "kind" => connection.kind.clone(),
            "chains" => connection.chains.join(" → "),
            "rule" => rule_text(connection),
            "traffic" => format!(
                "上传 {}，下载 {}",
                format_bytes(connection.upload),
                format_bytes(connection.download)
            ),
            _ => String::new(),
        };
        (!text.is_empty()).then(|| text.into())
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

/// Sorts the connections by the given column.
fn sort_by(connections: &mut [Connection], key: &str, ascending: bool) {
    match key {
        "start" => connections.sort_by(|left, right| left.start.cmp(&right.start)),
        "source" => connections.sort_by(|left, right| left.source.cmp(&right.source)),
        "destination" => {
            connections.sort_by(|left, right| left.destination.cmp(&right.destination))
        }
        "host" => connections.sort_by(|left, right| left.host.cmp(&right.host)),
        "kind" => connections.sort_by(|left, right| left.kind.cmp(&right.kind)),
        "chains" => connections.sort_by_key(|connection| connection.chains.join(" ")),
        "rule" => connections.sort_by(|left, right| left.rule.cmp(&right.rule)),
        "traffic" => connections.sort_by(|left, right| {
            left.upload
                .cmp(&right.upload)
                .then(left.download.cmp(&right.download))
        }),
        _ => return,
    }
    if !ascending {
        connections.reverse();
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
    use super::{format_bytes, sort_by, ConnectionsDelegate};
    use crate::features::core_stats::connections::Connection;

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
        assert_eq!(delegate.columns.len(), super::COLUMNS.len());
    }

    #[test]
    fn the_connections_are_sorted_by_the_given_column() {
        let mut connections = vec![
            connection("2026-11-10T09:00:00Z", "10.0.0.3", 30),
            connection("2026-11-10T09:00:00Z", "10.0.0.1", 10),
            connection("2026-11-10T09:00:00Z", "10.0.0.2", 20),
        ];
        sort_by(&mut connections, "source", true);
        let sources: Vec<&str> = connections
            .iter()
            .map(|connection| connection.source.as_str())
            .collect();
        assert_eq!(sources, vec!["10.0.0.1", "10.0.0.2", "10.0.0.3"]);

        sort_by(&mut connections, "source", false);
        let sources: Vec<&str> = connections
            .iter()
            .map(|connection| connection.source.as_str())
            .collect();
        assert_eq!(sources, vec!["10.0.0.3", "10.0.0.2", "10.0.0.1"]);
    }

    #[test]
    fn the_bytes_are_shown_with_a_unit() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(2048), "2.0 KB");
        assert_eq!(format_bytes(5 * 1024 * 1024), "5.0 MB");
    }
}
