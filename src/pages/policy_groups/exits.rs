//! The 出口分组 tab of the 分流策略 page: the groups of nodes the traffic
//! leaves through.
//!
//! The groups are the exit layer of the traffic: a routing rule picks a policy
//! group, and the policy group picks an exit group (or the built-in 漏网之鱼).
//! A group holds conditions that look at the node name, the protocol or the
//! subscription, and the groups are chosen by the conditions.
//!
//! The tab shows a tree of the groups on the left and the nodes of the picked
//! group on the right. The built-in group 漏网之鱼 catches every node; it is not
//! stored and is edited from the 策略组 tab.

use std::rc::Rc;

use gpui_kit::base::StyledExt as _;
use gpui_kit::component::alert::Alert;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::combobox::{Combobox, ComboboxEvent, ComboboxState};
use gpui_kit::component::dialog::DialogEntrance;
use gpui_kit::component::form::{field, Form};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::searchable_list::{
    SearchableListDelegate as _, SearchableListItem, SearchableVec,
};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, IndexPath, Sizable as _, WindowExt as _,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::{App, RuntimeCheck};
use crate::features::node_groups::{
    self, Combinator, Condition, ConditionField, ConditionOperator, GroupKind, GroupParams,
    LoadBalanceStrategy, NodeGroup,
};
use crate::features::policy_groups;
use crate::pages::components::icon_picker::{group_icon_sized, icon_field};
use crate::pages::policy_groups::tree_table::{self, Owner, RowOrder};
use crate::pages::settings::app_entity;

/// The 出口分组 tab: the tree of the groups on the left and the nodes of the
/// picked group on the right.
pub fn render(app: &App, window: &mut Window, cx: &mut Context<App>) -> Div {
    div()
        .size_full()
        .flex()
        .flex_col()
        .children(app.node_groups.error.iter().map(|error| {
            Alert::error(SharedString::from("exit-group-error"), error.clone())
                .banner()
                .on_close(|_, window, cx| {
                    if let Some(app) = app_entity(window, cx) {
                        app.update(cx, |app, _| app.node_groups.error = None);
                    }
                })
        }))
        .children(app.node_groups.notice.iter().map(|notice| {
            Alert::info(SharedString::from("exit-group-notice"), notice.clone())
                .banner()
                .on_close(|_, window, cx| {
                    if let Some(app) = app_entity(window, cx) {
                        app.update(cx, |app, _| app.node_groups.notice = None);
                    }
                })
        }))
        .child(page_header(app, cx))
        .child(tree_and_table(app, window, cx))
}

/// The exit group the tree has picked, when one is picked.
fn picked_group(app: &App) -> Option<String> {
    app.node_groups
        .tree_selected
        .as_deref()
        .and_then(|id| id.split('@').next().unwrap_or(id).strip_prefix("exit:"))
        .map(str::to_string)
}

/// The header with the buttons of the tab.
fn page_header(app: &App, cx: &mut Context<App>) -> Div {
    let selected = app.node_groups.selected.len();
    let picked = picked_group(app);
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
                .child("左边选一个出口分组，右边列出它的节点；选「全部分组」可以勾选几个分组，一起加进策略组。右键点树节点可以编辑、禁用、排序或删除。"),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    Button::new("exit-group-speed")
                        .small()
                        // The button says so while the group is being tested.
                        // A turning spinner is not used here: it would have the
                        // whole tab drawn again with every frame, and this tab
                        // takes a while to draw.
                        .label(if app.node_groups.testing.as_deref() == picked.as_deref() {
                            "测试中…"
                        } else {
                            "测试延迟"
                        })
                        .disabled(picked.is_none() || app.node_groups.testing.is_some())
                        .on_click({
                            let picked = picked.clone();
                            move |_, window: &mut Window, cx: &mut gpui_kit::App| {
                                let (Some(id), Some(app)) = (picked.clone(), app_entity(window, cx))
                                else {
                                    return;
                                };
                                app.update(cx, |app, cx| app.measure_group_latency(id, cx));
                            }
                        }),
                )
                .child(
                    Button::new("exit-group-add-to-policy")
                        .small()
                        .label(format!("添加到策略组…（{selected}）"))
                        .disabled(selected == 0)
                        .on_click(|_, window: &mut Window, cx: &mut gpui_kit::App| {
                            open_add_to_policy_dialog(window, cx);
                        }),
                )
                .child(
                    Button::new("exit-group-clear-selection")
                        .ghost()
                        .small()
                        .label("取消选择")
                        .disabled(selected == 0)
                        .on_click(|_, window: &mut Window, cx: &mut gpui_kit::App| {
                            if let Some(app) = app_entity(window, cx) {
                                app.update(cx, |app, cx| app.clear_exit_group_selection(cx));
                            }
                        }),
                )
                .child(
                    Button::new("exit-group-import-presets")
                        .small()
                        .label("导入预置分组")
                        .on_click(|_, window: &mut Window, cx: &mut gpui_kit::App| {
                            if let Some(app) = app_entity(window, cx) {
                                app.update(cx, |app, cx| app.import_exit_group_presets(cx));
                            }
                        }),
                )
                .child(
                    Button::new("exit-group-create")
                        .primary()
                        .small()
                        .label("新建出口分组")
                        .on_click(|_, window: &mut Window, cx: &mut gpui_kit::App| {
                            open_group_dialog(window, cx, None);
                        }),
                ),
        )
}

