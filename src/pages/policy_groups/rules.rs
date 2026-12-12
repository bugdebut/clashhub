//! The routing rules of the 分流策略 page.
//!
//! A rule matches a request and sends it to a policy group. The rules are
//! tried from the top down, so the order the user arranges them in is the
//! order they are tried in. See <https://wiki.metacubex.one/config/rules/>.

use gpui_kit::base::plot::label::measure_text_width;
use gpui_kit::component::alert::Alert;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::dialog::DialogEntrance;
use gpui_kit::component::empty::{Empty, EmptyDescription, EmptyHeader, EmptyTitle};
use gpui_kit::component::form::{field, Form};
use gpui_kit::component::input::{Input, InputState, Textarea, TextareaState};
use gpui_kit::component::list::ListState;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::searchable_list::{
    SearchableListDelegate as _, SearchableListItem, SearchableVec,
};
use gpui_kit::component::select::{Select, SelectEvent, SelectGroup, SelectState};
use gpui_kit::component::table::{Column, DataTable, TableDelegate, TableState};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, Size, WindowExt as _};
use gpui_kit::prelude::{
    FluentBuilder as _, InteractiveElement as _, StatefulInteractiveElement as _,
};
use gpui_kit::*;

use crate::app::{App, RuntimeCheck};
use crate::features::node_groups::{FALLBACK_EXIT_ID, FALLBACK_EXIT_NAME};
use crate::features::routing_rules::{
    self, RoutingRule, RuleGroup, RuleKind, RuleSet, RuleSetBehavior, RuleSetFormat, RuleSetKind,
};
use crate::pages::components::data_table::{
    cell, cell_text, ShellDelegate, TableColumn, TableControls, TableShell,
};
use crate::pages::components::node_card::soft_tag;
use crate::pages::policy_groups::rule_set_names;
use crate::pages::policy_groups::tree_table::{drop_line, place_of, DragOver};
use crate::pages::settings::app_entity;

/// The drag payload of a rule row.
struct RuleDrag {
    id: String,
    /// The text shown while the row is dragged.
    text: String,
}

/// The card that follows the pointer while a rule is dragged.
struct RuleDragPreview {
    text: String,
}

impl Render for RuleDragPreview {
    fn render(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<RuleDragPreview>,
    ) -> impl IntoElement {
        div()
            .px_3()
            .py_2()
            .rounded(cx.theme().radius)
            .border_1()
            .border_color(cx.theme().primary)
            .bg(cx.theme().background)
            .text_sm()
            // The colour of the text is said out loud ✓: the card is drawn in
            // a window of its own ✓, where the text would have no colour of
            // its own ✓, so in the dark themes it would not be seen ✓.
            .text_color(cx.theme().foreground)
            .child(self.text.clone())
    }
}

/// The routing rules tab: the rules and the button that starts a new one.
pub fn render(app: &App, window: &mut Window, cx: &mut Context<App>) -> Div {
    div()
        .size_full()
        .flex()
        .flex_col()
        .children(app.routing_rules.error.iter().map(|error| {
            Alert::error(SharedString::from("routing-rule-error"), error.clone())
                .banner()
                .on_close(|_, window, cx| {
                    if let Some(app) = app_entity(window, cx) {
                        app.update(cx, |app, _| app.routing_rules.error = None);
                    }
                })
        }))
        .child(page_header(cx))
        .child(rule_list(app, window, cx))
}

/// The header with the button that starts a new rule.
fn page_header(cx: &mut Context<App>) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_3()
        .px_4()
        .py_3()
        .child(
            div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child("规则从上到下匹配，排在前面的优先级更高。"),
        )
        .child(
            Button::new("routing-rule-create")
                .primary()
                .small()
                .label("新建规则")
                .on_click(|_, window: &mut Window, cx: &mut gpui_kit::App| {
                    open_rule_dialog(window, cx, None);
                }),
        )
}

/// The table of the rules, or the empty state.
fn rule_list(app: &App, window: &mut Window, cx: &mut Context<App>) -> AnyElement {
    let rules = &app.routing_rules.rules;
    if rules.is_empty() {
        return div()
            .flex_1()
            .size_full()
            .child(
                Empty::new().header(
                    EmptyHeader::new()
                        .title(EmptyTitle::new().child("还没有路由规则"))
                        .description(
                            EmptyDescription::new()
                                .child("新建一条规则，把匹配到的流量分流到策略组。"),
                        ),
                ),
            )
            .into_any_element();
    }
    let count = rules.len();
    let rows: Vec<RuleRow> = rules
        .iter()
        .enumerate()
        .map(|(index, rule)| RuleRow::new(app, rule, index + 1 < count))
        .collect();
    let table = window.use_keyed_state("routing-rule-table", cx, |window, cx| {
        TableState::new(RuleDelegate::new(), window, cx)
            // The order of the rules is their priority, so the columns do not
            // sort them.
            .sortable(false)
            .row_selectable(true)
            .col_selectable(false)
    });
    table.update(cx, |table, cx| {
        if table.delegate_mut().set_rows(&rows, rules) {
            cx.notify();
        }
    });
    let controls = window.use_keyed_state("routing-rule-table-controls", cx, |window, cx| {
        TableControls::new(window, cx, table.clone(), "routing-rule-table", &[])
    });
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .gap_2()
        .p_3()
        .child(div().flex().items_center().justify_end().child(controls))
        .child(
            div()
                .flex_1()
                .min_h_0()
                .rounded_md()
                .border_1()
                .border_color(cx.theme().border)
                .child(
                    DataTable::new(&table)
                        .stripe(true)
                        .bordered(true)
                        .with_size(Size::Small)
                        .accessibility_label("路由规则"),
                ),
        )
        .into_any_element()
}

