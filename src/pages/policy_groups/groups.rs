//! The policy groups of the 分流策略 page: the routing groups of the core and
//! the members they hold.
//!
//! A policy group picks its members by hand: whole exit groups or single
//! nodes. The tab shows a tree of the groups on the left and the next level
//! under the picked group on the right. The routing rules live in `rules.rs`
//! and the exit groups in `exits.rs`; the page puts the three together.

use std::rc::Rc;

use gpui_kit::base::StyledExt as _;
use gpui_kit::component::alert::Alert;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::dialog::DialogEntrance;
use gpui_kit::component::form::{field, Form};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, WindowExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::{App, RuntimeCheck};
use crate::features::node_groups::{
    GroupKind, GroupParams, LoadBalanceStrategy, FALLBACK_EXIT_ID, FALLBACK_EXIT_NAME,
};
use crate::features::policy_groups::{self, PolicyGroup, PolicyMember};
use crate::pages::components::icon_picker::icon_field;
use crate::pages::policy_groups::tree_table::{self, Owner, RowOrder};
use crate::pages::settings::app_entity;

/// How many candidate members the picker shows at once.
const SHOWN_CANDIDATES: usize = 60;

/// The 策略组 tab: the tree of the groups on the left and the next level under
/// the picked group on the right.
pub fn render(app: &App, window: &mut Window, cx: &mut Context<App>) -> Div {
    div()
        .size_full()
        .flex()
        .flex_col()
        .children(app.policy_groups.error.iter().map(|error| {
            Alert::error(SharedString::from("policy-group-error"), error.clone())
                .banner()
                .on_close(|_, window, cx| {
                    if let Some(app) = app_entity(window, cx) {
                        app.update(cx, |app, _| app.policy_groups.error = None);
                    }
                })
        }))
        .child(page_header(cx))
        .child(tree_and_table(app, window, cx))
}

/// The header with the button that starts a new group.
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
                .child("左边选一个策略组或出口分组，右边列出它的下一级：出口分组、节点、DIRECT 和 REJECT。右键点树节点可以编辑、禁用、排序或删除。"),
        )
        .child(
            Button::new("policy-group-create")
                .primary()
                .small()
                .label("新建策略")
                .on_click(|_, window: &mut Window, cx: &mut gpui_kit::App| {
                    open_group_dialog(window, cx, None);
                }),
        )
}

/// The tree of the policy groups and the table of what the picked one holds.
fn tree_and_table(app: &App, window: &mut Window, cx: &mut Context<App>) -> AnyElement {
    let fallback = app.policy_groups.fallback.as_ref();
    let nodes = tree_table::policy_tree_nodes(
        &app.policy_groups.groups,
        fallback,
        &app.node_groups.groups,
        &app.node_groups.members,
        &app.policy_groups.selections,
    );
    let selection =
        tree_table::settled_selection(app.policy_groups.tree_selected.as_deref(), &nodes);
    let rows = tree_table::rows_for_selection(
        selection.as_deref(),
        &app.policy_groups.groups,
        fallback,
        &app.node_groups.groups,
        &app.node_groups.members,
        &app.nodes,
    );
    let (owner, order, empty) = owner_of(app, selection.as_deref());
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .child(tree_table::tree_panel(
            window,
            cx,
            "policy-tree",
            true,
            Rc::new(tree_menu),
            &nodes,
            selection.as_deref(),
        ))
        .child(tree_table::member_panel(
            app,
            window,
            cx,
            "policy-member-table",
            "policy-member-controls",
            &rows,
            owner,
            order,
            empty,
        ))
        .into_any_element()
}

