//! The exit check: which address the sites see.
//!
//! The table shows every site the check asks, with the address it saw, the
//! country that address is in and the data centre that answered. The summary
//! above the table says how many sites answered and how many different
//! addresses there were: more than one means the rules of the core split the
//! traffic.
//!
//! The sites can be checked one by one, the ones that are picked can be
//! checked together, and all of them can be checked at once. Every answer
//! shows up in the table as it comes in.

use std::cmp::Ordering;

use gpui_kit::assets::IconName;
use gpui_kit::base::plot::label::measure_text_width;
use gpui_kit::base::ScrollbarMode;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::combobox::{Combobox, ComboboxEvent, ComboboxState};
use gpui_kit::component::searchable_list::{SearchableListItem, SearchableVec};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::table::{ColumnSort, DataTable, TableDelegate, TableState};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, Sizable as _, Size};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::App;
use crate::features::exit_check::{self, Probe, Status, Target};
use crate::features::flags;
use crate::pages::components::data_table::{ShellDelegate, TableColumn, TableControls, TableShell};
use crate::pages::settings::app_entity;

/// The columns of the table: the key, the name and the width the column
/// starts at.
const COLUMNS: [(&str, &str, f32); 8] = [
    ("pick", "", 40.),
    ("name", "目标", 150.),
    ("category", "分类", 90.),
    ("ip", "出口地址", 160.),
    ("loc", "出口地区", 100.),
    // The colo is the data centre of the CDN that answered: it says which
    // node of the CDN the site was served by.
    ("colo", "CDN 节点", 90.),
    ("elapsed", "耗时", 80.),
    ("outcome", "结果", 180.),
];

/// One row of the table: a site and what came back from it.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    /// The site.
    pub target: Target,
    /// What the site answered, when it was asked.
    pub result: Option<Probe>,
}

/// One category in the picker.
#[derive(Clone, Debug)]
struct CategoryOption {
    /// The name of the category.
    name: String,
}

impl SearchableListItem for CategoryOption {
    type Value = String;

    fn title(&self) -> SharedString {
        SharedString::from(self.name.clone())
    }

    fn value(&self) -> &Self::Value {
        &self.name
    }
}

/// The state of the picker of the categories.
struct CategoryPickerState {
    /// The picker itself.
    combobox: Entity<ComboboxState<SearchableVec<CategoryOption>>>,
    _subscription: Subscription,
}

/// The exit check, as the page shows it.
pub fn render(window: &mut Window, cx: &mut Context<App>) -> impl IntoElement {
    let state = cx.default_global::<exit_check::ExitCheckState>();
    let report = state.report.clone();
    let running = state.running;
    // The sites that are being asked right now: they keep the answer of last
    // time until the new one comes, so the page says they are on their way.
    let pending = state.pending.clone();
    let error = state.error.clone();
    let through_core = state.through_core;

    // Every site is in the table, with what came back from it.
    let rows: Vec<Row> = exit_check::TARGETS
        .iter()
        .map(|target| Row {
            target: *target,
            result: report
                .probes
                .iter()
                .find(|probe| probe.name == target.name)
                .cloned(),
        })
        .collect();

    let table_state = window.use_keyed_state("exit-check-table", cx, |window, cx| {
        TableState::new(ProbeDelegate::new(), window, cx)
            .sortable(true)
            .row_selectable(false)
            .col_selectable(false)
    });
    // The picker of the categories: the table is filtered by the categories
    // that are picked in it.
    let table_for_picker = table_state.clone();
    let picker = window.use_keyed_state("exit-check-categories", cx, |window, cx| {
        let items = SearchableVec::new(
            exit_check::categories()
                .into_iter()
                .map(|name| CategoryOption {
                    name: name.to_string(),
                })
                .collect::<Vec<_>>(),
        );
        let combobox = cx.new(|cx| {
            ComboboxState::new(items, vec![], window, cx)
                .searchable(true)
                .multiple(true)
        });
        // The categories that are picked in the picker are the categories the
        // table is filtered by.
        let subscription = cx.subscribe(
            &combobox,
            move |_state: &mut CategoryPickerState,
                  _,
                  event: &ComboboxEvent<SearchableVec<CategoryOption>>,
                  cx: &mut Context<CategoryPickerState>| {
                let ComboboxEvent::Change(values) = event else {
                    return;
                };
                let table = table_for_picker.clone();
                table.update(cx, |table: &mut TableState<ProbeDelegate>, cx| {
                    let delegate = table.delegate_mut();
                    delegate.shell_mut().set_groups(values.clone());
                    delegate.rebuild_rows();
                    cx.notify();
                });
            },
        );
        CategoryPickerState {
            combobox,
            _subscription: subscription,
        }
    });
    // The categories of the picker are the categories the table is filtered
    // by, also when they were changed somewhere else.
    let picked = picker.read(cx).combobox.read(cx).selected_values();
    let filtered = table_state.read(cx).delegate().shell().groups().to_vec();
    if picked != filtered {
        let table = table_state.clone();
        table.update(cx, |table, cx| {
            let delegate = table.delegate_mut();
            delegate.shell_mut().set_groups(picked.clone());
            delegate.rebuild_rows();
            cx.notify();
        });
    }

    // The controls of the table: the keyword box. They are in the row of the
    // buttons, so the reader sees them in one place.
    let controls = window.use_keyed_state(
        SharedString::from("exit-check-table-controls"),
        cx,
        |window, cx| TableControls::new(window, cx, table_state.clone(), "exit-check", &[]),
    );
    // The rows come from the answers, so the delegate is given them.
    table_state.update(cx, |table, cx| {
        table.delegate_mut().set_rows(&rows);
        table.delegate_mut().set_running(running);
        table.delegate_mut().set_pending(pending);
        cx.notify();
    });

    let picked_targets: Vec<Target> = table_state
        .read(cx)
        .delegate()
        .picked()
        .iter()
        .filter_map(|name| {
            exit_check::TARGETS
                .iter()
                .find(|target| target.name == name)
                .copied()
        })
        .collect();

    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .gap_3()
        .p_4()
        .child(summary_card(&report, through_core, error, cx))
        .child(toolbar(
            running,
            picked_targets.len(),
            table_state.clone(),
            picker.read(cx).combobox.clone(),
            controls.clone(),
            cx,
        ))
        .child(table(table_state, cx))
}