/// One rule, as a row of the table.
#[derive(Clone, Debug, PartialEq, Eq)]
struct RuleRow {
    id: String,
    /// The kind the core knows the rule by (`DOMAIN-SUFFIX`).
    kind: String,
    /// What the rule matches.
    content: String,
    /// The name of the group the matched traffic goes to.
    target: String,
    enabled: bool,
    /// Whether the rule matches every request and is not the last one.
    shadowed: bool,
}

impl RuleRow {
    fn new(app: &App, rule: &RoutingRule, not_last: bool) -> Self {
        Self {
            id: rule.id.clone(),
            kind: rule.kind.config_name().to_string(),
            content: if rule.kind.needs_value() {
                rule.value.clone()
            } else {
                "匹配所有请求".to_string()
            },
            target: target_name(app, rule),
            enabled: rule.enabled,
            shadowed: rule.is_catch_all() && not_last,
        }
    }
}

/// The columns of the table of the rules: the key, the name and the width.
const RULE_COLUMNS: [(&str, &str, f32); 4] = [
    ("kind", "类型", 150.),
    ("content", "内容", 360.),
    ("target", "目标", 200.),
    ("state", "状态", 100.),
];

/// The delegate of the table of the rules.
struct RuleDelegate {
    /// All the rows the table has.
    rows: Vec<RuleRow>,
    /// The rules themselves, in the order of the rows, for the menu of a row.
    rules: Vec<RoutingRule>,
    /// The rows that are shown; they are indexes into `rows`.
    visible: Vec<usize>,
    /// The columns, their order and widths, and the filter.
    shell: TableShell,
    /// The row a dragged row is over right now, and where in it the pointer is.
    drag_over: Option<DragOver>,
}

impl RuleDelegate {
    /// A delegate over no rules.
    fn new() -> Self {
        Self {
            rows: Vec::new(),
            rules: Vec::new(),
            visible: Vec::new(),
            drag_over: None,
            shell: TableShell::new(
                RULE_COLUMNS
                    .iter()
                    .map(|(key, name, width)| TableColumn::new(key, name, *width))
                    .collect(),
            ),
        }
    }

    /// Puts the given rows in place of the old ones.
    ///
    /// Answers whether anything changed, so the table is only drawn again when
    /// it has to be.
    fn set_rows(&mut self, rows: &[RuleRow], rules: &[RoutingRule]) -> bool {
        if self.rows == rows && self.rules == rules {
            return false;
        }
        self.rows = rows.to_vec();
        self.rules = rules.to_vec();
        self.rebuild_rows();
        true
    }

    /// The row that is shown at the given place.
    fn row(&self, row_ix: usize) -> Option<&RuleRow> {
        self.visible.get(row_ix).map(|&row| &self.rows[row])
    }

    /// Whether a row is kept by the filter.
    fn keeps(&self, row: &RuleRow) -> bool {
        self.shell.matches(&row.kind)
            || self.shell.matches(&row.content)
            || self.shell.matches(&row.target)
    }

    /// What dragging the row carries, when the row can be dragged.
    ///
    /// A row cannot be dragged while the rows are filtered: the places of the
    /// rows on the screen are not the places of the rules then.
    fn drag_of(&self, row_ix: usize) -> Option<RuleDrag> {
        if !self.shell.keyword().is_empty() {
            return None;
        }
        let row = self.row(row_ix)?;
        Some(RuleDrag {
            id: row.id.clone(),
            text: row.content.clone(),
        })
    }

