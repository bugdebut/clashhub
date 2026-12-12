//! The unlock check: which services work on this address.
//!
//! The table shows every service: whether it is available over the route the
//! core takes, which country it sees, and how the answer was got. The summary
//! above the table says how many services work and which countries they see.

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
use gpui_kit::*;

use crate::app::App;
use crate::features::flags;
use crate::features::unlock_check::{self, Service, Status, Verdict};
use crate::pages::components::data_table::{ShellDelegate, TableColumn, TableControls, TableShell};
use crate::pages::settings::app_entity;

/// The columns of the table: the key, the name and the width the column starts
/// at.
const COLUMNS: [(&str, &str, f32); 7] = [
    ("pick", "", 40.),
    ("name", "服务", 170.),
    ("category", "分类", 70.),
    ("status", "判定", 80.),
    ("country", "地区", 110.),
    ("how", "依据", 70.),
    ("elapsed", "耗时", 80.),
];

/// One row of the table: a service and what the check said about it.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    /// The service.
    pub service: &'static Service,
    /// What the check said about it.
    pub verdict: Option<Verdict>,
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

/// The unlock check, as the page shows it.
pub fn render(window: &mut Window, cx: &mut Context<App>) -> impl IntoElement {
    let state = cx.default_global::<unlock_check::UnlockCheckState>();
    let verdicts = state.verdicts.clone();
    let running = state.running;
    // The sites that are being asked right now: they keep the answer of last
    // time until the new one comes, so the page says they are on their way.
    let pending = state.pending.clone();
    let error = state.error.clone();
    let through_core = state.through_core;

    // Every service is in the table, with what the check said about it.
    let rows: Vec<Row> = unlock_check::SERVICES
        .iter()
        .map(|service| Row {
            service,
            verdict: verdicts
                .iter()
                .find(|verdict| verdict.id == service.id)
                .cloned(),
        })
        .collect();

    let table_state = window.use_keyed_state("unlock-check-table", cx, |window, cx| {
        TableState::new(ServiceDelegate::new(), window, cx)
            .sortable(true)
            .row_selectable(false)
            .col_selectable(false)
    });
    // The picker of the categories: the table is filtered by the categories
    // that are picked in it.
    let table_for_picker = table_state.clone();
    let picker = window.use_keyed_state("unlock-check-categories", cx, |window, cx| {
        let items = SearchableVec::new(
            categories()
                .into_iter()
                .map(|name| CategoryOption { name })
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
                table.update(cx, |table: &mut TableState<ServiceDelegate>, cx| {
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
        SharedString::from("unlock-check-table-controls"),
        cx,
        |window, cx| TableControls::new(window, cx, table_state.clone(), "unlock-check", &[]),
    );
    // The rows come from the answers, so the delegate is given them.
    table_state.update(cx, |table, cx| {
        table.delegate_mut().set_rows(&rows);
        table.delegate_mut().set_running(running);
        table.delegate_mut().set_pending(pending);
        cx.notify();
    });

    let picked_services: Vec<&'static Service> = table_state
        .read(cx)
        .delegate()
        .picked()
        .iter()
        .filter_map(|name| {
            unlock_check::SERVICES
                .iter()
                .find(|service| service.id == name)
        })
        .collect();

    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .gap_3()
        .p_4()
        .child(summary_card(&verdicts, through_core, error, cx))
        .child(toolbar(
            running,
            picked_services.len(),
            table_state.clone(),
            picker.read(cx).combobox.clone(),
            controls.clone(),
            cx,
        ))
        .child(table(table_state, cx))
}

/// The categories the services are in.
fn categories() -> Vec<String> {
    let mut categories: Vec<String> = Vec::new();
    for service in unlock_check::SERVICES {
        let name = service.category.name().to_string();
        if !categories.contains(&name) {
            categories.push(name);
        }
    }
    categories
}

/// The summary: how many services work, and which countries they see.
fn summary_card(
    verdicts: &[Verdict],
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
    let count = |status: Status| {
        verdicts
            .iter()
            .filter(|verdict| verdict.status == status)
            .count()
    };
    card = card.child(
        div()
            .flex()
            .items_center()
            .gap_4()
            .child(figure("可用", count(Status::Ok).to_string(), cx))
            .child(figure("不可用", count(Status::No).to_string(), cx))
            .child(figure("未知", count(Status::Unknown).to_string(), cx))
            .child(figure("连不上", count(Status::Failed).to_string(), cx)),
    );
    // The countries the services see.
    let mut countries: Vec<String> = Vec::new();
    for verdict in verdicts {
        if let Some(country) = &verdict.cc {
            if !countries.contains(country) {
                countries.push(country.clone());
            }
        }
    }
    if !countries.is_empty() {
        card = card.child(div().flex().flex_wrap().items_center().gap_2().children(
            countries.iter().map(|country| {
                let flag = flags::flag(country, cx);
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
                    .child(country.clone())
            }),
        ));
    }
    if !through_core && !verdicts.is_empty() {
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
    table_state: Entity<TableState<ServiceDelegate>>,
    categories: Entity<ComboboxState<SearchableVec<CategoryOption>>>,
    controls: Entity<TableControls<ServiceDelegate>>,
    cx: &mut Context<App>,
) -> Div {
    let all = Button::new("unlock-check-all")
        .label("检测全部")
        .icon(Icon::new(IconName::Play))
        // The button shows a spinner while the check runs ✓.
        .loading(running)
        .on_click(|_, window, cx| {
            if let Some(app) = app_entity(window, cx) {
                app.update(cx, |app, cx| {
                    app.start_unlock_check(unlock_check::SERVICES.iter().collect(), cx);
                });
            }
        });
    let chosen = Button::new("unlock-check-picked")
        .label(format!("检测选中（{picked}）"))
        .icon(Icon::new(IconName::Play))
        // The button shows a spinner while the check runs ✓.
        .loading(running)
        .disabled(picked == 0)
        .on_click(move |_, window, cx| {
            let targets: Vec<&'static Service> = table_state
                .read(cx)
                .delegate()
                .picked()
                .iter()
                .filter_map(|name| {
                    unlock_check::SERVICES
                        .iter()
                        .find(|service| service.id == name)
                })
                .collect();
            if let Some(app) = app_entity(window, cx) {
                app.update(cx, |app, cx| app.start_unlock_check(targets, cx));
            }
        });
    // The picker of the categories: the table shows the services of the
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
fn table(table_state: Entity<TableState<ServiceDelegate>>, cx: &mut Context<App>) -> Div {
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
                .id(SharedString::from("unlock-check-table-content"))
                .aria_label("解锁检测结果")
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
                        .accessibility_label("解锁检测结果".to_string()),
                ),
        )
}

/// The data of the table of the check.
///
/// The delegate holds the rows it shows, so the table can sort and filter them
/// without touching the state of the program.
pub struct ServiceDelegate {
    /// All the rows the table has.
    rows: Vec<Row>,
    /// Whether a check is running. A row that has no verdict yet shows a
    /// spinner while the check runs.
    running: bool,
    /// The services that are being asked right now. They show a spinner too:
    /// they keep the verdict of last time until the new one comes.
    pending: Vec<String>,
    /// The services the user picked for a check of several of them.
    picked: Vec<String>,
    /// The rows that are shown, in the order they are shown. They are indexes
    /// into `rows`, so filtering and sorting do not undo each other.
    visible: Vec<usize>,
    /// The columns, their order and widths, the sort and the filter.
    shell: TableShell,
}

impl ServiceDelegate {
    /// A delegate over no rows.
    pub fn new() -> Self {
        let mut shell = TableShell::new(columns());
        // The order of the list is the order they are shown in.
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

    /// Puts the given rows in place of the old ones.
    pub fn set_rows(&mut self, rows: &[Row]) {
        if self.rows == rows {
            return;
        }
        self.rows = rows.to_vec();
        self.rebuild_rows();
    }

    /// Whether a check is running.
    pub fn set_running(&mut self, running: bool) {
        self.running = running;
    }

    /// The services that are being asked right now.
    pub fn set_pending(&mut self, pending: Vec<String>) {
        self.pending = pending;
    }

    /// The services the user picked.
    pub fn picked(&self) -> &[String] {
        &self.picked
    }

    /// Picks a service, or unpicks it when it is picked.
    pub fn toggle_pick(&mut self, id: &str) {
        match self.picked.iter().position(|picked| picked == id) {
            Some(at) => {
                self.picked.remove(at);
            }
            None => self.picked.push(id.to_string()),
        }
    }

    /// The text of a cell.
    fn cell_text(&self, row_ix: usize, key: &str) -> String {
        let Some(row) = self.rows.get(row_ix) else {
            return String::new();
        };
        let verdict = row.verdict.as_ref();
        match key {
            "name" => row.service.name.to_string(),
            "category" => row.service.category.name().to_string(),
            "status" => verdict
                .map(|verdict| verdict.status.name().to_string())
                .unwrap_or_default(),
            "country" => verdict
                .and_then(|verdict| verdict.cc.clone())
                .unwrap_or_default(),
            "how" => verdict
                .map(|verdict| verdict.how.name().to_string())
                .unwrap_or_default(),
            "elapsed" => verdict
                .and_then(|verdict| verdict.handshake)
                .map(|time| format!("{}ms", time.as_millis()))
                .unwrap_or_default(),
            _ => String::new(),
        }
    }

    /// Whether the row is kept by the filter.
    fn keeps(&self, row: &Row) -> bool {
        if !self.shell.in_groups(row.service.category.name()) {
            return false;
        }
        if self.shell.keyword().is_empty() {
            return true;
        }
        self.shell.matches(row.service.name)
            || self.shell.matches(row.service.category.name())
            || self
                .verdict_text(row)
                .is_some_and(|text| self.shell.matches(&text))
    }

    /// The text of the verdict of a row.
    fn verdict_text(&self, row: &Row) -> Option<String> {
        let verdict = row.verdict.as_ref()?;
        Some(format!(
            "{}{}",
            verdict.status.name(),
            verdict.cc.clone().unwrap_or_default()
        ))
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
                // The tick of the service is not sorted by.
                "pick" => {
                    column.sortable = false;
                    column
                }
                // The name of the service stays in sight when the table is
                // scrolled sideways.
                "name" => column.fixed_left(),
                // The result and the time are centered: they are what the
                // reader looks at.
                _ => column,
            }
        })
        .collect()
}

impl ShellDelegate for ServiceDelegate {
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

impl ServiceDelegate {
    /// Sorts the rows that are shown.
    fn sort_rows(&mut self) {
        let Some((key, order)) = self.shell.sort() else {
            return;
        };
        let rows = &self.rows;
        match order {
            // The order of the list.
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
        "name" => left.service.name.cmp(right.service.name),
        "category" => left
            .service
            .category
            .name()
            .cmp(right.service.category.name()),
        "status" => status_of(left).order().cmp(&status_of(right).order()),
        "country" => country_of(left).cmp(&country_of(right)),
        "how" => how_of(left).cmp(&how_of(right)),
        // The rows without a time come last ✓.
        "elapsed" => match (elapsed_of(left), elapsed_of(right)) {
            (Some(left), Some(right)) => left.cmp(&right),
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => Ordering::Equal,
        },
        _ => Ordering::Equal,
    }
}

/// The status of a row.
fn status_of(row: &Row) -> Status {
    row.verdict
        .as_ref()
        .map(|verdict| verdict.status)
        .unwrap_or(Status::Unknown)
}

/// The country a row sees.
fn country_of(row: &Row) -> String {
    row.verdict
        .as_ref()
        .and_then(|verdict| verdict.cc.clone())
        .unwrap_or_default()
}

/// The way a row was judged.
fn how_of(row: &Row) -> String {
    row.verdict
        .as_ref()
        .map(|verdict| verdict.how.name().to_string())
        .unwrap_or_default()
}

/// The time the column shows, for the order of the rows.
///
/// It is the time the connection to the service took ✓; the rows without a
/// time come last ✓.
fn elapsed_of(row: &Row) -> Option<std::time::Duration> {
    row.verdict.as_ref().and_then(|verdict| verdict.handshake)
}

impl TableDelegate for ServiceDelegate {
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
        let service = self.rows[row].service;
        // The tick of the service: it is picked for a check of several of them.
        if key == "pick" {
            let table = cx.entity();
            let id = service.id.to_string();
            let picked = self.picked.contains(&id);
            return super::centered(
                Checkbox::new(SharedString::from(format!("unlock-check-pick-{id}")))
                    .checked(picked)
                    .accessibility_label(format!("选中 {}", service.name))
                    .on_click(move |_checked, window, cx| {
                        table.update(cx, |table: &mut TableState<ServiceDelegate>, cx| {
                            table.delegate_mut().toggle_pick(&id);
                            cx.notify();
                        });
                        // The number of the picked services is on a button of the
                        // page, so the page is told to draw itself again.
                        if let Some(app) = app_entity(window, cx) {
                            app.update(cx, |_app, cx| cx.notify());
                        }
                    })
                    .into_any_element(),
            );
        }
        // The name of the service is written as ordinary text, but clicking it
        // checks that one.
        if key == "name" {
            let button = Button::new(SharedString::from(format!(
                "unlock-check-one-{}",
                service.id
            )))
            .label(service.name.to_string())
            .text()
            .tooltip(format!("检测 {}", service.name))
            .on_click(move |_, window, cx| {
                if let Some(app) = app_entity(window, cx) {
                    app.update(cx, |app, cx| app.start_unlock_check(vec![service], cx));
                }
            });
            return super::centered(button.into_any_element());
        }
        let text = self.cell_text(row, key);
        // The id of the text ✓, so the selection can tell the cells apart ✓.
        let id = format!("unlock-check-cell-{row_ix}-{col_ix}");
        let content = match key {
            // The country is written with the flag of it ✓ — the flag and
            // the name are a box of their own ✓, so the box stands in the
            // middle of the row ✓.
            "country" => {
                let flag = flags::flag(&text, cx);
                crate::pages::components::data_table::cell(
                    format!("{id}-flag"),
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
                            id, text, None,
                        ))
                        .into_any_element(),
                )
            }
            // The verdict is coloured, so it is seen at once.
            "status" => {
                let status = status_of(&self.rows[row]);
                let color = match status {
                    Status::Ok => cx.theme().success,
                    Status::No => cx.theme().danger,
                    // A service that could not be reached and a service that
                    // cannot be judged are both grey: nothing was measured.
                    Status::Unknown | Status::Failed => cx.theme().muted_foreground,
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
            // The delay of the route. A service that is being asked shows a
            // spinner; the time shows up when the service is answered, and
            // only then is the detection of that service done.
            "elapsed" => {
                let asked = self.pending.iter().any(|id| id == service.id);
                match self.rows[row].verdict.as_ref() {
                    Some(verdict) => crate::pages::components::data_table::cell_text(
                        id,
                        text,
                        Some(TextStyleRefinement {
                            font_family: Some(cx.theme().mono_font_family.clone()),
                            color: Some(super::delay_color(
                                verdict.handshake.unwrap_or_default(),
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