/// The group the rows belong to, how they can be put into another order, and
/// what the table says when there are none.
fn owner_of(app: &App, selection: Option<&str>) -> (Option<Owner>, RowOrder, &'static str) {
    let Some(selection) = selection else {
        return (None, RowOrder::None, "在左边选一个分组");
    };
    // A node under another one carries the id of its parent.
    let selection = selection.split('@').next().unwrap_or(selection);
    if selection == tree_table::FALLBACK_ID {
        return (
            Some(Owner {
                name: FALLBACK_EXIT_NAME.to_string(),
                kind: GroupKind::Select,
                manual_nodes: false,
            }),
            RowOrder::Members {
                group_id: FALLBACK_EXIT_ID.to_string(),
            },
            "漏网之鱼还没有成员",
        );
    }
    if let Some(id) = selection.strip_prefix("policy:") {
        let Some(group) = app.policy_groups.groups.iter().find(|group| group.id == id) else {
            return (None, RowOrder::None, "在左边选一个分组");
        };
        return (
            Some(Owner {
                name: group.name.clone(),
                kind: group.kind,
                manual_nodes: false,
            }),
            RowOrder::Members {
                group_id: group.id.clone(),
            },
            "这个策略组还没有成员",
        );
    }
    if let Some(id) = selection.strip_prefix("exit:") {
        let Some(group) = app.node_groups.groups.iter().find(|group| group.id == id) else {
            return (None, RowOrder::None, "在左边选一个分组");
        };
        return (
            Some(Owner {
                name: group.name.clone(),
                kind: group.kind,
                manual_nodes: !group.nodes.is_empty(),
            }),
            RowOrder::None,
            "这个出口分组没有节点",
        );
    }
    (None, RowOrder::None, "在左边选一个分组")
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
    if id == tree_table::FALLBACK_ID {
        // The built-in group is edited like the other policy groups.
        let mut menu = menu.item(PopupMenuItem::new("编辑策略").on_click(|_, window, cx| {
            let Some(app) = app_entity(window, cx) else {
                return;
            };
            let group = app.read(cx).policy_groups.fallback.clone();
            if let Some(group) = group {
                open_group_dialog(window, cx, Some(group));
            }
        }));
        // The group is tested through the member it points at ✓.
        let item = {
            let app = app.read(cx);
            app.policy_groups
                .fallback
                .as_ref()
                .and_then(|group| tree_table::test_item(app, &group.name))
        };
        if let Some(item) = item {
            menu = menu.item(item);
        }
        return menu;
    }
    if let Some(group_id) = id.strip_prefix("policy:") {
        let group_id = group_id.to_string();
        let found = {
            let app = app.read(cx);
            app.policy_groups
                .groups
                .iter()
                .position(|group| group.id == group_id)
                .map(|index| {
                    (
                        index,
                        app.policy_groups.groups[index].clone(),
                        app.policy_groups.groups.len(),
                    )
                })
        };
        let Some((index, group, count)) = found else {
            return menu;
        };
        let built_in = policy_groups::is_default_group(&group);
        let enabled = group.enabled;
        // The built-in group is always the first one, so it does not move.
        let first_movable = usize::from(
            app.read(cx)
                .policy_groups
                .groups
                .first()
                .is_some_and(policy_groups::is_default_group),
        );
        let mut menu = menu.item(PopupMenuItem::new("编辑策略").on_click({
            let group = group.clone();
            move |_, window, cx| open_group_dialog(window, cx, Some(group.clone()))
        }));
        // The group is tested through the member it points at ✓.
        if let Some(item) = tree_table::test_item(app.read(cx), &group.name) {
            menu = menu.item(item);
        }
        // The built-in group is always there, so it is not disabled.
        if !built_in {
            menu = menu.item(
                PopupMenuItem::new(if enabled {
                    "禁用策略"
                } else {
                    "启用策略"
                })
                .on_click({
                    let group_id = group_id.clone();
                    move |_, window, cx| {
                        if let Some(app) = app_entity(window, cx) {
                            app.update(cx, |app, cx| {
                                app.set_policy_group_enabled(&group_id, !enabled, cx)
                            });
                        }
                    }
                }),
            );
        }
        if index > first_movable {
            menu = menu.item(PopupMenuItem::new("上移").on_click({
                let group_id = group_id.clone();
                move |_, window, cx| {
                    if let Some(app) = app_entity(window, cx) {
                        app.update(cx, |app, cx| {
                            app.move_policy_group(&group_id, index - 1, cx)
                        });
                    }
                }
            }));
        }
        if index + 1 < count {
            menu = menu.item(PopupMenuItem::new("下移").on_click({
                let group_id = group_id.clone();
                move |_, window, cx| {
                    if let Some(app) = app_entity(window, cx) {
                        app.update(cx, |app, cx| {
                            app.move_policy_group(&group_id, index + 1, cx)
                        });
                    }
                }
            }));
        }
        if !built_in {
            menu = menu.item(PopupMenuItem::separator()).item(
                PopupMenuItem::new("删除策略").on_click(move |_, window, cx| {
                    if let Some(app) = app_entity(window, cx) {
                        app.update(cx, |app, cx| app.delete_policy_group(&group_id, cx));
                    }
                }),
            );
        }
        return menu;
    }
    if let Some(group_id) = id.strip_prefix("exit:") {
        // A node under another one carries the id of its parent.
        let group_id = group_id.split('@').next().unwrap_or(group_id).to_string();
        let tested = group_id.clone();
        return menu
            .item(
                PopupMenuItem::new("编辑出口分组").on_click(move |_, window, cx| {
                    let Some(app) = app_entity(window, cx) else {
                        return;
                    };
                    let group = app
                        .read(cx)
                        .node_groups
                        .groups
                        .iter()
                        .find(|group| group.id == group_id)
                        .cloned();
                    if let Some(group) = group {
                        super::exits::open_group_dialog(window, cx, Some(group));
                    }
                }),
            )
            // The group is tested as a group ✓.
            .item(tree_table::test_group_item(&tested));
    }
    menu
}

