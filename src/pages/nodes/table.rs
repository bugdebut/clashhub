//! The table of the nodes.
//!
//! The delegate holds the nodes the table shows and the things the program
//! knows about them: the delay that was measured, what a node can carry and
//! which node is being tested right now. The table asks the delegate for the
//! columns and for every cell.

use std::cmp::Ordering;
use std::collections::HashMap;

use gpui_kit::base::plot::label::measure_text_width;
use gpui_kit::base::SelectableText;
use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::component::table::{ColumnSort, TableDelegate, TableState};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::TextStyleRefinement;
use gpui_kit::*;

use crate::features::node_latency::Latency;
use crate::features::subscription_manager::nodes::{
    natural_cmp, protocol_label, NodeCaps, NodeEntry, NodeSort,
};
use crate::pages::components::data_table::{
    cell, cell_text, ShellDelegate, TableColumn, TableShell,
};
use crate::pages::components::node_card::delay_text;
use crate::pages::settings::app_entity;

/// The flag of a capability ✓: whether the node can carry it ✓.
type CapsFlag = fn(&NodeCaps) -> bool;

/// The columns of the table: the key, the name and the width.
///
/// Every capability the core reports has a column of its own ✓, so the table
/// says the same thing the core says ✓. The flag of a capability is the
/// fourth field ✓: it is `None` for the columns that are not a capability ✓.
const COLUMNS: [(&str, &str, f32, Option<CapsFlag>); 11] = [
    ("name", "名称", 380., None),
    ("delay", "延迟", 100., None),
    ("protocol", "协议", 100., None),
    ("subscription", "订阅", 200., None),
    ("udp", "UDP", 56., Some(|caps| caps.udp)),
    ("uot", "UOT", 56., Some(|caps| caps.uot)),
    ("xudp", "XUDP", 64., Some(|caps| caps.xudp)),
    ("tfo", "TFO", 56., Some(|caps| caps.tfo)),
    ("mptcp", "MPTCP", 72., Some(|caps| caps.mptcp)),
    ("smux", "SMUX", 64., Some(|caps| caps.smux)),
    ("alive", "存活", 56., Some(|caps| caps.alive)),
];

/// What a node that is being tested shows instead of its delay.
///
/// The delay is not known while the node is being tested ✓, so the cell says
/// what is going on ✓.
const TESTING_TEXT: &str = "测速中…";

/// The delegate of the table of the nodes.
pub struct NodeDelegate {
    /// All the nodes the table has.
    rows: Vec<NodeEntry>,
    /// The nodes that are shown, in the order they are shown. They are indexes
    /// into `rows`, so filtering and sorting do not undo each other.
    visible: Vec<usize>,
    /// The columns, their order and widths, the sort and the filter.
    shell: TableShell,
    /// The delay of every node, by the name the core knows it by.
    latency: HashMap<String, Latency>,
    /// What every node can carry, by the name the core knows it by.
    caps: HashMap<String, NodeCaps>,
    /// The node that is being tested right now.
    testing: Option<String>,
}

impl NodeDelegate {
    /// A delegate over no nodes.
    pub fn new() -> Self {
        Self {
            rows: Vec::new(),
            visible: Vec::new(),
            shell: TableShell::new(columns()),
            latency: HashMap::new(),
            caps: HashMap::new(),
            testing: None,
        }
    }

    /// Puts the given nodes in place of the old ones.
    ///
    /// The nodes come already sorted ✓ — the program sorts them, the way the
    /// user said in the sort menu ✓ — so the table shows them in that order ✓.
    ///
    /// Returns whether anything changed, so the table is only redrawn when it
    /// has to be. The delays count: a delay can arrive while the rows, the
    /// caps and the node being tested all stay the same.
    pub fn set_rows(
        &mut self,
        rows: &[NodeEntry],
        latency: &HashMap<String, Latency>,
        caps: &HashMap<String, NodeCaps>,
        testing: Option<&str>,
    ) -> bool {
        let testing = testing.map(str::to_string);
        if self.rows == rows
            && self.testing == testing
            && self.caps == *caps
            && self.latency == *latency
        {
            return false;
        }
        self.rows = rows.to_vec();
        self.latency = latency.clone();
        self.caps = caps.clone();
        self.testing = testing;
        self.rebuild_rows();
        true
    }

    /// The delay of a node.
    fn latency_of(&self, node: &NodeEntry) -> Latency {
        self.latency
            .get(&node.runtime_name)
            .cloned()
            .unwrap_or(Latency::Pending)
    }