/// The summary: how many sites answered, and how many addresses there were.
fn summary_card(
    report: &exit_check::Report,
    through_core: bool,
    error: Option<String>,
    cx: &mut Context<App>,
) -> impl IntoElement {
    let mut card = div().flex().flex_col().gap_2();
    if let Some(error) = error {
        card = card.child(
            div()
                .text_sm()
                .text_color(cx.theme().danger_foreground)
                .child(error),
        );
    }
    let exits = report.exits_with_places();
    card = card.child(
        div()
            .flex()
            .items_center()
            .gap_4()
            .child(figure("成功", report.ok_count().to_string(), cx))
            .child(figure("失败", report.fail_count().to_string(), cx))
            .child(figure("出口地址", format!("{} 个", exits.len()), cx)),
    );
    // The exits are written out with the place they are in, so the user can
    // tell them apart and see where they are.
    if !exits.is_empty() {
        card = card.child(div().flex().flex_wrap().items_center().gap_2().children(
            exits.iter().map(|(ip, place)| {
                let flag = flags::flag(place, cx);
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .rounded_md()
                    .border_1()
                    .border_color(cx.theme().border)
                    .px_2()
                    .text_xs()
                    .child(match flag {
                        Some(image) => img(ImageSource::Render(image))
                            .size(px(flags::WIDTH))
                            .object_fit(ObjectFit::Contain)
                            .into_any_element(),
                        None => div().size(px(flags::WIDTH)).into_any_element(),
                    })
                    .child(
                        div()
                            .font_family(cx.theme().mono_font_family.clone())
                            .child(ip.clone()),
                    )
            }),
        ));
    }
    // The note about the proxy port is only written when a check has run:
    // before the first one it is not known yet.
    if !through_core && !report.probes.is_empty() {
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

/// The buttons that start the check.
fn toolbar(
    running: bool,
    picked: usize,
    table_state: Entity<TableState<ProbeDelegate>>,
    categories: Entity<ComboboxState<SearchableVec<CategoryOption>>>,
    controls: Entity<TableControls<ProbeDelegate>>,
    cx: &mut Context<App>,
) -> Div {
    let all = Button::new("exit-check-all")
        .label("检测全部")
        .icon(Icon::new(IconName::Play))
        // The button shows a spinner while the check runs ✓.
        .loading(running)
        .on_click(|_, window, cx| {
            if let Some(app) = app_entity(window, cx) {
                app.update(cx, |app, cx| {
                    app.start_exit_check(exit_check::TARGETS.to_vec(), cx);
                });
            }
        });
    let chosen = Button::new("exit-check-picked")
        .label(format!("检测选中（{picked}）"))
        .icon(Icon::new(IconName::Play))
        // The button shows a spinner while the check runs ✓.
        .loading(running)
        .disabled(picked == 0)
        .on_click(move |_, window, cx| {
            let targets: Vec<Target> = table_state
                .read(cx)
                .delegate()
                .picked()
                .iter()
                .filter_map(|name| {
                    exit_check::TARGETS
                        .iter()
                        .find(|target| target.name == name)
                        .copied()
                })
                .collect();
            if let Some(app) = app_entity(window, cx) {
                app.update(cx, |app, cx| app.start_exit_check(targets, cx));
            }
        });
    // The picker of the categories: the table shows the sites of the
    // categories that are picked in it.
    let categories = Combobox::new(&categories)
        .placeholder("全部分类")
        .search_placeholder("搜索分类")
        // What the user typed is highlighted in the list ✓.
        .highlight_matches(true)
        .menu_width(px(220.))
        .cleanable(true)
        .w(px(240.));
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_2()
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(all)
                .child(chosen)
                .child(super::concurrency_button(cx)),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(categories)
                .child(controls),
        )
}

/// The table of the results.
///
/// The table keeps its own state — the scroll position, the order of the
/// columns and the widths of them — so it is kept in the window and not made
/// anew every frame.
fn table(table_state: Entity<TableState<ProbeDelegate>>, cx: &mut Context<App>) -> Div {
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
                .id(SharedString::from("exit-check-table-content"))
                .aria_label("出口检测结果")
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
                        .accessibility_label("出口检测结果".to_string()),
                ),
        )
}