    /// The cell as the handle of a row that can be dragged: pressing it and
    /// moving starts the drag, and a rule dropped on it takes its place.
    fn draggable(
        &self,
        id: &str,
        row_ix: usize,
        cell: AnyElement,
        cx: &mut Context<TableState<Self>>,
    ) -> AnyElement {
        let Some(drag) = self.drag_of(row_ix) else {
            return cell;
        };
        let target_id = drag.id.clone();
        let text = drag.text.clone();
        let table = cx.entity();
        div()
            .id(SharedString::from(id.to_string()))
            .w_full()
            .h_full()
            .on_drag(drag, move |_drag, _offset, _window, cx| {
                cx.new(|_| RuleDragPreview { text: text.clone() })
            })
            .on_drop(move |drag: &RuleDrag, window, cx| {
                // Where in the row the pointer was when it was let go: the
                // lower half puts the rule after the one it is on.
                let after = table
                    .read(cx)
                    .delegate()
                    .drag_over
                    .is_some_and(|over| over.after);
                table.update(cx, |table, cx| {
                    table.delegate_mut().drag_over = None;
                    cx.notify();
                });
                let Some(app) = app_entity(window, cx) else {
                    return;
                };
                let moved = drag.id.clone();
                let target = target_id.clone();
                app.update(cx, |app, cx| {
                    let place = {
                        let rules = &app.routing_rules.rules;
                        match (
                            rules.iter().position(|rule| rule.id == moved),
                            rules.iter().position(|rule| rule.id == target),
                        ) {
                            (Some(from), Some(to)) => Some(place_of(from, to, after)),
                            _ => None,
                        }
                    };
                    if let Some(place) = place {
                        app.move_routing_rule(&moved, place, cx);
                    }
                });
            })
            .child(cell)
            .into_any_element()
    }
}

impl ShellDelegate for RuleDelegate {
    fn shell(&self) -> &TableShell {
        &self.shell
    }

    fn shell_mut(&mut self) -> &mut TableShell {
        &mut self.shell
    }

    fn rebuild_rows(&mut self) {
        self.visible = self
            .rows
            .iter()
            .enumerate()
            .filter(|(_, row)| self.keeps(row))
            .map(|(ix, _)| ix)
            .collect();
    }
}

impl TableDelegate for RuleDelegate {
    fn columns_count(&self, _: &gpui_kit::App) -> usize {
        self.shell.columns_count()
    }

    fn rows_count(&self, _: &gpui_kit::App) -> usize {
        self.visible.len()
    }

    fn column(&self, col_ix: usize, _: &gpui_kit::App) -> Column {
        self.shell.column(col_ix)
    }