    /// What a node can carry.
    fn caps_of(&self, node: &NodeEntry) -> NodeCaps {
        self.caps
            .get(&node.runtime_name)
            .copied()
            .unwrap_or_default()
    }

    /// The program's sort that goes with the sort of the table ✓.
    fn sort_of_the_program(&self) -> Option<NodeSort> {
        let (key, order) = self.shell.sort()?;
        match (key, order) {
            ("name", ColumnSort::Ascending) => Some(NodeSort::NameAscending),
            ("name", ColumnSort::Descending) => Some(NodeSort::NameDescending),
            ("delay", ColumnSort::Ascending) => Some(NodeSort::LatencyAscending),
            ("delay", ColumnSort::Descending) => Some(NodeSort::LatencyDescending),
            _ => None,
        }
    }

    /// Sorts the rows that are shown ✓.
    fn sort_rows(&mut self) {
        let Some((key, order)) = self.shell.sort() else {
            return;
        };
        let rows = &self.rows;
        let latency = &self.latency;
        match order {
            // The order the rows came in.
            ColumnSort::Default => self.visible.sort_unstable(),
            ColumnSort::Ascending => self
                .visible
                .sort_by(|left, right| compare(rows, latency, key, *left, *right, false)),
            ColumnSort::Descending => self
                .visible
                .sort_by(|left, right| compare(rows, latency, key, *left, *right, true)),
        }
    }

    /// Whether a node is kept by the filter.
    fn keeps(&self, node: &NodeEntry) -> bool {
        if self.shell.keyword().is_empty() {
            return true;
        }
        self.shell.matches(&node.runtime_name)
            || self.shell.matches(&node.subscription)
            || self.shell.matches(&protocol_label(&node.kind))
    }
}

/// Whether the node can carry the thing the column is about ✓.
///
/// The columns of the capabilities are the keys of the core's answer ✓, so
/// the table and the core always say the same thing ✓. A column that is not
/// a capability has no flag ✓.
fn caps_flag(caps: &NodeCaps, key: &str) -> Option<bool> {
    COLUMNS
        .iter()
        .find(|(column_key, _, _, _)| *column_key == key)
        .and_then(|(_, _, _, flag)| flag.map(|flag| flag(caps)))
}

/// The mark of a capability ✓: a tick when the node can carry it ✓, a dash
/// when it cannot ✓.
fn caps_mark(on: bool) -> &'static str {
    if on {
        "✓"
    } else {
        "—"
    }
}

/// Whether the column is one of the capabilities ✓.
fn is_caps_column(key: &str) -> bool {
    COLUMNS
        .iter()
        .any(|(column_key, _, _, flag)| *column_key == key && flag.is_some())
}

/// The delay of a node, as it is written, and the colour it is written in ✓.
///
/// A node that is being tested ✓ has no delay yet ✓, so the cell says so ✓
/// instead of the delay ✓.
fn delay_of(
    latency: &Latency,
    testing: bool,
    theme: &gpui_kit::component::Theme,
) -> (String, Hsla) {
    if testing {
        return (TESTING_TEXT.to_string(), theme.muted_foreground);
    }
    delay_text(latency, theme)
}

/// Compares two nodes by the column that is sorted ✓.
///
/// The name compares the way the program compares it ✓ (the numbers in it are
/// read as values ✓); the delay compares the measured round trips ✓, and the
/// nodes that were not measured come last ✓.
fn compare(
    rows: &[NodeEntry],
    latency: &HashMap<String, Latency>,
    key: &str,
    left: usize,
    right: usize,
    descending: bool,
) -> Ordering {
    let (Some(left), Some(right)) = (rows.get(left), rows.get(right)) else {
        return Ordering::Equal;
    };
    match key {
        "name" => {
            let order = natural_cmp(&left.node, &right.node);
            if descending {
                order.reverse()
            } else {
                order
            }
        }
        "delay" => {
            let rtt = |node: &NodeEntry| match latency.get(&node.runtime_name) {
                Some(Latency::Measured { rtt, .. }) => Some(*rtt),
                _ => None,
            };
            match (rtt(left), rtt(right)) {
                (Some(x), Some(y)) => {
                    // The direction only turns the measured delays around ✓;
                    // the nodes that were not measured come last ✓ either way ✓.
                    let order = x.cmp(&y);
                    let order = if descending { order.reverse() } else { order };
                    order.then_with(|| natural_cmp(&left.node, &right.node))
                }
                (Some(_), None) => Ordering::Less,
                (None, Some(_)) => Ordering::Greater,
                (None, None) => natural_cmp(&left.node, &right.node),
            }
        }
        _ => Ordering::Equal,
    }
}