/// The tree of the exit groups and the table of what the picked one holds.
fn tree_and_table(app: &App, window: &mut Window, cx: &mut Context<App>) -> AnyElement {
    let nodes = tree_table::exit_tree_nodes(
        &app.node_groups.groups,
        &app.node_groups.members,
        &app.policy_groups.selections,
    );
    let selection = tree_table::settled_selection(app.node_groups.tree_selected.as_deref(), &nodes);
    let rows = tree_table::rows_for_selection(
        selection.as_deref(),
        &app.policy_groups.groups,
        app.policy_groups.fallback.as_ref(),
        &app.node_groups.groups,
        &app.node_groups.members,
        &app.nodes,
    );
    let (owner, order, empty) = match selection.as_deref() {
        Some(tree_table::EXIT_ALL_ID) => (None, RowOrder::ExitGroups, "还没有出口分组"),
        Some(id) => match id
            .split('@')
            .next()
            .unwrap_or(id)
            .strip_prefix("exit:")
            .and_then(|id| app.node_groups.groups.iter().find(|group| group.id == id))
        {
            Some(group) => (
                Some(Owner {
                    name: group.name.clone(),
                    kind: group.kind,
                    manual_nodes: !group.nodes.is_empty(),
                }),
                RowOrder::None,
                "这个出口分组没有节点",
            ),
            None => (None, RowOrder::None, "在左边选一个分组"),
        },
        None => (None, RowOrder::None, "在左边选一个分组"),
    };
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .child(tree_table::tree_panel(
            window,
            cx,
            "exit-tree",
            false,
            Rc::new(tree_menu),
            &nodes,
            selection.as_deref(),
        ))
        .child(tree_table::member_panel(
            app,
            window,
            cx,
            "exit-member-table",
            "exit-member-controls",
            &rows,
            owner,
            order,
            empty,
        ))
        .into_any_element()
}

/// The menu of a node of the tree.
fn tree_menu(
    id: &str,
    menu: PopupMenu,
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    let Some(app) = app_entity(window, cx) else {
        return menu;
    };
    let Some(group_id) = id.strip_prefix("exit:") else {
        return menu;
    };
    let group_id = group_id.to_string();
    let found = {
        let app = app.read(cx);
        app.node_groups
            .groups
            .iter()
            .position(|group| group.id == group_id)
            .map(|index| {
                (
                    index,
                    app.node_groups.groups[index].clone(),
                    app.node_groups.groups.len(),
                )
            })
    };
    let Some((index, group, count)) = found else {
        return menu;
    };
    let enabled = group.enabled;
    let mut menu = menu
        .item(PopupMenuItem::new("编辑出口分组").on_click({
            let group = group.clone();
            move |_, window, cx| open_group_dialog(window, cx, Some(group.clone()))
        }))
        // The group is tested as a group ✓.
        .item(tree_table::test_group_item(&group_id))
        .item(
            PopupMenuItem::new(if enabled {
                "禁用出口分组"
            } else {
                "启用出口分组"
            })
            .on_click({
                let group_id = group_id.clone();
                move |_, window, cx| {
                    if let Some(app) = app_entity(window, cx) {
                        app.update(cx, |app, cx| {
                            app.set_node_group_enabled(&group_id, !enabled, cx)
                        });
                    }
                }
            }),
        );
    if index > 0 {
        menu = menu.item(PopupMenuItem::new("上移").on_click({
            let group_id = group_id.clone();
            move |_, window, cx| {
                if let Some(app) = app_entity(window, cx) {
                    app.update(cx, |app, cx| app.move_node_group(&group_id, index - 1, cx));
                }
            }
        }));
    }
    if index + 1 < count {
        menu = menu.item(PopupMenuItem::new("下移").on_click({
            let group_id = group_id.clone();
            move |_, window, cx| {
                if let Some(app) = app_entity(window, cx) {
                    app.update(cx, |app, cx| app.move_node_group(&group_id, index + 1, cx));
                }
            }
        }));
    }
    menu.item(PopupMenuItem::separator())
        .item(
            PopupMenuItem::new("删除出口分组").on_click(move |_, window, cx| {
                if let Some(app) = app_entity(window, cx) {
                    app.update(cx, |app, cx| app.delete_node_group(&group_id, cx));
                }
            }),
        )
}