/// The data of the table of the check.
///
/// The delegate holds the rows it shows, so the table can sort and filter
/// them without touching the state of the program.
pub struct ProbeDelegate {
    /// All the rows the table has.
    rows: Vec<Row>,
    /// Whether a check is running. A row that has no answer yet shows a
    /// spinner while the check runs.
    running: bool,
    /// The sites that are being asked right now. They show a spinner too: they
    /// keep the answer of last time until the new one comes.
    pending: Vec<String>,
    /// The sites the user picked for a check of several of them.
    picked: Vec<String>,
    /// The rows that are shown, in the order they are shown. They are indexes
    /// into `rows`, so filtering and sorting do not undo each other.
    visible: Vec<usize>,
    /// The columns, their order and widths, the sort and the filter.
    shell: TableShell,
}

impl ProbeDelegate {
    /// A delegate over no rows.
    pub fn new() -> Self {
        let mut shell = TableShell::new(columns());
        // The order the sites are asked in is the order they are shown in.
        shell.sort_by_key("name", ColumnSort::Default);
        Self {
            rows: Vec::new(),
            running: false,
            pending: Vec::new(),
            picked: Vec::new(),
            visible: Vec::new(),
            shell,
        }
    }

    /// Whether a check is running.
    pub fn set_running(&mut self, running: bool) {
        self.running = running;
    }

    /// The sites that are being asked right now.
    pub fn set_pending(&mut self, pending: Vec<String>) {
        self.pending = pending;
    }

    /// Puts the given rows in place of the old ones.
    pub fn set_rows(&mut self, rows: &[Row]) {
        if self.rows == rows {
            return;
        }
        self.rows = rows.to_vec();
        self.rebuild_rows();
    }

    /// The sites the user picked.
    pub fn picked(&self) -> &[String] {
        &self.picked
    }

    /// Picks a site, or unpicks it when it is picked.
    pub fn toggle_pick(&mut self, name: &str) {
        match self.picked.iter().position(|picked| picked == name) {
            Some(at) => {
                self.picked.remove(at);
            }
            None => self.picked.push(name.to_string()),
        }
    }

    /// The text of a cell.
    fn cell_text(&self, row_ix: usize, key: &str) -> String {
        let Some(row) = self.rows.get(row_ix) else {
            return String::new();
        };
        // The name and the category of the site are known before the site
        // answers, so they are written down even before the first check.
        match key {
            "name" => return row.target.name.to_string(),
            "category" => return row.target.category.to_string(),
            _ => {}
        }
        let Some(probe) = row.result.as_ref() else {
            return String::new();
        };
        match key {
            "ip" => probe.ip.clone().unwrap_or_default(),
            "loc" => probe.loc.clone().unwrap_or_default(),
            "colo" => probe.colo.clone().unwrap_or_default(),
            "elapsed" => probe
                .handshake
                .map(|time| format!("{}ms", time.as_millis()))
                .unwrap_or_default(),
            "outcome" => probe.outcome(),
            _ => String::new(),
        }
    }

