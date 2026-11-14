//! The exit check: which address the sites see.
//!
//! The table shows, for every site, the address it saw. The summary above the
//! table says how many sites answered and how many different addresses there
//! were: more than one means the rules of the core split the traffic.

use std::cmp::Ordering;

use gpui_kit::assets::IconName;
use gpui_kit::base::plot::label::measure_text_width;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::table::{ColumnSort, DataTable, TableDelegate, TableState};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, Sizable as _, Size};
use gpui_kit::*;

use crate::app::App;
use crate::features::exit_check::{self, Probe, Status};
use crate::pages::components::data_table::{ShellDelegate, TableColumn, TableControls, TableShell};
use crate::pages::settings::app_entity;

/// The columns of the table: the key, the name and the width the column
/// starts at.
const COLUMNS: [(&str, &str, f32); 5] = [
    ("name", "目标", 170.),
    ("category", "分类", 100.),
    ("ip", "出口地址", 170.),
    ("elapsed", "耗时", 90.),
    ("outcome", "结果", 220.),
];

/// The exit check, as the page shows it.
pub fn render(window: &mut Window, cx: &mut Context<App>) -> impl IntoElement {
    let state = cx.default_global::<exit_check::ExitCheckState>();
    let report = state.report.clone();
    let running = state.running;
    let error = state.error.clone();
    let through_core = state.through_core;

    div().flex_1().min_h_0().flex().flex_col().child(
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .overflow_y_scrollbar()
            .child(summary_card(&report, through_core, error, cx))
            .child(toolbar(running))
            .child(table(
                window,
                report
                    .as_ref()
                    .map(|report| report.probes.clone())
                    .unwrap_or_default(),
                cx,
            )),
    )
}

/// The summary: how many sites answered, and how many addresses there were.
fn summary_card(
    report: &Option<exit_check::Report>,
    through_core: bool,
    error: Option<String>,
    cx: &mut Context<App>,
) -> Div {
    let mut card = div().flex().flex_col().gap_2();
    if let Some(error) = error {
        card = card.child(
            div()
                .text_sm()
                .text_color(cx.theme().danger_foreground)
                .child(error),
        );
    }
    let Some(report) = report else {
        return card
            .rounded_lg()
            .border_1()
            .border_color(cx.theme().border)
            .p_3()
            .child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(
                        "还没有检测过。点右边的「开始检测」，问一圈站点它们看到的是哪个出口地址。",
                    ),
            );
    };

    let exits = report.exits();
    card = card.child(
        div()
            .flex()
            .items_center()
            .gap_4()
            .child(figure("成功", report.ok_count().to_string(), cx))
            .child(figure("失败", report.fail_count().to_string(), cx))
            .child(figure("出口地址", format!("{} 个", exits.len()), cx)),
    );
    // The exits are written out, so the user can tell them apart.
    if !exits.is_empty() {
        card = card.child(div().flex().flex_wrap().items_center().gap_2().children(
            exits.iter().map(|ip| {
                div()
                    .rounded_md()
                    .border_1()
                    .border_color(cx.theme().border)
                    .px_2()
                    .text_xs()
                    .font_family(cx.theme().mono_font_family.clone())
                    .child(ip.clone())
            }),
        ));
    }
    if report.is_split() {
        card = card.child(
            div()
                .text_sm()
                .text_color(cx.theme().warning_foreground)
                .child("不同的站点看到了不同的出口地址：分流规则在起作用。"),
        );
    } else if report.ok_count() > 0 {
        card = card.child(
            div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child("所有答话的站点看到的是同一个出口地址。"),
        );
    }
    if !through_core {
        card = card.child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child("内核没有开代理端口，这次测的是这台机器自己的出口；要测内核的分流，请在「Mihomo 配置」里设置 mixed-port 并重启内核。"),
        );
    }
    card.rounded_lg()
        .border_1()
        .border_color(cx.theme().border)
        .p_3()
}

/// One number of the summary.
fn figure(label: &str, value: String, cx: &mut Context<App>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_0p5()
        .child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(label.to_string()),
        )
        .child(div().text_lg().font_semibold().child(value))
}

/// The button that starts the check.
fn toolbar(running: bool) -> Div {
    let button = Button::new("exit-check-start")
        .label(if running {
            "检测中…"
        } else {
            "开始检测"
        })
        .icon(Icon::new(if running {
            IconName::Loader
        } else {
            IconName::Play
        }))
        .disabled(running)
        .on_click(|_, window, cx| {
            if let Some(app) = app_entity(window, cx) {
                app.update(cx, |app, cx| app.start_exit_check(cx));
            }
        });
    div().flex().items_center().gap_2().child(button)
}