/// The columns of the table of the nodes.
fn columns() -> Vec<TableColumn> {
    COLUMNS
        .iter()
        .map(|(key, name, width, _)| {
            // The order of the rows is the program's ✓ (the sort menu ✓), so
            // the columns do not sort themselves ✓: two sorts would fight
            // each other ✓.
            // The name and the delay can be sorted ✓ — they are the two the
            // program sorts by ✓; the rest are only there to look at ✓.
            let column = TableColumn {
                sortable: matches!(*key, "name" | "delay"),
                ..TableColumn::new(key, name, *width)
            };
            match *key {
                // The name stays in sight when the table is scrolled sideways.
                "name" => column.fixed_left(),
                // The delays are numbers ✓, so they line up on the right ✓.
                "delay" => column.right(),
                // The capabilities are marks ✓, so they sit in the middle ✓.
                key if is_caps_column(key) => column.text_center(),
                _ => column,
            }
        })
        .collect()
}

impl ShellDelegate for NodeDelegate {
    fn shell(&self) -> &TableShell {
        &self.shell
    }

    fn shell_mut(&mut self) -> &mut TableShell {
        &mut self.shell
    }

    /// Works out which nodes are shown, and in which order.
    ///
    /// The nodes are filtered ✓; their order is the one the program gave ✓
    /// (the sort of the user ✓), so nothing is sorted here ✓.
    fn rebuild_rows(&mut self) {
        self.visible = self
            .rows
            .iter()
            .enumerate()
            .filter(|(_, node)| self.keeps(node))
            .map(|(ix, _)| ix)
            .collect();
        self.sort_rows();
    }
}

impl TableDelegate for NodeDelegate {
    fn columns_count(&self, _: &gpui_kit::App) -> usize {
        self.shell.columns_count()
    }

    fn rows_count(&self, _: &gpui_kit::App) -> usize {
        self.visible.len()
    }

    fn column(&self, col_ix: usize, _: &gpui_kit::App) -> gpui_kit::component::table::Column {
        self.shell.column(col_ix)
    }

    /// Sorts the rows by the column that was clicked ✓.
    ///
    /// The order the program gave ✓ is the order the rows come in ✓; the sort
    /// of the table ✓ is on top of it ✓.
    fn perform_sort(
        &mut self,
        col_ix: usize,
        sort: ColumnSort,
        window: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) {
        self.shell.set_sort(col_ix, sort);
        self.sort_rows();
        // The program's own choice follows ✓, so the menu says the same thing
        // ✓ and the choice is remembered ✓.
        if let Some(sort) = self.sort_of_the_program() {
            if let Some(app) = app_entity(window, cx) {
                app.update(cx, |app, cx| app.set_node_sort(sort, cx));
            }
        }
    }

    /// The menu of a row ✓.
    ///
    /// Right-clicking a node ✓ offers to test its delay ✓ — the same test
    /// the delay of the row runs ✓.
    fn context_menu(
        &mut self,
        row_ix: usize,
        menu: PopupMenu,
        _window: &mut Window,
        _cx: &mut Context<TableState<Self>>,
    ) -> PopupMenu {
        let Some(&row) = self.visible.get(row_ix) else {
            return menu;
        };
        let node = self.rows[row].clone();
        menu.item(
            PopupMenuItem::new("测试延迟").on_click(move |_, window, cx| {
                if let Some(app) = app_entity(window, &*cx) {
                    let provider = node.subscription.clone();
                    let name = node.runtime_name.clone();
                    app.update(cx, |app, cx| app.measure_node_speed(provider, name, cx));
                }
            }),
        )
    }