    /// The row: the line that shows where a dragged row goes sits on the edge
    /// of the row the pointer is over.
    fn render_tr(
        &mut self,
        row_ix: usize,
        _window: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> Stateful<Div> {
        let table = cx.entity();
        let mut row = div().id(("routing-rule-row", row_ix)).relative();
        if let Some(over) = self.drag_over.filter(|over| over.row == row_ix) {
            row = row.child(drop_line(over.after, cx));
        }
        row.on_drag_move(move |event: &DragMoveEvent<RuleDrag>, _window, cx| {
            // Every row is asked on every move of the pointer: only the one
            // under the pointer answers, and a row the pointer left takes its
            // line away.
            let inside = DragOver::inside(event);
            let over = DragOver::at(row_ix, event);
            table.update(cx, |table, cx| {
                // The rows under the last one only fill the table: nothing
                // can be dropped there.
                if row_ix >= table.delegate().visible.len() {
                    return;
                }
                let current = table.delegate().drag_over;
                if inside {
                    if current != Some(over) {
                        table.delegate_mut().drag_over = Some(over);
                        cx.notify();
                    }
                } else if current.map(|over| over.row) == Some(row_ix) {
                    table.delegate_mut().drag_over = None;
                    cx.notify();
                }
            });
        })
    }

    /// The menu of a row.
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
        let Some(rule) = self.rules.get(row).cloned() else {
            return menu;
        };
        let enabled = rule.enabled;
        let id = rule.id.clone();
        menu.item(
            PopupMenuItem::new("编辑规则").on_click(move |_, window, cx| {
                open_rule_dialog(window, cx, Some(rule.clone()));
            }),
        )
        .item(
            PopupMenuItem::new(if enabled {
                "停用规则"
            } else {
                "启用规则"
            })
            .on_click({
                let id = id.clone();
                move |_, window, cx| {
                    if let Some(app) = app_entity(window, cx) {
                        app.update(cx, |app, cx| {
                            app.set_routing_rule_enabled(&id, !enabled, cx)
                        });
                    }
                }
            }),
        )
        .item(PopupMenuItem::separator())
        .item(
            PopupMenuItem::new("删除规则").on_click(move |_, window, cx| {
                if let Some(app) = app_entity(window, cx) {
                    app.update(cx, |app, cx| app.delete_routing_rule(&id, cx));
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
        let key = self.shell.key_at(col_ix);
        let id = format!("routing-rule-cell-{row_ix}-{col_ix}");
        let content: AnyElement = match (key, self.row(row_ix)) {
            ("kind", Some(row)) => cell_text(id.clone(), row.kind.clone(), None),
            // The rule is written in lines ✓, so the cell holds a box of its
            // own ✓ — the box stands in the middle of the row ✓.
            ("content", Some(row)) => {
                let mut lines = div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .child(div().text_sm().truncate().child(row.content.clone()));
                if row.shadowed {
                    lines = lines.child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().warning)
                            .child("这条规则匹配所有请求，后面的规则不会生效。"),
                    );
                }
                cell(id.clone(), lines.into_any_element())
            }
            ("target", Some(row)) => cell_text(id.clone(), row.target.clone(), None),
            // The state of the rule is a tag ✓, so the cell holds a box of its
            // own ✓ — the box stands in the middle of the row ✓.
            ("state", Some(row)) => {
                let (color, label) = if row.enabled {
                    (cx.theme().success, "已启用")
                } else {
                    (cx.theme().muted_foreground, "已停用")
                };
                cell(id.clone(), soft_tag(color).child(label).into_any_element())
            }
            _ => div().into_any_element(),
        };
        self.draggable(
            &format!("routing-rule-drag-{row_ix}-{col_ix}"),
            row_ix,
            content,
            cx,
        )
    }

    fn cell_label(&self, row_ix: usize, col_ix: usize, _: &gpui_kit::App) -> Option<SharedString> {
        let row = self.row(row_ix)?;
        let text = self.text_of(row, col_ix);
        (!text.is_empty()).then(|| text.into())
    }

    /// The width the column needs to show its content whole.
    fn fit_column(
        &mut self,
        col_ix: usize,
        window: &mut Window,
        _cx: &mut Context<TableState<Self>>,
    ) -> Option<Pixels> {
        let mut widest = 0.0f32;
        for row_ix in 0..self.visible.len() {
            let Some(row) = self.row(row_ix) else {
                continue;
            };
            let text = self.text_of(row, col_ix);
            widest = widest.max(measure_text_width(&text.into(), px(14.), window));
        }
        let header = self.shell.name_at(col_ix);
        widest = widest.max(measure_text_width(&header.into(), px(14.), window));
        Some(px(widest))
    }
}

impl RuleDelegate {
    /// The text of a cell.
    fn text_of(&self, row: &RuleRow, col_ix: usize) -> String {
        match self.shell.key_at(col_ix) {
            "kind" => row.kind.clone(),
            "content" => row.content.clone(),
            "target" => row.target.clone(),
            "state" => if row.enabled {
                "已启用"
            } else {
                "已停用"
            }
            .to_string(),
            _ => String::new(),
        }
    }
}

/// The name of the group the rule sends its traffic to.
fn target_name(app: &App, rule: &RoutingRule) -> String {
    if rule.target == routing_rules::DIRECT {
        return routing_rules::DIRECT.to_string();
    }
    if rule.target == routing_rules::REJECT {
        return routing_rules::REJECT.to_string();
    }
    if rule.target == FALLBACK_EXIT_ID {
        return FALLBACK_EXIT_NAME.to_string();
    }
    app.policy_groups
        .groups
        .iter()
        .find(|group| group.id == rule.target)
        .map(|group| group.name.clone())
        .unwrap_or_else(|| "已删除的策略组".to_string())
}

/// One rule kind as the picker shows it.
#[derive(Clone)]
struct RuleKindItem {
    kind: RuleKind,
}

impl SearchableListItem for RuleKindItem {
    type Value = RuleKind;

    fn title(&self) -> SharedString {
        self.kind.label().into()
    }

    fn value(&self) -> &Self::Value {
        &self.kind
    }

    /// The search matches the Chinese label, the name the core knows the kind
    /// by (`IP-ASN`) and the group the kind is in.
    fn matches(&self, query: &str) -> bool {
        let query = query.trim().to_lowercase();
        if query.is_empty() {
            return true;
        }
        self.kind
            .search_texts()
            .iter()
            .any(|text| text.to_lowercase().contains(&query))
    }
}

/// The kinds the picker offers, grouped by what they match.
type RuleKindDelegate = SearchableVec<SelectGroup<RuleKindItem>>;

/// The kinds the picker offers, in groups.
fn rule_kind_delegate() -> RuleKindDelegate {
    let groups: Vec<SelectGroup<RuleKindItem>> = RuleGroup::ALL
        .iter()
        .map(|group| {
            SelectGroup::new(group.label()).items(
                RuleKind::ALL
                    .iter()
                    .copied()
                    .filter(|kind| kind.group() == *group)
                    .map(|kind| RuleKindItem { kind }),
            )
        })
        .collect();
    SearchableVec::new(groups)
}

/// The state of the rule editor dialog.
struct RuleEditorState {
    /// The rule being edited; a new rule has no id of its own yet.
    id: String,
    /// What the rule matches.
    kind: RuleKind,
    /// The picker for the kind: a searchable list of the kinds, grouped by
    /// what they match.
    kind_select: Entity<SelectState<RuleKindDelegate>>,
    /// The content the rule matches.
    value: Entity<InputState>,
    /// The names of the rule sets that are in use, offered under the field
    /// that names one ✓.
    rule_set_names: Entity<ListState<rule_set_names::RuleSetNames>>,
    /// Where the rule set of the rule comes from.
    rule_set_kind: RuleSetKind,
    /// What the entries of the rule set are.
    rule_set_behavior: RuleSetBehavior,
    /// The format of the file of the rule set.
    rule_set_format: RuleSetFormat,
    /// The address the rule set is downloaded from.
    rule_set_url: Entity<InputState>,
    /// How often the rule set is updated, in seconds.
    rule_set_interval: Entity<InputState>,
    /// Where the file of the rule set is kept.
    rule_set_path: Entity<InputState>,
    /// The content of the rule set, when it is written in the rule itself.
    rule_set_payload: Entity<TextareaState>,
    /// Whether the rule does not resolve the domain before it matches.
    no_resolve: bool,
    /// Whether the rule matches the source address instead of the target one.
    src: bool,
    /// The proxy group the matched traffic goes to.
    target: String,
    /// The targets the picker offers: the policy groups, the built-in group and
    /// the core's own `DIRECT` and `REJECT`.
    targets: Vec<(String, String)>,
    /// Why the rule could not be saved.
    error: Option<String>,
    /// Whether the core is checking the rule.
    checking: bool,
    /// Keeps the picker listening for the kind the user picks.
    _subscription: Subscription,
}

impl RuleEditorState {
    /// The rule the dialog describes.
    fn rule(&self, cx: &gpui_kit::App) -> RoutingRule {
        let rule_set = RuleSet {
            kind: self.rule_set_kind,
            url: self.rule_set_url.read(cx).value().trim().to_string(),
            behavior: self.rule_set_behavior,
            format: self.rule_set_format,
            interval: self
                .rule_set_interval
                .read(cx)
                .value()
                .trim()
                .parse()
                .unwrap_or_default(),
            path: self.rule_set_path.read(cx).value().trim().to_string(),
            payload: self.rule_set_payload.read(cx).value().to_string(),
        };
        RoutingRule {
            no_resolve: self.no_resolve,
            src: self.src,
            rule_set: (self.kind == RuleKind::RuleSet).then_some(rule_set),
            id: self.id.clone(),
            kind: self.kind,
            value: self.value.read(cx).value().trim().to_string(),
            target: self.target.clone(),
            enabled: true,
            position: 0,
        }
    }
}

/// Opens the rule editor. `rule` is `None` for a new rule.
pub(crate) fn open_rule_dialog(
    window: &mut Window,
    cx: &mut gpui_kit::App,
    rule: Option<RoutingRule>,
) {
    // A new rule has no id of its own yet, so the dialog knows it is new.
    let is_new = rule.is_none();
    let target = rule.unwrap_or_else(|| RoutingRule::new(RuleKind::DomainSuffix, String::new()));
    let key = SharedString::from(format!("routing-rule-editor-{}", target.id));
    let id = target.id.clone();
    let kind = target.kind;
    let value = target.value.clone();
    let rule_target = target.target.clone();
    let no_resolve = target.no_resolve;
    let src = target.src;
    // The settings of the rule set the rule points at.
    let rule_set = target.rule_set.clone().unwrap_or_default();

    // The picker offers the policy groups that exist right now.
    let targets = read_targets(window, cx);
    // The names of the rule sets that are in use ✓ are offered under the
    // field that names one ✓.
    let rule_set_names = rule_set_names::read_names(window, cx);

    window.open_dialog(cx, move |dialog, window, cx| {
        let state = window.use_keyed_state(key.clone(), cx, |window, cx| {
            let value = value.clone();
            // The picker starts on the kind the rule already has.
            let delegate = rule_kind_delegate();
            let selected = delegate.position(&kind);
            let kind_select =
                cx.new(|cx| SelectState::new(delegate, selected, window, cx).searchable(true));
            let _subscription = cx.subscribe(
                &kind_select,
                |state: &mut RuleEditorState, _, event: &SelectEvent<RuleKindDelegate>, cx| {
                    if let SelectEvent::Confirm(Some(kind)) = event {
                        state.kind = *kind;
                        cx.notify();
                    }
                },
            );
            let url = rule_set.url.clone();
            let interval = rule_set.interval.to_string();
            let path = rule_set.path.clone();
            let payload = rule_set.payload.clone();
            let value = cx.new(|cx| InputState::new(window, cx).default_value(value));
            let names = rule_set_names.clone();
            let rule_set_names = cx.new(|cx| {
                ListState::new(
                    rule_set_names::RuleSetNames::new(names, value.clone()),
                    window,
                    cx,
                )
            });
            RuleEditorState {
                id: id.clone(),
                kind,
                kind_select,
                value,
                rule_set_names,
                rule_set_kind: rule_set.kind,
                rule_set_behavior: rule_set.behavior,
                rule_set_format: rule_set.format,
                rule_set_url: cx.new(|cx| InputState::new(window, cx).default_value(url)),
                rule_set_interval: cx.new(|cx| InputState::new(window, cx).default_value(interval)),
                rule_set_path: cx.new(|cx| InputState::new(window, cx).default_value(path)),
                rule_set_payload: cx
                    .new(|cx| TextareaState::new(window, cx).default_value(payload)),
                no_resolve,
                src,
                target: rule_target.clone(),
                targets: targets.clone(),
                error: None,
                checking: false,
                _subscription,
            }
        });

        let error = state.read(cx).error.clone();
        // The state for the close button of the alert ✓, so the alert can be
        // closed without taking the state of the dialog away ✓.
        let close_state = state.clone();
        let kind_select = state.read(cx).kind_select.clone();
        let kind = state.read(cx).kind;
        let value_input = state.read(cx).value.clone();
        // The name of a rule set is the content of the rule ✓, so two rules
        // with the same content ✓ point at the same set ✓.
        let name_taken = {
            let name = value_input.read(cx).value().trim().to_string();
            let id = state.read(cx).id.clone();
            !name.is_empty()
                && app_entity(window, cx)
                    .map(|app| {
                        let app = app.read(cx);
                        app.routing_rules.rules.iter().any(|rule| {
                            rule.id != id
                                && rule.kind == RuleKind::RuleSet
                                && rule.value.trim() == name
                        })
                    })
                    .unwrap_or(false)
        };
        let no_resolve = state.read(cx).no_resolve;
        let src = state.read(cx).src;
        let target_button = target_picker(&state, cx);
        // The settings of the rule set ✓, which a rule of the kind 规则集
        // points at ✓.
        let rule_set_fields = rule_set_fields(&state, cx);

        dialog
            .title(if is_new {
                "新建规则"
            } else {
                "编辑规则"
            })
            .w(px(620.0))
            .centered()
            .entrance(DialogEntrance::Fade)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(
                        Form::new()
                            .label_layout(Axis::Horizontal)
                            .label_width(px(96.0))
                            .children([
                                field().label("规则类型").child(
                                    Select::new(&kind_select)
                                        .search_placeholder("搜索类型")
                                        .accessibility_label("规则类型")
                                        .w_full(),
                                ),
                                field().label("目标策略组").child(target_button),
                            ]),
                    )
                    .when(kind.needs_value(), |this| {
                        this.child(
                            Form::new()
                                .label_layout(Axis::Horizontal)
                                .label_width(px(96.0))
                                .children([field()
                                    .label("匹配内容")
                                    .child({
                                        // The names of the rule sets that are
                                        // in use ✓ are offered under the field
                                        // ✓, so the user picks one ✓ instead
                                        // of typing the name exactly ✓.
                                        let input =
                                            Input::new(&value_input).aria_label("匹配内容");
                                        if kind == RuleKind::RuleSet {
                                            let names =
                                                state.read(cx).rule_set_names.clone();
                                            input.list(&names)
                                        } else {
                                            input
                                        }
                                    })]),
                        )
                            // Two rules with the same name point at the same
                            // set ✓, so the runtime writes it once ✓.
                            .when(kind == RuleKind::RuleSet && name_taken, |this| {
                                this.child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().warning)
                                        .child("已经有别的规则用这个名字了：它们指着同一个规则集，内核只存一份。"),
                                )
                            })
                    })
                    .when(kind == RuleKind::RuleSet, |this| {
                        this.child(rule_set_fields)
                    })
                    .when(kind.is_target_address(), |this| {
                        this.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_2()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child("附加参数"),
                                )
                                .child(
                                    Form::new()
                                        .label_layout(Axis::Horizontal)
                                        .label_width(px(96.0))
                                        .children([
                                            field().label("不解析域名").child(
                                                Checkbox::new("routing-rule-no-resolve")
                                                    .checked(no_resolve)
                                                    .accessibility_label("不解析域名")
                                                    .on_click({
                                                        let state = state.clone();
                                                        move |checked, _, cx| {
                                                            state.update(cx, |state, cx| {
                                                                state.no_resolve = *checked;
                                                                cx.notify();
                                                            });
                                                        }
                                                    }),
                                            ),
                                            field().label("匹配来源 IP").child(
                                                Checkbox::new("routing-rule-src")
                                                    .checked(src)
                                                    .accessibility_label("匹配来源 IP")
                                                    .on_click({
                                                        let state = state.clone();
                                                        move |checked, _, cx| {
                                                            state.update(cx, |state, cx| {
                                                                state.src = *checked;
                                                                // The core turns the
                                                                // no-resolve on with
                                                                // the src ✓.
                                                                if *checked {
                                                                    state.no_resolve = true;
                                                                }
                                                                cx.notify();
                                                            });
                                                        }
                                                    }),
                                            ),
                                        ]),
                                ),
                        )
                    })
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(kind.value_hint()),
                    )
                    .children(error.map(|error| {
                        Alert::error(SharedString::from("routing-rule-editor-error"), error)
                            .banner()
                            .on_close(move |_, _, cx| {
                                close_state.update(cx, |state, _| state.error = None);
                            })
                    })),
            )
            .footer(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("routing-rule-editor-cancel")
                            .label("取消")
                            .on_click(|_, window, cx| {
                                window.defer(cx, |window, cx| window.close_dialog(cx));
                            }),
                    )
                    .child(
                        Button::new("routing-rule-editor-save")
                            .primary()
                            .label(if state.read(cx).checking {
                                "校验中…"
                            } else {
                                "保存"
                            })
                            .disabled(state.read(cx).checking)
                            .on_click({
                                let state = state.clone();
                                move |_, window, cx| {
                                    let rule = state.read(cx).rule(cx);
                                    match routing_rules::validate(&rule) {
                                        Ok(()) => {
                                            let state = state.clone();
                                            // The core checks the change before it
                                            // is written, so the dialog waits.
                                            state.update(cx, |state, _| {
                                                state.checking = true;
                                                state.error = None;
                                            });
                                            // The dialog is closed when the check
                                            // passed, so the window is needed
                                            // after the check is done.
                                            let handle = window.window_handle();
                                            if let Some(app) = app_entity(window, cx) {
                                                app.update(cx, |app, cx| {
                                                    app.save_routing_rule(
                                                        rule,
                                                        move |cx, result| match result {
                                                            RuntimeCheck::Saved => {
                                                                let _ = handle.update(
                                                                    cx,
                                                                    |_, window, cx| {
                                                                        window.close_dialog(cx)
                                                                    },
                                                                );
                                                            }
                                                            RuntimeCheck::Refused(reason) => {
                                                                state.update(cx, |state, _| {
                                                                    state.checking = false;
                                                                    state.error = Some(reason);
                                                                });
                                                            }
                                                        },
                                                        cx,
                                                    )
                                                });
                                            }
                                        }
                                        Err(reason) => {
                                            state.update(cx, |state, _| {
                                                state.error = Some(reason);
                                            });
                                        }
                                    }
                                }
                            }),
                    ),
            )
    });
}