/// The table of the results.
///
/// The table keeps its own state — the scroll position, the order of the
/// columns and the widths of them — so it is kept in the window and not made
/// anew every frame.
fn table(window: &mut Window, rows: Vec<Probe>, cx: &mut Context<App>) -> Div {
    let table_state = window.use_keyed_state("exit-check-table", cx, |window, cx| {
        TableState::new(ProbeDelegate::new(), window, cx)
            .sortable(true)
            .row_selectable(false)
            .col_selectable(false)
    });
    let controls = window.use_keyed_state(
        SharedString::from("exit-check-table-controls"),
        cx,
        |window, cx| TableControls::new(window, cx, table_state.clone(), "exit-check", &[]),
    );
    // The rows come from the last check, so the delegate is given them.
    table_state.update(cx, |table, cx| {
        table.delegate_mut().set_rows(&rows);
        cx.notify();
    });

    div()
        .flex()
        .flex_col()
        .gap_2()
        .rounded_lg()
        .border_1()
        .border_color(cx.theme().border)
        .p_3()
        .child(
            div()
                .text_sm()
                .font_semibold()
                .child("各个站点看到的出口地址"),
        )
        .child(controls)
        .child(
            div()
                .id(SharedString::from("exit-check-table-content"))
                .aria_label("出口检测结果")
                .h(px(560.))
                .rounded_md()
                .border_1()
                .border_color(cx.theme().border)
                .child(
                    DataTable::new(&table_state)
                        .stripe(true)
                        .bordered(true)
                        .with_size(Size::Small)
                        .accessibility_label("出口检测结果".to_string()),
                ),
        )
}

/// The data of the table of the check.
///
/// The delegate holds the results it shows, so the table can sort and filter
/// them without touching the state of the program.
pub struct ProbeDelegate {
    /// All the results the table has.
    rows: Vec<Probe>,
    /// The results that are shown, in the order they are shown. They are
    /// indexes into `rows`, so filtering and sorting do not undo each other.
    visible: Vec<usize>,
    /// The columns, their order and widths, the sort and the filter.
    shell: TableShell,
}

impl ProbeDelegate {
    /// A delegate over no results.
    pub fn new() -> Self {
        let mut shell = TableShell::new(columns());
        // The order the sites are asked in is the order they are shown in.
        shell.sort_by_key("name", ColumnSort::Default);
        Self {
            rows: Vec::new(),
            visible: Vec::new(),
            shell,
        }
    }

    /// Puts the given results in place of the old ones.
    pub fn set_rows(&mut self, rows: &[Probe]) {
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
            "name" => row.name.clone(),
            "category" => row.category.clone(),
            "ip" => row.ip.clone().unwrap_or_default(),
            "elapsed" => format!("{}ms", row.elapsed.as_millis()),
            "outcome" => row.outcome(),
            _ => String::new(),
        }
    }

    /// Whether the result is kept by the filter.
    fn keeps(&self, row: &Probe) -> bool {
        if self.shell.keyword().is_empty() {
            return true;
        }
        self.shell.matches(&row.name)
            || self.shell.matches(&row.category)
            || self.shell.matches(&row.ip.clone().unwrap_or_default())
            || self.shell.matches(&row.outcome())
    }
}

/// The columns of the table of the check.
fn columns() -> Vec<TableColumn> {
    COLUMNS
        .iter()
        .map(|(key, name, width)| {
            let column = TableColumn::new(key, name, *width);
            match *key {
                // The name of the site stays in sight when the table is
                // scrolled sideways.
                "name" => column.fixed_left(),
                // The time is a number, so it lines up.
                "elapsed" => column.right(),
                _ => column,
            }
        })
        .collect()
}

impl ShellDelegate for ProbeDelegate {
    fn shell(&self) -> &TableShell {
        &self.shell
    }

    fn shell_mut(&mut self) -> &mut TableShell {
        &mut self.shell
    }

    /// Works out which results are shown, and in which order.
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

impl ProbeDelegate {
    /// Sorts the results that are shown.
    fn sort_rows(&mut self) {
        let Some((key, order)) = self.shell.sort() else {
            return;
        };
        let rows = &self.rows;
        match order {
            // The order the sites are asked in.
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

/// Compares two results by the column that was clicked.
fn compare(rows: &[Probe], key: &str, left: usize, right: usize) -> Ordering {
    let (Some(left), Some(right)) = (rows.get(left), rows.get(right)) else {
        return Ordering::Equal;
    };
    match key {
        "name" => left.name.cmp(&right.name),
        "category" => left.category.cmp(&right.category),
        "ip" => left
            .ip
            .clone()
            .unwrap_or_default()
            .cmp(&right.ip.clone().unwrap_or_default()),
        "elapsed" => left.elapsed.cmp(&right.elapsed),
        "outcome" => left.outcome().cmp(&right.outcome()),
        _ => Ordering::Equal,
    }
}

impl TableDelegate for ProbeDelegate {
    fn columns_count(&self, _: &gpui_kit::App) -> usize {
        self.shell.columns_count()
    }

    fn rows_count(&self, _: &gpui_kit::App) -> usize {
        self.visible.len()
    }

    fn column(&self, col_ix: usize, _: &gpui_kit::App) -> gpui_kit::component::table::Column {
        self.shell.column(col_ix)
    }

    /// Sorts the results by the column that was clicked.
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
        // The address is the point of the table, so it is written in the
        // monospaced face; a failed site is dimmed.
        if key == "ip" {
            return div()
                .font_family(cx.theme().mono_font_family.clone())
                .child(text)
                .into_any_element();
        }
        if key == "outcome" && self.rows[row].status == Status::Failed {
            return div()
                .text_color(cx.theme().muted_foreground)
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