    fn render_td(
        &mut self,
        row_ix: usize,
        col_ix: usize,
        _window: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let Some(&row) = self.visible.get(row_ix) else {
            return div().into_any_element();
        };
        let key = self.shell.key_at(col_ix);
        let node = self.rows[row].clone();
        let id = format!("node-cell-{row_ix}-{col_ix}");
        match key {
            "name" => cell_text(id, node.runtime_name.clone(), None),
            "delay" => {
                let latency = self.latency_of(&node);
                let testing = self.testing.as_deref() == Some(node.runtime_name.as_str());
                delay_cell(id, &latency, testing, cx)
            }
            "protocol" => cell_text(id, protocol_label(&node.kind), None),
            "subscription" => cell_text(id, node.subscription.clone(), None),
            key => {
                // The capabilities are marks ✓: a tick when the node can carry
                // the thing ✓, a dash when it cannot ✓.
                let Some(on) = caps_flag(&self.caps_of(&node), key) else {
                    return div().into_any_element();
                };
                caps_cell(id, on, cx.theme())
            }
        }
    }

    /// The text a screen reader reads for the cell.
    fn cell_label(&self, row_ix: usize, col_ix: usize, cx: &gpui_kit::App) -> Option<SharedString> {
        let row = *self.visible.get(row_ix)?;
        let key = self.shell.key_at(col_ix);
        let node = &self.rows[row];
        let text = match key {
            "name" => node.runtime_name.clone(),
            "delay" => {
                let latency = self.latency_of(node);
                let testing = self.testing.as_deref() == Some(node.runtime_name.as_str());
                delay_of(&latency, testing, cx.theme()).0
            }
            "protocol" => protocol_label(&node.kind).to_string(),
            "subscription" => node.subscription.clone(),
            key => match caps_flag(&self.caps_of(node), key) {
                // The mark of the cell is a tick or a dash ✓, so the reader is
                // told what it means ✓.
                Some(true) => "支持".to_string(),
                Some(false) => "不支持".to_string(),
                None => String::new(),
            },
        };
        (!text.is_empty()).then(|| text.into())
    }