/// Where the picker looks for the next member.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MemberSource {
    /// The exit groups that can be picked.
    Group,
    /// The nodes that can be picked.
    Node,
}

impl MemberSource {
    const fn label(self) -> &'static str {
        match self {
            Self::Group => "出口分组",
            Self::Node => "节点",
        }
    }
}

/// The exit groups and the nodes the picker offers.
#[derive(Clone, Debug, Default)]
struct Candidates {
    /// The exit groups, by id.
    groups: Vec<(String, String)>,
    /// The nodes, by id.
    nodes: Vec<(String, String)>,
}

/// The state of the policy group editor dialog.
struct PolicyEditorState {
    /// The group being edited; a new group has an empty name.
    id: String,
    name: Entity<InputState>,
    /// The strategy of the proxy group the core builds.
    kind: GroupKind,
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
    /// The picked members, in the order the user arranged them.
    members: Vec<PolicyMember>,
    /// The candidates that are ticked for the batch add ✓.
    selected: Vec<PolicyMember>,
    /// Where the picker looks for the next member.
    source: MemberSource,
    /// The address of the icon of the group, if it has one.
    icon: Option<String>,
    /// The proxy the group points at when the core starts.
    ///
    /// The dialog does not change it ✓, but it keeps it ✓, so saving the
    /// group does not lose it ✓.
    default_selected: Option<String>,
    /// The text the candidate list is filtered by.
    search: Entity<InputState>,
    /// The groups and the nodes the picker offers.
    candidates: Candidates,
    /// Why the group could not be saved.
    error: Option<String>,
    /// Whether the core is checking the group.
    checking: bool,
}

impl PolicyEditorState {
    /// The group the dialog describes.
    fn group(&self, cx: &gpui_kit::App) -> PolicyGroup {
        let number = |input: &Entity<InputState>, fallback: u64| {
            input
                .read(cx)
                .value()
                .trim()
                .parse::<u64>()
                .unwrap_or(fallback)
        };
        PolicyGroup {
            id: self.id.clone(),
            // The two built-in groups keep their names.
            name: if self.id == policy_groups::DEFAULT_GROUP_ID {
                policy_groups::DEFAULT_GROUP_NAME.to_string()
            } else if self.id == FALLBACK_EXIT_ID {
                FALLBACK_EXIT_NAME.to_string()
            } else {
                self.name.read(cx).value().to_string()
            },
            kind: self.kind,
            params: GroupParams {
                url: self.url.read(cx).value().trim().to_string(),
                interval: number(&self.interval, 300),
                tolerance: number(&self.tolerance, 50),
                lazy: self.lazy,
                strategy: self.strategy,
            },
            members: self.members.clone(),
            enabled: true,
            position: 0,
            icon: self.icon.clone(),
            default_selected: self.default_selected.clone(),
        }
    }

    /// Whether the member is already picked.
    fn has_member(&self, member: &PolicyMember) -> bool {
        self.members.iter().any(|picked| picked == member)
    }