/// One row of the condition editor.
struct ConditionRow {
    field: ConditionField,
    operator: ConditionOperator,
    value: Entity<InputState>,
}

impl ConditionRow {
    fn new(window: &mut Window, cx: &mut Context<GroupEditorState>, field: ConditionField) -> Self {
        let value = cx.new(|cx| InputState::new(window, cx).default_value(""));
        Self {
            field,
            operator: field.operators()[0],
            value,
        }
    }

    /// The condition this row describes.
    fn condition(&self, cx: &gpui_kit::App) -> Condition {
        Condition {
            field: self.field,
            operator: self.operator,
            value: self.value.read(cx).value().to_string(),
        }
    }
}

/// The state of the exit group editor dialog.
struct GroupEditorState {
    /// The group being edited; a new group has an empty name.
    id: String,
    name: Entity<InputState>,
    combinator: Combinator,
    conditions: Vec<ConditionRow>,
    /// The strategy of the proxy group the core builds.
    kind: GroupKind,
    /// The nodes the user picked by hand.
    nodes: Vec<String>,
    /// The picker of the nodes.
    node_picker: Entity<ComboboxState<SearchableVec<NodeOption>>>,
    /// The health check URL of the proxy group.
    url: Entity<InputState>,
    /// The health check interval in seconds.
    interval: Entity<InputState>,
    /// The delay a node must beat before the group switches.
    tolerance: Entity<InputState>,
    /// Whether the health check waits until the group is used.
    lazy: bool,
    /// How a load balancing group spreads the traffic.
    strategy: LoadBalanceStrategy,
    /// The address of the icon of the group, if it has one.
    icon: Option<String>,
    /// The nodes the user picked by hand.
    _node_subscription: gpui_kit::Subscription,
    /// Why the group could not be saved.
    error: Option<String>,
    /// Whether the core is checking the group.
    checking: bool,
}

impl GroupEditorState {
    /// The group the dialog describes.
    fn group(&self, cx: &gpui_kit::App) -> NodeGroup {
        let number = |input: &Entity<InputState>, fallback: u64| {
            input
                .read(cx)
                .value()
                .trim()
                .parse::<u64>()
                .unwrap_or(fallback)
        };
        NodeGroup {
            id: self.id.clone(),
            name: self.name.read(cx).value().to_string(),
            combinator: self.combinator,
            conditions: self
                .conditions
                .iter()
                .map(|row| row.condition(cx))
                .collect(),
            enabled: true,
            position: 0,
            nodes: self.nodes.clone(),
            kind: self.kind,
            params: GroupParams {
                url: self.url.read(cx).value().trim().to_string(),
                interval: number(&self.interval, 300),
                tolerance: number(&self.tolerance, 50),
                lazy: self.lazy,
                strategy: self.strategy,
            },
            icon: self.icon.clone(),
        }
    }
}

/// One node in the picker of the nodes.
#[derive(Clone, Debug)]
struct NodeOption {
    /// The name of the node in the runtime configuration.
    name: String,
}

impl SearchableListItem for NodeOption {
    type Value = String;

    fn title(&self) -> SharedString {
        SharedString::from(self.name.clone())
    }

    fn value(&self) -> &Self::Value {
        &self.name
    }
}