/// The targets the picker offers: the policy groups, the built-in exit group
/// 漏网之鱼 and the core's own `DIRECT` and `REJECT`.
fn read_targets(window: &mut Window, cx: &mut gpui_kit::App) -> Vec<(String, String)> {
    let Some(app) = app_entity(window, cx) else {
        return Vec::new();
    };
    let app = app.read(cx);
    let mut targets: Vec<(String, String)> = app
        .policy_groups
        .groups
        .iter()
        .map(|group| (group.id.clone(), group.name.clone()))
        .collect();
    targets.push((FALLBACK_EXIT_ID.to_string(), FALLBACK_EXIT_NAME.to_string()));
    targets.push((
        routing_rules::DIRECT.to_string(),
        routing_rules::DIRECT.to_string(),
    ));
    targets.push((
        routing_rules::REJECT.to_string(),
        routing_rules::REJECT.to_string(),
    ));
    targets
}

/// The settings of the rule set a rule points at.
///
/// The rule set is a part of the rule ✓, so its settings are edited here ✓:
/// where it comes from ✓, what is in it ✓, how often it is updated ✓.
fn rule_set_fields(state: &Entity<RuleEditorState>, cx: &mut gpui_kit::App) -> impl IntoElement {
    let kind = state.read(cx).rule_set_kind;
    let url = state.read(cx).rule_set_url.clone();
    let interval = state.read(cx).rule_set_interval.clone();
    let path = state.read(cx).rule_set_path.clone();
    let payload = state.read(cx).rule_set_payload.clone();
    let kind_button = rule_set_kind_picker(state, cx);
    let behavior_button = rule_set_behavior_picker(state, cx);
    let format_button = rule_set_format_picker(state, cx);

    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child("规则集"),
        )
        .child(
            Form::new()
                .label_layout(Axis::Horizontal)
                .label_width(px(96.0))
                .children([
                    field().label("类型").child(kind_button),
                    field().label("行为").child(behavior_button),
                    field().label("格式").child(format_button),
                ]),
        )
        .when(kind.needs_url(), |this| {
            this.child(
                Form::new()
                    .label_layout(Axis::Horizontal)
                    .label_width(px(96.0))
                    .children([field()
                        .label("下载地址")
                        .child(Input::new(&url).aria_label("规则集的下载地址").w_full())]),
            )
        })
        .child(
            Form::new()
                .label_layout(Axis::Horizontal)
                .label_width(px(96.0))
                .children([
                    field().label("更新间隔").child(
                        Input::new(&interval)
                            .aria_label("规则集的更新间隔")
                            .w_full(),
                    ),
                    field()
                        .label("路径")
                        .child(Input::new(&path).aria_label("规则集的路径").w_full()),
                ]),
        )
        .when(kind == RuleSetKind::Inline, |this| {
            this.child(
                Form::new()
                    .label_layout(Axis::Horizontal)
                    .label_width(px(96.0))
                    .children([field().label("内容").child(
                        Textarea::new(&payload)
                            .aria_label("规则集的内容")
                            .w_full()
                            .h(px(120.)),
                    )]),
            )
        })
}