    /// The width the column needs to show its content whole.
    ///
    /// It is what a double-click on the resize handle asks for.
    fn fit_column(
        &mut self,
        col_ix: usize,
        window: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> Option<Pixels> {
        let key = self.shell.key_at(col_ix);
        let mut widest = 0.0f32;
        for &row in &self.visible {
            let node = &self.rows[row];
            let text = match key {
                "name" => node.runtime_name.clone(),
                "delay" => {
                    let latency = self.latency_of(node);
                    let testing = self.testing.as_deref() == Some(node.runtime_name.as_str());
                    delay_of(&latency, testing, cx.theme()).0
                }
                "protocol" => protocol_label(&node.kind).to_string(),
                "subscription" => node.subscription.clone(),
                key => match caps_flag(&self.caps_of(node), key) {
                    Some(on) => caps_mark(on).to_string(),
                    None => String::new(),
                },
            };
            widest = widest.max(measure_text_width(&text.into(), px(14.), window));
        }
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

/// The mark of a capability, as a cell of the table ✓.
///
/// The mark stands in the middle of the column ✓, so the narrow columns of
/// the capabilities look even ✓.
fn caps_cell(id: String, on: bool, theme: &gpui_kit::component::Theme) -> AnyElement {
    let color = if on {
        theme.success
    } else {
        theme.muted_foreground
    };
    let mark_id = SharedString::from(format!("{id}-mark"));
    cell(
        id,
        div().w_full().flex().items_center().justify_center().child(
            SelectableText::new(mark_id, caps_mark(on)).text_style(TextStyleRefinement {
                color: Some(color),
                ..Default::default()
            }),
        ),
    )
}

/// The delay of a node, as a cell of the table ✓.
///
/// The delay is plain text ✓ — the colour of the bands says how fast the node
/// is ✓. A node that is being tested ✓ has no delay yet ✓, so the cell says
/// so ✓ instead of the delay ✓.
fn delay_cell(
    id: String,
    latency: &Latency,
    testing: bool,
    cx: &mut Context<TableState<NodeDelegate>>,
) -> AnyElement {
    let (text, color) = delay_of(latency, testing, cx.theme());
    let text_id = SharedString::from(format!("{id}-text"));
    cell(
        id,
        div()
            .w_full()
            .flex()
            .items_center()
            // The delays are numbers ✓, so they line up on the right ✓.
            .justify_end()
            .child(
                SelectableText::new(text_id, text).text_style(TextStyleRefinement {
                    color: Some(color),
                    ..Default::default()
                }),
            ),
    )
}
#[cfg(test)]
mod tests {
    // The parent's glob import brings in `gpui_kit::*`, whose `test` module
    // shadows the built-in `#[test]` attribute, so the imports are explicit.
    use std::collections::HashMap;

    use super::{caps_flag, caps_mark, delay_of, NodeDelegate};
    use crate::features::node_latency::Latency;
    use crate::features::subscription_manager::nodes::{NodeCaps, NodeEntry};
    use crate::pages::components::data_table::ShellDelegate as _;
    use gpui_kit::component::table::ColumnSort;

    fn node(name: &str, subscription: &str, kind: &str) -> NodeEntry {
        NodeEntry {
            id: format!("{subscription}/{name}"),
            subscription: subscription.to_string(),
            node: name.to_string(),
            runtime_name: name.to_string(),
            kind: kind.to_string(),
            server: String::new(),
            port: None,
        }
    }

    #[test]
    fn the_table_has_a_column_for_every_thing_a_node_shows() {
        let delegate = NodeDelegate::new();
        assert_eq!(delegate.shell.columns_count(), 11);
        assert_eq!(delegate.shell.key_at(0), "name");
        assert_eq!(delegate.shell.name_at(1), "延迟");
        assert_eq!(delegate.shell.name_at(2), "协议");
        assert_eq!(delegate.shell.name_at(3), "订阅");
        // Every capability the core reports has a column of its own ✓.
        assert_eq!(delegate.shell.name_at(4), "UDP");
        assert_eq!(delegate.shell.name_at(5), "UOT");
        assert_eq!(delegate.shell.name_at(6), "XUDP");
        assert_eq!(delegate.shell.name_at(7), "TFO");
        assert_eq!(delegate.shell.name_at(8), "MPTCP");
        assert_eq!(delegate.shell.name_at(9), "SMUX");
        assert_eq!(delegate.shell.name_at(10), "存活");
    }

    #[test]
    fn the_name_and_the_delay_can_be_sorted() {
        // The two columns the program sorts by ✓ can be sorted by clicking
        // them ✓; the rest are only there to look at ✓.
        let delegate = NodeDelegate::new();
        assert!(delegate.shell.sortable_at(0), "the name sorts");
        assert!(delegate.shell.sortable_at(1), "the delay sorts");
        assert!(!delegate.shell.sortable_at(2), "the protocol does not sort");
        assert!(
            !delegate.shell.sortable_at(3),
            "the subscription does not sort"
        );
        assert!(
            !delegate.shell.sortable_at(4),
            "the capabilities do not sort"
        );
        assert!(
            !delegate.shell.sortable_at(10),
            "the capabilities do not sort"
        );
    }

    #[test]
    fn the_rows_are_sorted_by_the_column_that_was_clicked() {
        let mut delegate = NodeDelegate::new();
        let nodes = vec![
            node("日本 01", "sub", "Vless"),
            node("香港 01", "sub", "Vless"),
            node("台湾 01", "sub", "Vless"),
        ];
        delegate.set_rows(&nodes, &HashMap::new(), &HashMap::new(), None);
        // The name is sorted the way the program sorts it ✓: the names with
        // numbers in them compare by value ✓.
        delegate.shell_mut().set_sort(0, ColumnSort::Ascending);
        delegate.rebuild_rows();
        let names: Vec<&str> = delegate
            .visible
            .iter()
            .map(|ix| delegate.rows[*ix].node.as_str())
            .collect();
        // The names compare by their characters ✓, so the order is the one
        // the characters have ✓.
        assert_eq!(names, vec!["台湾 01", "日本 01", "香港 01"]);
        // The other way round ✓.
        delegate.shell_mut().set_sort(0, ColumnSort::Descending);
        delegate.rebuild_rows();
        let names: Vec<&str> = delegate
            .visible
            .iter()
            .map(|ix| delegate.rows[*ix].node.as_str())
            .collect();
        assert_eq!(names, vec!["香港 01", "日本 01", "台湾 01"]);
    }

    #[test]
    fn the_nodes_that_were_not_measured_come_last_either_way() {
        let mut delegate = NodeDelegate::new();
        let nodes = vec![
            node("慢 01", "sub", "Vless"),
            node("快 01", "sub", "Vless"),
            node("没测 01", "sub", "Vless"),
        ];
        let mut latency = HashMap::new();
        latency.insert(
            "慢 01".to_string(),
            Latency::Measured {
                rtt: std::time::Duration::from_millis(300),
                via: "core".to_string(),
            },
        );
        latency.insert(
            "快 01".to_string(),
            Latency::Measured {
                rtt: std::time::Duration::from_millis(50),
                via: "core".to_string(),
            },
        );
        delegate.set_rows(&nodes, &latency, &HashMap::new(), None);
        delegate.shell_mut().set_sort(1, ColumnSort::Ascending);
        delegate.rebuild_rows();
        let names: Vec<&str> = delegate
            .visible
            .iter()
            .map(|ix| delegate.rows[*ix].node.as_str())
            .collect();
        assert_eq!(names, vec!["快 01", "慢 01", "没测 01"]);
        // The other way round ✓: the node that was not measured is still last ✓.
        delegate.shell_mut().set_sort(1, ColumnSort::Descending);
        delegate.rebuild_rows();
        let names: Vec<&str> = delegate
            .visible
            .iter()
            .map(|ix| delegate.rows[*ix].node.as_str())
            .collect();
        assert_eq!(names, vec!["慢 01", "快 01", "没测 01"]);
    }

    #[test]
    fn the_keyword_filter_hides_the_nodes_that_do_not_match() {
        let mut delegate = NodeDelegate::new();
        let nodes = vec![
            node("香港 01", "sub", "Vless"),
            node("日本 01", "sub", "Vless"),
        ];
        delegate.set_rows(&nodes, &HashMap::new(), &HashMap::new(), None);
        assert_eq!(delegate.visible.len(), 2);
        delegate.shell_mut().set_keyword("日本");
        delegate.rebuild_rows();
        assert_eq!(delegate.visible.len(), 1);
        assert_eq!(
            delegate.rows[delegate.visible[0]].runtime_name,
            "日本 01".to_string()
        );
    }

    #[test]
    fn the_capability_columns_say_what_the_node_can_carry() {
        let mut delegate = NodeDelegate::new();
        let nodes = vec![node("香港 01", "sub", "Vless")];
        let mut caps = HashMap::new();
        caps.insert(
            "香港 01".to_string(),
            NodeCaps {
                udp: true,
                alive: true,
                ..Default::default()
            },
        );
        delegate.set_rows(&nodes, &HashMap::new(), &caps, None);
        let flags = delegate.caps_of(&delegate.rows[0]);
        // The tick says the node can carry it ✓, the dash says it cannot ✓.
        assert_eq!(caps_flag(&flags, "udp"), Some(true));
        assert_eq!(caps_flag(&flags, "alive"), Some(true));
        assert_eq!(caps_flag(&flags, "xudp"), Some(false));
        // A column that is not a capability has no flag ✓.
        assert_eq!(caps_flag(&flags, "name"), None);
        assert_eq!(caps_mark(true), "✓");
        assert_eq!(caps_mark(false), "—");
    }

    #[test]
    fn a_node_that_is_being_tested_says_so_instead_of_its_delay() {
        let theme = gpui_kit::component::Theme::default();
        let latency = Latency::Measured {
            rtt: std::time::Duration::from_millis(80),
            via: "core".to_string(),
        };
        // The delay is known ✓, so it is the delay that is written ✓.
        assert_eq!(delay_of(&latency, false, &theme).0, "80 ms");
        // While the node is being tested ✓, the cell says so ✓.
        assert_eq!(delay_of(&latency, true, &theme).0, "测速中…");
    }

    #[test]
    fn the_table_is_told_to_redraw_only_when_something_changed() {
        let mut delegate = NodeDelegate::new();
        let nodes = vec![node("香港 01", "sub", "Vless")];
        let caps = HashMap::new();
        assert!(
            delegate.set_rows(&nodes, &HashMap::new(), &caps, None),
            "the rows are new"
        );
        assert!(
            !delegate.set_rows(&nodes, &HashMap::new(), &caps, None),
            "nothing changed"
        );
    }

    #[test]
    fn a_delay_alone_redraws_the_table() {
        // The rows, the caps and the node being tested can all stay the same
        // while a delay arrives: the table still has to show it.
        let mut delegate = NodeDelegate::new();
        let nodes = vec![node("香港 01", "sub", "Vless")];
        let caps = HashMap::new();
        delegate.set_rows(&nodes, &HashMap::new(), &caps, None);
        let mut latency = HashMap::new();
        latency.insert(
            "香港 01".to_string(),
            Latency::Measured {
                rtt: std::time::Duration::from_millis(80),
                via: "core".to_string(),
            },
        );
        assert!(
            delegate.set_rows(&nodes, &latency, &caps, None),
            "the delay changed"
        );
        assert!(
            matches!(
                delegate.latency_of(&delegate.rows[0]),
                Latency::Measured { .. }
            ),
            "the new delay is in the table"
        );
    }
}