    /// The name of a member, as the user knows it.
    ///
    /// A member that is gone keeps its id, so it is still recognisable.
    fn member_label(&self, member: &PolicyMember) -> String {
        // The built-in groups are members of every group ✓, and they are not
        // among the exit groups ✓, so they are named here ✓.
        if let PolicyMember::Group { id } = member {
            if let Some(name) = policy_groups::builtin_member_name(id) {
                return format!("{name} · 内置分组");
            }
        }
        let name = match member {
            PolicyMember::Group { id } => self
                .candidates
                .groups
                .iter()
                .find(|(group_id, _)| group_id == id)
                .map(|(_, name)| name.clone()),
            PolicyMember::Node { id } => self
                .candidates
                .nodes
                .iter()
                .find(|(node_id, _)| node_id == id)
                .map(|(_, name)| name.clone()),
        };
        match (member, name) {
            (PolicyMember::Group { .. }, Some(name)) => format!("出口分组 · {name}"),
            (PolicyMember::Node { .. }, Some(name)) => format!("节点 · {name}"),
            (_, None) => format!("已删除的成员 · {}", member.reference()),
        }
    }
}

/// Opens the policy group editor. `group` is `None` for a new group.
fn open_group_dialog(window: &mut Window, cx: &mut gpui_kit::App, group: Option<PolicyGroup>) {
    // A new group has no id of its own yet, so the dialog knows it is new.
    let is_new = group.is_none();
    let target = group.unwrap_or_else(|| PolicyGroup::new(String::new()));
    let key = SharedString::from(format!("policy-group-editor-{}", target.id));
    let id = target.id.clone();
    let name = target.name.clone();
    let kind = target.kind;
    let params = target.params.clone();
    // Every policy group holds the built-in group first ✓ — except the
    // built-in group itself ✓.
    let members = policy_groups::members_for_editing(&target);
    let icon = target.icon.clone();
    let default_selected = target.default_selected.clone();
    // The two built-in groups cannot be renamed.
    let builtin = target.id == policy_groups::DEFAULT_GROUP_ID || target.id == FALLBACK_EXIT_ID;

    // The picker offers the node groups and the nodes that exist right now.
    let candidates = read_candidates(window, cx);

    window.open_dialog(cx, move |dialog, window, cx| {
        let state = window.use_keyed_state(key.clone(), cx, |window, cx| {
            let name = name.clone();
            let url = params.url.clone();
            let interval = params.interval.to_string();
            let tolerance = params.tolerance.to_string();
            PolicyEditorState {
                id: id.clone(),
                name: cx.new(|cx| InputState::new(window, cx).default_value(name)),
                kind,
                url: cx.new(|cx| InputState::new(window, cx).default_value(url)),
                interval: cx.new(|cx| InputState::new(window, cx).default_value(interval)),
                tolerance: cx.new(|cx| InputState::new(window, cx).default_value(tolerance)),
                lazy: params.lazy,
                strategy: params.strategy,
                members: members.clone(),
                selected: Vec::new(),
                source: MemberSource::Group,
                search: cx.new(|cx| InputState::new(window, cx).default_value("")),
                candidates: candidates.clone(),
                icon: icon.clone(),
                default_selected: default_selected.clone(),
                error: None,
                checking: false,
            }
        });

        let error = state.read(cx).error.clone();
        // The state for the close button of the alert ✓, so the alert can be
        // closed without taking the state of the dialog away ✓.
        let close_state = state.clone();
        let name_input = state.read(cx).name.clone();
        let kind_button = kind_picker(&state, cx);
        let kind = state.read(cx).kind;
        let icon_button = icon_button(&state, cx);
        let strategy_button = strategy_picker(&state, cx);
        let url_input = state.read(cx).url.clone();
        let interval_input = state.read(cx).interval.clone();
        let tolerance_input = state.read(cx).tolerance.clone();
        let lazy = state.read(cx).lazy;
        let source_button = source_picker(&state, cx);
        let search_input = state.read(cx).search.clone();
        let picked = picked_members(&state, cx);
        let selected_count = state.read(cx).selected.len();
        let candidates = candidate_rows(&state, cx);

        dialog
            .title(if is_new {
                "新建策略"
            } else {
                "编辑策略"
            })
            .w(px(720.0))
            .centered()
            .entrance(DialogEntrance::Fade)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    // The dialog is taller than the window on a small screen ✓,
                    // so the members can be reached by scrolling ✓.
                    .max_h(px(560.))
                    .overflow_y_scrollbar()
                    .child(
                        Form::new()
                            .label_layout(Axis::Horizontal)
                            .label_width(px(96.0))
                            .children([
                                field().label("策略名称").child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            Input::new(&name_input)
                                                .aria_label("策略名称")
                                                .disabled(builtin),
                                        )
                                        .when(builtin, |this| {
                                            this.child(
                                                div()
                                                    .text_xs()
                                                    .text_color(cx.theme().muted_foreground)
                                                    .child("内置分组，不能改名"),
                                            )
                                        }),
                                ),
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
                                        Switch::new(SharedString::from("policy-group-lazy"))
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
                            .child(div().text_sm().font_semibold().child("已选成员"))
                            .children(picked)
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child("每个策略都自带 DIRECT 和 REJECT，无需手动添加。"),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(div().text_sm().font_semibold().child("添加成员"))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(source_button)
                                    .flex_1()
                                    .min_w_0()
                                    .child(
                                        Input::new(&search_input).aria_label("搜索要添加的成员"),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(format!("已勾选 {selected_count} 个")),
                                    )
                                    .child(
                                        Button::new("policy-group-add-selected")
                                            .small()
                                            .label(format!("添加所选（{selected_count}）"))
                                            .disabled(selected_count == 0)
                                            .on_click({
                                                let state = state.clone();
                                                move |_, _, cx| {
                                                    state.update(cx, |state, _| {
                                                        let selected = state.selected.clone();
                                                        state.members = policy_groups::add_members(
                                                            &state.members,
                                                            &selected,
                                                        );
                                                        state.selected.clear();
                                                    });
                                                }
                                            }),
                                    ),
                            )
                            .children(candidates),
                    )
                    .children(error.map(|error| {
                        Alert::error(SharedString::from("policy-group-editor-error"), error)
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
                        Button::new("policy-group-editor-cancel")
                            .label("取消")
                            .on_click(|_, window, cx| {
                                window.defer(cx, |window, cx| window.close_dialog(cx));
                            }),
                    )
                    .child(
                        Button::new("policy-group-editor-save")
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
                                    // The built-in group 漏网之鱼 keeps its own name, which
                                    // the check of a policy group refuses.
                                    let checked = if group.id == FALLBACK_EXIT_ID {
                                        Ok(())
                                    } else {
                                        policy_groups::validate(&group)
                                    };
                                    match checked {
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
                                                    app.save_policy_group(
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

/// The exit groups and the nodes the picker offers.
///
/// The built-in group 漏网之鱼 is offered as well: it is an exit group that holds
/// every node, so a policy group can pick it as its way out.
fn read_candidates(window: &mut Window, cx: &mut gpui_kit::App) -> Candidates {
    let Some(app) = app_entity(window, cx) else {
        return Candidates::default();
    };
    let app = app.read(cx);
    let mut groups: Vec<(String, String)> = app
        .node_groups
        .groups
        .iter()
        .map(|group| (group.id.clone(), group.name.clone()))
        .collect();
    groups.push((FALLBACK_EXIT_ID.to_string(), FALLBACK_EXIT_NAME.to_string()));
    // The built-in group is in every policy group ✓, so it is not offered as
    // a member ✓.
    groups.retain(|(id, _)| id != policy_groups::DEFAULT_GROUP_ID);
    Candidates {
        groups,
        nodes: app
            .nodes
            .iter()
            .map(|node| (node.id.clone(), node.runtime_name.clone()))
            .collect(),
    }
}

/// The picker for the strategy of the proxy group.
fn kind_picker(state: &Entity<PolicyEditorState>, cx: &mut gpui_kit::App) -> impl IntoElement {
    let current = state.read(cx).kind;
    Button::new("policy-group-kind")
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
fn icon_button(state: &Entity<PolicyEditorState>, cx: &mut gpui_kit::App) -> impl IntoElement {
    let icon = state.read(cx).icon.clone();
    icon_field(SharedString::from("policy-group-icon"), icon, cx, {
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
fn strategy_picker(state: &Entity<PolicyEditorState>, cx: &mut gpui_kit::App) -> impl IntoElement {
    let current = state.read(cx).strategy;
    Button::new("policy-group-strategy")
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

/// The picker for where the next member comes from.
fn source_picker(state: &Entity<PolicyEditorState>, cx: &mut gpui_kit::App) -> impl IntoElement {
    let current = state.read(cx).source;
    Button::new("policy-group-source")
        .label(current.label())
        .dropdown_caret(true)
        .dropdown_menu({
            let state = state.clone();
            move |mut menu, _, _| {
                for source in [MemberSource::Group, MemberSource::Node] {
                    let checked = source == current;
                    let state = state.clone();
                    menu = menu.item(
                        PopupMenuItem::new(source.label())
                            .checked(checked)
                            .on_click(move |_, _, cx| {
                                state.update(cx, |state, _| state.source = source);
                            }),
                    );
                }
                menu
            }
        })
}

/// The rows of the picked members, each with a button that removes it.
fn picked_members(state: &Entity<PolicyEditorState>, cx: &mut gpui_kit::App) -> Vec<AnyElement> {
    let members = state.read(cx).members.clone();
    if members.is_empty() {
        return vec![div()
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child("还没有选择成员")
            .into_any_element()];
    }
    members
        .iter()
        .enumerate()
        .map(|(index, member)| {
            let label_member = member.clone();
            // The built-in group is in every policy group ✓, so it cannot be
            // removed ✓.
            let remove = if *member == policy_groups::default_member() {
                None
            } else {
                let state = state.clone();
                Some(
                    Button::new(SharedString::from(format!("policy-group-remove-{index}")))
                        .ghost()
                        .small()
                        .label("移除")
                        .on_click(move |_, _, cx| {
                            state.update(cx, |state, _| {
                                state.members.retain(|picked| picked != &label_member);
                            });
                        }),
                )
            };
            let label = state.read(cx).member_label(member);
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .px_3()
                .py_2()
                .rounded(cx.theme().radius)
                .border_1()
                .border_color(cx.theme().border)
                .child(div().text_sm().truncate().child(label))
                .when_some(remove, |this, remove| this.child(remove))
                .into_any_element()
        })
        .collect()
}

/// The rows of the candidates that can be added, filtered by the search text.
fn candidate_rows(state: &Entity<PolicyEditorState>, cx: &mut gpui_kit::App) -> Vec<AnyElement> {
    let source = state.read(cx).source;
    let search = state.read(cx).search.clone();
    let query = search.read(cx).value().to_lowercase();
    let picked = state.read(cx).members.clone();

    let list: Vec<(String, String)> = match source {
        MemberSource::Group => state.read(cx).candidates.groups.clone(),
        MemberSource::Node => state.read(cx).candidates.nodes.clone(),
    };
    let filtered: Vec<(String, String)> = list
        .into_iter()
        .filter(|(_, name)| query.is_empty() || name.to_lowercase().contains(&query))
        .take(SHOWN_CANDIDATES)
        .collect();
    if filtered.is_empty() {
        return vec![div()
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child("没有可添加的成员")
            .into_any_element()];
    }
    filtered
        .into_iter()
        .enumerate()
        .map(|(index, (id, name))| {
            let member = match source {
                MemberSource::Group => PolicyMember::Group { id: id.clone() },
                MemberSource::Node => PolicyMember::Node { id: id.clone() },
            };
            let already = picked.contains(&member);
            let ticked = state.read(cx).selected.contains(&member);
            let tick = {
                let state = state.clone();
                let member = member.clone();
                Checkbox::new(SharedString::from(format!("policy-group-pick-{index}")))
                    .checked(ticked)
                    .disabled(already)
                    .accessibility_label(format!("选中 {name}"))
                    .on_click(move |_, _, cx| {
                        state.update(cx, |state, _| {
                            if let Some(place) =
                                state.selected.iter().position(|picked| *picked == member)
                            {
                                state.selected.remove(place);
                            } else {
                                state.selected.push(member.clone());
                            }
                        });
                    })
            };
            let add = {
                let state = state.clone();
                Button::new(SharedString::from(format!("policy-group-add-{index}")))
                    .ghost()
                    .small()
                    .label(if already { "已添加" } else { "添加" })
                    .disabled(already)
                    .on_click(move |_, _, cx| {
                        state.update(cx, |state, _| {
                            if !state.has_member(&member) {
                                state.members.push(member.clone());
                            }
                        });
                    })
            };
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .px_3()
                .py_1()
                .rounded(cx.theme().radius)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .min_w_0()
                        .flex_1()
                        .child(tick)
                        .child(div().text_sm().truncate().child(name)),
                )
                .child(add)
                .into_any_element()
        })
        .collect()
}