/// A button that picks one of the options of a list.
fn option_button(
    id: &'static str,
    label: String,
    options: Vec<(&'static str, bool)>,
    state: Entity<RuleEditorState>,
    pick: fn(&mut RuleEditorState, usize),
) -> impl IntoElement {
    Button::new(id)
        .label(label)
        .dropdown_caret(true)
        .dropdown_menu(move |mut menu, _, _| {
            for (index, (name, checked)) in options.iter().enumerate() {
                let state = state.clone();
                menu = menu.item(PopupMenuItem::new(*name).checked(*checked).on_click(
                    move |_, _, cx| {
                        state.update(cx, |state, _| pick(state, index));
                    },
                ));
            }
            menu
        })
}

/// The picker for where the rule set comes from.
fn rule_set_kind_picker(
    state: &Entity<RuleEditorState>,
    cx: &mut gpui_kit::App,
) -> impl IntoElement {
    let kind = state.read(cx).rule_set_kind;
    let options: Vec<(&'static str, bool)> = RuleSetKind::ALL
        .iter()
        .map(|option| (option.label(), *option == kind))
        .collect();
    option_button(
        "routing-rule-set-kind",
        kind.label().to_string(),
        options,
        state.clone(),
        |state, index| state.rule_set_kind = RuleSetKind::ALL[index],
    )
}

/// The picker for what the entries of the rule set are.
fn rule_set_behavior_picker(
    state: &Entity<RuleEditorState>,
    cx: &mut gpui_kit::App,
) -> impl IntoElement {
    let behavior = state.read(cx).rule_set_behavior;
    let options: Vec<(&'static str, bool)> = RuleSetBehavior::ALL
        .iter()
        .map(|option| (option.label(), *option == behavior))
        .collect();
    option_button(
        "routing-rule-set-behavior",
        behavior.label().to_string(),
        options,
        state.clone(),
        |state, index| state.rule_set_behavior = RuleSetBehavior::ALL[index],
    )
}

/// The picker for the format of the file of the rule set.
fn rule_set_format_picker(
    state: &Entity<RuleEditorState>,
    cx: &mut gpui_kit::App,
) -> impl IntoElement {
    let format = state.read(cx).rule_set_format;
    let options: Vec<(&'static str, bool)> = RuleSetFormat::ALL
        .iter()
        .map(|option| (option.label(), *option == format))
        .collect();
    option_button(
        "routing-rule-set-format",
        format.label().to_string(),
        options,
        state.clone(),
        |state, index| state.rule_set_format = RuleSetFormat::ALL[index],
    )
}

/// The picker for the group the matched traffic goes to.
fn target_picker(state: &Entity<RuleEditorState>, cx: &mut gpui_kit::App) -> impl IntoElement {
    let current = state.read(cx).target.clone();
    let targets = state.read(cx).targets.clone();
    let label = targets
        .iter()
        .find(|(id, _)| *id == current)
        .map(|(_, name)| name.clone())
        .unwrap_or_else(|| "请选择".to_string());
    Button::new("routing-rule-target")
        .label(label)
        .dropdown_caret(true)
        .dropdown_menu({
            let state = state.clone();
            let current = current.clone();
            move |mut menu, _, _| {
                for (id, name) in targets.clone() {
                    let checked = id == current;
                    let state = state.clone();
                    let id = id.clone();
                    menu = menu.item(PopupMenuItem::new(name).checked(checked).on_click(
                        move |_, _, cx| {
                            state.update(cx, |state, _| state.target = id.clone());
                        },
                    ));
                }
                menu
            }
        })
}

#[cfg(test)]
mod tests {
    // The parent's glob import brings in `gpui_kit::*`, whose `test` module
    // shadows the built-in `#[test]` attribute, so the imports are explicit.
    use super::{RuleDelegate, RuleRow};
    use crate::pages::components::data_table::ShellDelegate as _;

    fn row(id: &str, kind: &str, content: &str, target: &str) -> RuleRow {
        RuleRow {
            id: id.to_string(),
            kind: kind.to_string(),
            content: content.to_string(),
            target: target.to_string(),
            enabled: true,
            shadowed: false,
        }
    }

    fn delegate() -> RuleDelegate {
        let mut delegate = RuleDelegate::new();
        let rows = vec![
            row("r1", "DOMAIN-SUFFIX", "google.com", "媒体"),
            row("r2", "GEOIP", "CN", "国内网站"),
        ];
        delegate.set_rows(&rows, &[]);
        delegate
    }

    #[test]
    fn the_table_has_a_column_for_every_thing_a_rule_shows() {
        let delegate = RuleDelegate::new();
        assert_eq!(delegate.shell().columns_count(), 4);
        assert_eq!(delegate.shell().key_at(0), "kind");
        assert_eq!(delegate.shell().name_at(1), "内容");
        assert_eq!(delegate.shell().name_at(2), "目标");
        assert_eq!(delegate.shell().name_at(3), "状态");
    }

    #[test]
    fn a_keyword_keeps_the_rows_that_hold_it() {
        let mut delegate = delegate();
        assert_eq!(delegate.visible.len(), 2);
        delegate.shell_mut().set_keyword("google");
        delegate.rebuild_rows();
        assert_eq!(delegate.visible.len(), 1);
    }

    #[test]
    fn a_row_can_be_dragged_unless_the_rows_are_filtered() {
        let mut delegate = delegate();
        assert!(delegate.drag_of(0).is_some());
        delegate.shell_mut().set_keyword("CN");
        delegate.rebuild_rows();
        assert!(delegate.drag_of(0).is_none());
    }
}