/// The nodes the program knows, by the name the runtime configuration uses.
fn app_nodes(window: &mut Window, cx: &mut gpui_kit::App) -> Vec<String> {
    let Some(app) = crate::pages::settings::app_entity(window, cx) else {
        return Vec::new();
    };
    app.read(cx)
        .nodes
        .iter()
        .map(|node| node.runtime_name.clone())
        .collect()
}

/// The picker of the nodes the group holds by hand.
fn node_picker_view(state: &Entity<GroupEditorState>, cx: &mut gpui_kit::App) -> impl IntoElement {
    let picker = state.read(cx).node_picker.clone();
    Combobox::new(&picker)
        .placeholder("手动指定节点")
        .search_placeholder("搜索节点")
        // What the user typed is highlighted in the list ✓.
        .highlight_matches(true)
        .menu_width(px(320.))
        .cleanable(true)
        .w(px(360.))
}

/// Opens the exit group editor. `group` is `None` for a new group.
/// The state of the dialog that adds exit groups to policy groups ✓.
struct AddToPolicyState {
    /// The policy groups that are ticked ✓.
    picked: Vec<String>,
}

/// Opens the dialog that adds the ticked exit groups to policy groups ✓.
fn open_add_to_policy_dialog(window: &mut Window, cx: &mut gpui_kit::App) {
    let key = SharedString::from("exit-group-add-to-policy");
    window.open_dialog(cx, move |dialog, window, cx| {
        let state = window.use_keyed_state(key.clone(), cx, |_, _| AddToPolicyState {
            picked: Vec::new(),
        });
        // The name and the icon of every policy group the exit groups can go
        // into.
        let groups: Vec<(String, String, Option<String>)> = app_entity(window, cx)
            .map(|app| {
                app.read(cx)
                    .policy_groups
                    .groups
                    .iter()
                    // The built-in group holds the exit groups itself ✓.
                    .filter(|group| !policy_groups::is_default_group(group))
                    .map(|group| (group.id.clone(), group.name.clone(), group.icon.clone()))
                    .collect()
            })
            .unwrap_or_default();
        let picked = state.read(cx).picked.clone();
        let rows: Vec<AnyElement> = if groups.is_empty() {
            vec![div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child("还没有策略组")
                .into_any_element()]
        } else {
            groups
                .iter()
                .map(|(id, name, icon)| {
                    let ticked = picked.contains(id);
                    let row_state = state.clone();
                    let row_id = id.clone();
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .px_3()
                        .py_1()
                        .child(
                            Checkbox::new(SharedString::from(format!("add-to-policy-{id}")))
                                .checked(ticked)
                                .accessibility_label(format!("选中 {name}"))
                                .on_click(move |_, _, cx| {
                                    row_state.update(cx, |state, _| {
                                        if let Some(place) =
                                            state.picked.iter().position(|picked| *picked == row_id)
                                        {
                                            state.picked.remove(place);
                                        } else {
                                            state.picked.push(row_id.clone());
                                        }
                                    });
                                }),
                        )
                        // The icon of the policy group, the way the tree and
                        // the table show it.
                        .child(match group_icon_sized(icon.as_deref(), 18., cx) {
                            Some(image) => image,
                            None => div().size(px(18.)).into_any_element(),
                        })
                        .child(div().text_sm().truncate().child(name.clone()))
                        .into_any_element()
                })
                .collect()
        };
        dialog
            .title("添加到策略组")
            .w(px(520.0))
            .centered()
            .entrance(DialogEntrance::Fade)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .max_h(px(420.0))
                    .overflow_y_scrollbar()
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child("把勾选的出口分组加进这些策略组。"),
                    )
                    .children(rows),
            )
            .footer(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(Button::new("exit-group-add-cancel").label("取消").on_click(
                        |_, window, cx| {
                            window.defer(cx, |window, cx| window.close_dialog(cx));
                        },
                    ))
                    .child(
                        Button::new("exit-group-add-confirm")
                            .primary()
                            .label(format!("添加（{}）", picked.len()))
                            .disabled(picked.is_empty())
                            .on_click({
                                let state = state.clone();
                                move |_, window, cx| {
                                    let groups = state.read(cx).picked.clone();
                                    if let Some(app) = app_entity(window, cx) {
                                        let exits = app.read(cx).node_groups.selected.clone();
                                        app.update(cx, |app, cx| {
                                            app.add_exits_to_policy_groups(&exits, &groups, cx);
                                        });
                                    }
                                    window.defer(cx, |window, cx| window.close_dialog(cx));
                                }
                            }),
                    ),
            )
    });
}