    /// Whether the row is kept by the filter.
    fn keeps(&self, row: &Row) -> bool {
        if !self.shell.in_groups(row.target.category) {
            return false;
        }
        if self.shell.keyword().is_empty() {
            return true;
        }
        let probe = row.result.as_ref();
        self.shell.matches(row.target.name)
            || self.shell.matches(row.target.category)
            || probe.is_some_and(|probe| {
                self.shell.matches(&probe.ip.clone().unwrap_or_default())
                    || self.shell.matches(&probe.loc.clone().unwrap_or_default())
                    || self.shell.matches(&probe.colo.clone().unwrap_or_default())
                    || self.shell.matches(&probe.outcome())
            })
    }
}

/// The columns of the table of the check.
fn columns() -> Vec<TableColumn> {
    COLUMNS
        .iter()
        .map(|(key, name, width)| {
            let mut column = TableColumn::new(key, name, *width);
            // The content of every column is centered ✓, so the table reads
            // as one block ✓.
            column = column.text_center();
            match *key {
                // The tick of the site is not sorted by.
                "pick" => {
                    column.sortable = false;
                    column
                }
                // The name of the site stays in sight when the table is
                // scrolled sideways.
                "name" => column.fixed_left(),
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

    /// Works out which rows are shown, and in which order.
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
    /// Sorts the rows that are shown.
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

/// Compares two rows by the column that was clicked.
fn compare(rows: &[Row], key: &str, left: usize, right: usize) -> Ordering {
    let (Some(left), Some(right)) = (rows.get(left), rows.get(right)) else {
        return Ordering::Equal;
    };
    match key {
        "name" => left.target.name.cmp(right.target.name),
        "category" => left.target.category.cmp(right.target.category),
        "ip" => ip_of(left).cmp(&ip_of(right)),
        "loc" => loc_of(left).cmp(&loc_of(right)),
        "colo" => colo_of(left).cmp(&colo_of(right)),
        // The rows without a time come last ✓.
        "elapsed" => match (elapsed_of(left), elapsed_of(right)) {
            (Some(left), Some(right)) => left.cmp(&right),
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => Ordering::Equal,
        },
        "outcome" => outcome_of(left).cmp(&outcome_of(right)),
        _ => Ordering::Equal,
    }
}

/// The address a site saw.
fn ip_of(row: &Row) -> String {
    row.result
        .as_ref()
        .and_then(|probe| probe.ip.clone())
        .unwrap_or_default()
}

/// The country the address is in.
fn loc_of(row: &Row) -> String {
    row.result
        .as_ref()
        .and_then(|probe| probe.loc.clone())
        .unwrap_or_default()
}

/// The data centre that answered.
fn colo_of(row: &Row) -> String {
    row.result
        .as_ref()
        .and_then(|probe| probe.colo.clone())
        .unwrap_or_default()
}

/// The time the column shows, for the order of the rows.
///
/// It is the time the connection to the site took ✓; the rows without a time
/// come last ✓.
fn elapsed_of(row: &Row) -> Option<std::time::Duration> {
    row.result.as_ref().and_then(|probe| probe.handshake)
}

/// What the site answered.
fn outcome_of(row: &Row) -> String {
    row.result
        .as_ref()
        .map(|probe| probe.outcome())
        .unwrap_or_default()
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

    /// Sorts the rows by the column that was clicked.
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
        _window: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let Some(&row) = self.visible.get(row_ix) else {
            return div().into_any_element();
        };
        let key = self.shell.key_at(col_ix);
        let target = self.rows[row].target;
        // The tick of the site: it is picked for a check of several sites.
        if key == "pick" {
            let table = cx.entity();
            let name = target.name.to_string();
            let picked = self.picked.contains(&name);
            return super::centered(
                Checkbox::new(SharedString::from(format!("exit-check-pick-{name}")))
                    .checked(picked)
                    .accessibility_label(format!("选中 {name}"))
                    .on_click(move |_checked, window, cx| {
                        table.update(cx, |table: &mut TableState<ProbeDelegate>, cx| {
                            table.delegate_mut().toggle_pick(&name);
                            cx.notify();
                        });
                        // The number of the picked sites is on a button of the
                        // page, so the page is told to draw itself again.
                        if let Some(app) = app_entity(window, cx) {
                            app.update(cx, |_app, cx| cx.notify());
                        }
                    })
                    .into_any_element(),
            );
        }
        // The name of the site is written as ordinary text, but clicking it
        // checks that one site.
        if key == "name" {
            let button = Button::new(SharedString::from(format!(
                "exit-check-one-{}",
                target.name
            )))
            .label(target.name.to_string())
            .text()
            .tooltip(format!("检测 {}", target.name))
            .on_click(move |_, window, cx| {
                if let Some(app) = app_entity(window, cx) {
                    app.update(cx, |app, cx| app.start_exit_check(vec![target], cx));
                }
            });
            return super::centered(button.into_any_element());
        }
        let text = self.cell_text(row, key);
        // The id of the text ✓, so the selection can tell the cells apart ✓.
        let id = format!("exit-check-cell-{row_ix}-{col_ix}");
        let content = match key {
            // The address is the point of the table, so it is written in the
            // monospaced face.
            "ip" => crate::pages::components::data_table::cell_text(
                id,
                text,
                Some(TextStyleRefinement {
                    font_family: Some(cx.theme().mono_font_family.clone()),
                    ..Default::default()
                }),
            ),
            // The country of the address and the data centre are shown with
            // the flag of the place they are in ✓ — the flag and the name are
            // a box of their own ✓, so the box stands in the middle of the
            // row ✓.
            "loc" => crate::pages::components::data_table::cell(
                id.clone(),
                place_view(&id, &text, None, cx),
            ),
            "colo" => {
                let country = exit_check::colo_country(&text).unwrap_or_default();
                crate::pages::components::data_table::cell(
                    id.clone(),
                    place_view(&id, &text, Some(country), cx),
                )
            }
            // A site that answered is green, a site that did not is grey.
            "outcome" => {
                let color = match self.rows[row].result.as_ref() {
                    Some(probe) if probe.status == Status::Ok => cx.theme().success,
                    _ => cx.theme().muted_foreground,
                };
                crate::pages::components::data_table::cell_text(
                    id,
                    text,
                    Some(TextStyleRefinement {
                        color: Some(color),
                        ..Default::default()
                    }),
                )
            }
            // The delay of the route. A site that is being asked shows a
            // spinner; the time shows up when the site is answered, and only
            // then is the detection of that site done.
            "elapsed" => {
                let asked = self.pending.iter().any(|name| name == target.name);
                match self.rows[row].result.as_ref() {
                    Some(probe) => crate::pages::components::data_table::cell_text(
                        id,
                        text,
                        Some(TextStyleRefinement {
                            font_family: Some(cx.theme().mono_font_family.clone()),
                            color: Some(super::delay_color(
                                probe.handshake.unwrap_or_default(),
                                cx,
                            )),
                            ..Default::default()
                        }),
                    ),
                    None if asked => Spinner::new().with_size(Size::Small).into_any_element(),
                    None => div().into_any_element(),
                }
            }
            _ => crate::pages::components::data_table::cell_text(id, text, None),
        };
        super::centered(content)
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

/// A place with its flag: the flag of the country, the name of it and, when
/// the place is a data centre, the country it is in.
fn place_view(
    id: &str,
    text: &str,
    country: Option<&str>,
    cx: &mut Context<TableState<ProbeDelegate>>,
) -> AnyElement {
    // The flag is the flag of the country: the text itself when it is a
    // country code, the country of the data centre otherwise.
    let flag = flags::flag(country.unwrap_or(text), cx);
    div()
        .flex()
        .items_center()
        .gap_1()
        .child(match flag {
            Some(image) => img(ImageSource::Render(image))
                .size(px(flags::WIDTH))
                .object_fit(ObjectFit::Contain)
                .into_any_element(),
            None => div().size(px(flags::WIDTH)).into_any_element(),
        })
        .child(crate::pages::components::data_table::cell_text(
            format!("{id}-place"),
            text.to_string(),
            None,
        ))
        .when_some(country, |this, country| {
            this.child(crate::pages::components::data_table::cell_text(
                format!("{id}-country"),
                country.to_string(),
                Some(TextStyleRefinement {
                    font_size: Some(cx.theme().typography_tokens().xs.size.into()),
                    color: Some(cx.theme().muted_foreground),
                    ..Default::default()
                }),
            ))
        })
        .into_any_element()
}