pub(super) fn open_group_dialog(
    window: &mut Window,
    cx: &mut gpui_kit::App,
    group: Option<NodeGroup>,
) {
    // A new group has no id of its own yet, so the dialog knows it is new.
    let is_new = group.is_none();
    let target = group.unwrap_or_else(|| NodeGroup::new(String::new()));
    let key = SharedString::from(format!("exit-group-editor-{}", target.id));
    let id = target.id.clone();
    let name = target.name.clone();
    let combinator = target.combinator;
    let conditions = target.conditions.clone();
    let kind = target.kind;
    let params = target.params.clone();
    let icon = target.icon.clone();
    // The nodes the user can pick by hand.
    let nodes = app_nodes(window, cx);
    let picked = target.nodes.clone();

    window.open_dialog(cx, move |dialog, window, cx| {
        let state = window.use_keyed_state(key.clone(), cx, |window, cx| {
            let mut rows = Vec::new();
            for condition in conditions.iter() {
                let value = condition.value.clone();
                rows.push(ConditionRow {
                    field: condition.field,
                    operator: condition.operator,
                    value: cx.new(|cx| InputState::new(window, cx).default_value(value)),
                });
            }
            if rows.is_empty() {
                rows.push(ConditionRow::new(window, cx, ConditionField::Name));
            }
            // The picker of the nodes: the user picks the nodes the group
            // holds by hand.
            let items = SearchableVec::new(
                nodes
                    .iter()
                    .map(|name| NodeOption { name: name.clone() })
                    .collect::<Vec<_>>(),
            );
            let picked_paths: Vec<IndexPath> = picked
                .iter()
                .filter_map(|name| items.position(name))
                .collect();
            let node_picker = cx.new(|cx| {
                ComboboxState::new(items, picked_paths, window, cx)
                    .searchable(true)
                    .multiple(true)
            });
            let name = name.clone();
            let url = params.url.clone();
            let interval = params.interval.to_string();
            let tolerance = params.tolerance.to_string();
            GroupEditorState {
                id: id.clone(),
                name: cx.new(|cx| InputState::new(window, cx).default_value(name)),
                combinator,
                conditions: rows,
                kind,
                nodes: picked.clone(),
                _node_subscription: {
                    let node_picker = node_picker.clone();
                    cx.subscribe_in(
                        &node_picker,
                        window,
                        move |state: &mut GroupEditorState,
                              _picker,
                              event: &ComboboxEvent<SearchableVec<NodeOption>>,
                              _window,
                              cx| {
                            if !matches!(event, ComboboxEvent::Change(_)) {
                                return;
                            }
                            // The event says which nodes are picked ✓, so the
                            // group holds exactly those ✓.
                            let names: Vec<String> = match event {
                                ComboboxEvent::Change(names) | ComboboxEvent::Confirm(names) => {
                                    names.clone()
                                }
                            };
                            state.nodes = names;
                            cx.notify();
                        },
                    )
                },
                node_picker,
                url: cx.new(|cx| InputState::new(window, cx).default_value(url)),
                interval: cx.new(|cx| InputState::new(window, cx).default_value(interval)),
                tolerance: cx.new(|cx| InputState::new(window, cx).default_value(tolerance)),
                lazy: params.lazy,
                strategy: params.strategy,
                icon: icon.clone(),
                error: None,
                checking: false,
            }
        });

        let rows = condition_rows(&state, cx);
        let error = state.read(cx).error.clone();
        // The state for the close button of the alert ✓, so the alert can be
        // closed without taking the state of the dialog away ✓.
        let close_state = state.clone();
        let name_input = state.read(cx).name.clone();
        let combinator_button = combinator_picker(&state, cx);
        let kind_button = kind_picker(&state, cx);
        let kind = state.read(cx).kind;
        let icon_button = icon_button(&state, cx);
        let strategy_button = strategy_picker(&state, cx);
        let url_input = state.read(cx).url.clone();
        let interval_input = state.read(cx).interval.clone();
        let tolerance_input = state.read(cx).tolerance.clone();
        let lazy = state.read(cx).lazy;

        dialog
            .title(if is_new {
                "新建出口分组"
            } else {
                "编辑出口分组"
            })
            .w(px(680.0))
            .centered()
            .entrance(DialogEntrance::Fade)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    // The dialog is taller than the window on a small screen ✓,
                    // so the nodes can be reached by scrolling ✓.
                    .max_h(px(560.))
                    .overflow_y_scrollbar()
                    .child(
                        Form::new()
                            .label_layout(Axis::Horizontal)
                            .label_width(px(96.0))
                            .children([
                                field()
                                    .label("分组名称")
                                    .child(Input::new(&name_input).aria_label("分组名称")),
                                field().label("满足方式").child(combinator_button),
                                field().label("策略组类型").child(kind_button),
                                field().label("图标").child(icon_button),
                            ]),
                    )
                    .when(kind.needs_url(), |this| {
                        this.child(
                            Form::new()
                                .label_layout(Axis::Horizontal)
                                .label_width(px(96.0))
                                .children([
                                    field()
                                        .label("测速地址")
                                        .child(Input::new(&url_input).aria_label("测速地址")),
                                    field().label("测速间隔").child(
                                        Input::new(&interval_input).aria_label("测速间隔（秒）"),
                                    ),
                                    field().label("切换容差").child(
                                        Input::new(&tolerance_input).aria_label("切换容差（毫秒）"),
                                    ),
                                    field().label("懒惰模式").child(
                                        Switch::new(SharedString::from("exit-group-lazy"))
                                            .accessibility_label("懒惰模式")
                                            .checked(lazy)
                                            .on_click({
                                                let state = state.clone();
                                                move |checked, _, cx| {
                                                    state.update(cx, |state, _| {
                                                        state.lazy = *checked;
                                                    });
                                                }
                                            }),
                                    ),
                                ]),
                        )
                    })
                    .when(kind == GroupKind::LoadBalance, |this| {
                        this.child(
                            Form::new()
                                .label_layout(Axis::Horizontal)
                                .label_width(px(96.0))
                                .children([field().label("负载策略").child(strategy_button)]),
                        )
                    })
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(div().text_sm().font_semibold().child("手动指定节点"))
                            .child(node_picker_view(&state, cx)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(div().text_sm().font_semibold().child("条件"))
                            .children(rows)
                            .child(
                                Button::new("exit-group-add-condition")
                                    .ghost()
                                    .small()
                                    .label("添加条件")
                                    .on_click({
                                        let state = state.clone();
                                        move |_, window, cx| {
                                            state.update(cx, |state, cx| {
                                                state.conditions.push(ConditionRow::new(
                                                    window,
                                                    cx,
                                                    ConditionField::Name,
                                                ));
                                            });
                                        }
                                    }),
                            ),
                    )
                    .children(error.map(|error| {
                        Alert::error(SharedString::from("exit-group-editor-error"), error)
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
                        Button::new("exit-group-editor-cancel")
                            .label("取消")
                            .on_click(|_, window, cx| {
                                window.defer(cx, |window, cx| window.close_dialog(cx));
                            }),
                    )
                    .child(
                        Button::new("exit-group-editor-save")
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
                                    let group = state.read(cx).group(cx);
                                    match node_groups::validate(&group) {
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
                                                    app.save_node_group(
                                                        group,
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

/// The picker for the strategy of the proxy group.
fn kind_picker(state: &Entity<GroupEditorState>, cx: &gpui_kit::App) -> impl IntoElement {
    let current = state.read(cx).kind;
    Button::new("exit-group-kind")
        .label(current.label())
        .dropdown_caret(true)
        .dropdown_menu({
            let state = state.clone();
            move |mut menu, _, _| {
                for kind in GroupKind::ALL {
                    let checked = kind == current;
                    let state = state.clone();
                    menu = menu.item(PopupMenuItem::new(kind.label()).checked(checked).on_click(
                        move |_, _, cx| {
                            state.update(cx, |state, _| state.kind = kind);
                        },
                    ));
                }
                menu
            }
        })
}

/// The field that shows the icon of the group and opens the icon picker.
fn icon_button(state: &Entity<GroupEditorState>, cx: &mut gpui_kit::App) -> impl IntoElement {
    let icon = state.read(cx).icon.clone();
    icon_field(SharedString::from("exit-group-icon"), icon, cx, {
        let target = state.clone();
        move |picked, cx| {
            target.update(cx, |state, cx| {
                state.icon = picked;
                cx.notify();
            });
        }
    })
}

/// The picker for the load balancing strategy.
fn strategy_picker(state: &Entity<GroupEditorState>, cx: &gpui_kit::App) -> impl IntoElement {
    let current = state.read(cx).strategy;
    Button::new("exit-group-strategy")
        .label(current.label())
        .dropdown_caret(true)
        .dropdown_menu({
            let state = state.clone();
            move |mut menu, _, _| {
                for strategy in LoadBalanceStrategy::ALL {
                    let checked = strategy == current;
                    let state = state.clone();
                    menu = menu.item(
                        PopupMenuItem::new(strategy.label())
                            .checked(checked)
                            .on_click(move |_, _, cx| {
                                state.update(cx, |state, _| state.strategy = strategy);
                            }),
                    );
                }
                menu
            }
        })
}

/// The picker for how the conditions combine.
fn combinator_picker(state: &Entity<GroupEditorState>, cx: &gpui_kit::App) -> impl IntoElement {
    let current = state.read(cx).combinator;
    Button::new("exit-group-combinator")
        .label(current.label())
        .dropdown_caret(true)
        .dropdown_menu({
            let state = state.clone();
            move |mut menu, _, _| {
                for combinator in [Combinator::All, Combinator::Any] {
                    let checked = combinator == current;
                    let state = state.clone();
                    menu = menu.item(
                        PopupMenuItem::new(combinator.label())
                            .checked(checked)
                            .on_click(move |_, _, cx| {
                                state.update(cx, |state, _| state.combinator = combinator);
                            }),
                    );
                }
                menu
            }
        })
}

/// The rows of the condition editor.
fn condition_rows(state: &Entity<GroupEditorState>, cx: &gpui_kit::App) -> Vec<AnyElement> {
    let count = state.read(cx).conditions.len();
    (0..count)
        .map(|index| condition_row(state, index, cx))
        .collect()
}

/// One row: the field, the operator, the value and the remove button.
fn condition_row(state: &Entity<GroupEditorState>, index: usize, cx: &gpui_kit::App) -> AnyElement {
    let field = state.read(cx).conditions[index].field;
    let operator = state.read(cx).conditions[index].operator;

    let field_picker = {
        let state = state.clone();
        Button::new(SharedString::from(format!("exit-group-field-{index}")))
            .label(field.label())
            .dropdown_caret(true)
            .dropdown_menu(move |mut menu, _, _| {
                for option in ConditionField::ALL {
                    let checked = option == field;
                    let state = state.clone();
                    menu = menu.item(
                        PopupMenuItem::new(option.label())
                            .checked(checked)
                            .on_click(move |_, _, cx| {
                                state.update(cx, |state, _| {
                                    if let Some(row) = state.conditions.get_mut(index) {
                                        row.field = option;
                                        if !option.supports(row.operator) {
                                            row.operator = option.operators()[0];
                                        }
                                    }
                                });
                            }),
                    );
                }
                menu
            })
    };

    let operator_picker = {
        let state = state.clone();
        Button::new(SharedString::from(format!("exit-group-operator-{index}")))
            .label(operator.label())
            .dropdown_caret(true)
            .dropdown_menu(move |mut menu, _, _| {
                for option in field.operators() {
                    let checked = *option == operator;
                    let state = state.clone();
                    menu = menu.item(
                        PopupMenuItem::new(option.label())
                            .checked(checked)
                            .on_click(move |_, _, cx| {
                                state.update(cx, |state, _| {
                                    if let Some(row) = state.conditions.get_mut(index) {
                                        row.operator = *option;
                                    }
                                });
                            }),
                    );
                }
                menu
            })
    };

    let value = state.read(cx).conditions[index].value.clone();
    let remove = {
        let state = state.clone();
        Button::new(SharedString::from(format!(
            "exit-group-remove-condition-{index}"
        )))
        .ghost()
        .small()
        .label("删除")
        .on_click(move |_, _window, cx| {
            state.update(cx, |state, _| {
                if state.conditions.len() > 1 {
                    state.conditions.remove(index);
                }
            });
        })
    };

    div()
        .flex()
        .items_center()
        .gap_2()
        .child(field_picker)
        .child(operator_picker)
        .flex_1()
        .min_w_0()
        .child(
            Input::new(&value).aria_label(if operator == ConditionOperator::Matches {
                // The value of a regular expression is a pattern ✓, so the field
                // says so ✓.
                "正则"
            } else {
                "条件值"
            }),
        )
        .child(remove)
        .into_any_element()
}
