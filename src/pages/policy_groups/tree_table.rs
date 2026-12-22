//! The tree and the table of the policy groups and the exit groups.
//!
//! The tree holds the groups and the table holds the next level under the
//! group that is picked, down to the single nodes. What the tree holds and what
//! the table holds are worked out by plain functions over the data the program
//! has, so they can be tested without a window.

use std::collections::HashMap;
use std::rc::Rc;

use gpui_kit::base::plot::label::measure_text_width;
use gpui_kit::base::SelectableText;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::empty::{Empty, EmptyDescription, EmptyHeader, EmptyTitle};
use gpui_kit::component::list::ListItem;
use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::component::table::{
    Column, ColumnSort, DataTable, TableDelegate, TableEvent, TableState,
};
use gpui_kit::component::tree::{Tree, TreeItem, TreeState};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, Size};
use gpui_kit::TextStyleRefinement;
use gpui_kit::*;

use crate::app::App;
use crate::features::node_groups::{GroupKind, NodeGroup};
use crate::features::node_latency::Latency;
use crate::features::policy_groups::{
    GroupSelection, PolicyGroup, PolicyMember, DEFAULT_GROUP_ID, DIRECT, REJECT,
};
use crate::features::subscription_manager::nodes::{protocol_label, NodeCaps, NodeEntry};
use crate::pages::components::data_table::{
    cell, cell_text, ShellDelegate, TableColumn, TableControls, TableShell,
};
use crate::pages::components::icon_picker::group_icon_sized;
use crate::pages::components::node_card::{delay_text, ClickAction};
use crate::pages::settings::app_entity;

/// The id of the tree node that stands for every exit group.
pub const EXIT_ALL_ID: &str = "exit-all";

/// The id of the tree node of the built-in group 漏网之鱼.
pub const FALLBACK_ID: &str = "fallback";

/// The id of the tree node of a policy group.
pub fn policy_tree_id(group_id: &str) -> String {
    format!("policy:{group_id}")
}

/// The id of the tree node of an exit group.
pub fn exit_tree_id(group_id: &str) -> String {
    format!("exit:{group_id}")
}

/// The tree of the policy groups: the groups, and the exit groups they hold.
///
/// The single nodes are not in the tree; the table shows them. A member that
/// is gone is left out, and so is a group that holds itself.
///
/// `group_nodes` holds the nodes of every exit group. The program works them
/// out when the groups or the nodes change, so the page only reads them.
///
/// `selections` holds what the core says about every group ✓, so the tree can
/// show which member a group points at ✓.
pub fn policy_tree_nodes(
    policies: &[PolicyGroup],
    fallback: Option<&PolicyGroup>,
    exits: &[NodeGroup],
    group_nodes: &HashMap<String, Vec<String>>,
    selections: &HashMap<String, GroupSelection>,
) -> Vec<TreeNode> {
    let built_in = policies.iter().find(|policy| policy.id == DEFAULT_GROUP_ID);
    let mut tree: Vec<TreeNode> = policies
        .iter()
        .map(|policy| TreeNode {
            id: policy_tree_id(&policy.id),
            label: policy.name.clone(),
            icon: policy.icon.clone(),
            kind: Some(policy.kind.label().to_string()),
            count: None,
            disabled: !policy.enabled,
            current: current_of(selections, &policy.name),
            children: exit_children(
                &policy.members,
                &policy.id,
                &policy_tree_id(&policy.id),
                exits,
                group_nodes,
                selections,
            ),
        })
        .collect();
    if let Some(fallback) = fallback {
        let mut children = exit_children(
            &fallback.members,
            &fallback.id,
            FALLBACK_ID,
            exits,
            group_nodes,
            selections,
        );
        // The built-in group with the exit groups is one of its members ✓, so
        // it is a node of the tree of its own ✓.
        if fallback
            .members
            .iter()
            .any(|member| member.reference() == DEFAULT_GROUP_ID)
        {
            if let Some(built_in) = built_in {
                children.insert(
                    0,
                    TreeNode {
                        id: format!("{}@{FALLBACK_ID}", policy_tree_id(DEFAULT_GROUP_ID)),
                        label: built_in.name.clone(),
                        icon: built_in.icon.clone(),
                        kind: Some(built_in.kind.label().to_string()),
                        count: None,
                        disabled: !built_in.enabled,
                        current: current_of(selections, &built_in.name),
                        children: Vec::new(),
                    },
                );
            }
        }
        tree.push(TreeNode {
            id: FALLBACK_ID.to_string(),
            label: fallback.name.clone(),
            icon: fallback.icon.clone(),
            // The built-in group is a group the user picks a member of.
            kind: Some(GroupKind::Select.label().to_string()),
            count: None,
            disabled: false,
            current: current_of(selections, &fallback.name),
            children,
        });
    }
    tree
}

/// The tree of the exit groups: every group under one root that stands for all
/// of them.
///
/// `selections` holds what the core says about every group ✓, so the tree can
/// show which member a group points at ✓.
pub fn exit_tree_nodes(
    exits: &[NodeGroup],
    group_nodes: &HashMap<String, Vec<String>>,
    selections: &HashMap<String, GroupSelection>,
) -> Vec<TreeNode> {
    let mut tree = vec![TreeNode {
        id: EXIT_ALL_ID.to_string(),
        label: "全部分组".to_string(),
        icon: None,
        kind: None,
        count: Some(exits.len()),
        disabled: false,
        current: None,
        children: Vec::new(),
    }];
    tree.extend(
        exits
            .iter()
            .map(|group| exit_node(group, None, group_nodes, selections)),
    );
    tree
}

/// The rows of the table: the next level under the tree node that is picked.
pub fn rows_for_selection(
    selection: Option<&str>,
    policies: &[PolicyGroup],
    fallback: Option<&PolicyGroup>,
    exits: &[NodeGroup],
    group_nodes: &HashMap<String, Vec<String>>,
    nodes: &[NodeEntry],
) -> Vec<MemberRow> {
    let Some(selection) = selection else {
        return Vec::new();
    };
    // A node under another one carries the id of its parent; what the table
    // shows is the group itself.
    let selection = selection.split('@').next().unwrap_or(selection);
    if selection == EXIT_ALL_ID {
        return exits
            .iter()
            .map(|group| group_row(group, group_nodes))
            .collect();
    }
    // The nodes by the name the core knows them by, and by the id the database
    // knows them by.
    let by_name: HashMap<&str, &NodeEntry> = nodes
        .iter()
        .map(|node| (node.runtime_name.as_str(), node))
        .collect();
    let by_id: HashMap<&str, &NodeEntry> =
        nodes.iter().map(|node| (node.id.as_str(), node)).collect();
    if selection == FALLBACK_ID {
        let Some(fallback) = fallback else {
            return Vec::new();
        };
        let mut rows = member_rows(
            &fallback.members,
            &fallback.id,
            policies,
            exits,
            group_nodes,
            &by_id,
        );
        rows.extend(core_rows());
        return rows;
    }
    if let Some(id) = selection.strip_prefix("policy:") {
        let Some(policy) = policies.iter().find(|policy| policy.id == id) else {
            return Vec::new();
        };
        let mut rows = member_rows(
            &policy.members,
            &policy.id,
            policies,
            exits,
            group_nodes,
            &by_id,
        );
        rows.extend(core_rows());
        return rows;
    }
    if let Some(id) = selection.strip_prefix("exit:") {
        let Some(names) = group_nodes.get(id) else {
            return Vec::new();
        };
        return names
            .iter()
            .filter_map(|name| by_name.get(name.as_str()).map(|node| node_row(node)))
            .collect();
    }
    Vec::new()
}

/// The selection the tree shows: the one that was picked when it is still
/// there, and the first root when it is not.
pub fn settled_selection(selection: Option<&str>, roots: &[TreeNode]) -> Option<String> {
    fn holds(node: &TreeNode, id: &str) -> bool {
        node.id == id || node.children.iter().any(|child| holds(child, id))
    }
    match selection {
        Some(id) if roots.iter().any(|root| holds(root, id)) => Some(id.to_string()),
        _ => roots.first().map(|root| root.id.clone()),
    }
}

/// The exit groups a group holds, as the nodes of the tree.
fn exit_children(
    members: &[PolicyMember],
    own_id: &str,
    parent: &str,
    exits: &[NodeGroup],
    group_nodes: &HashMap<String, Vec<String>>,
    selections: &HashMap<String, GroupSelection>,
) -> Vec<TreeNode> {
    members
        .iter()
        .filter_map(|member| match member {
            // The built-in group is in every policy group ✓, so it is not
            // repeated under the group that holds it ✓; a group that holds
            // itself is ignored ✓.
            PolicyMember::Group { id } if id == own_id || id == DEFAULT_GROUP_ID => None,
            PolicyMember::Group { id } => exits
                .iter()
                .find(|group| group.id == *id)
                .map(|group| exit_node(group, Some(parent), group_nodes, selections)),
            // The single nodes are in the table, not in the tree.
            PolicyMember::Node { .. } => None,
        })
        .collect()
}

/// An exit group, as a node of the tree.
///
/// A node under another one carries the id of its parent, because the same exit
/// group can be under several policy groups and the ids have to be unique.
fn exit_node(
    group: &NodeGroup,
    parent: Option<&str>,
    group_nodes: &HashMap<String, Vec<String>>,
    selections: &HashMap<String, GroupSelection>,
) -> TreeNode {
    let id = exit_tree_id(&group.id);
    TreeNode {
        id: match parent {
            Some(parent) => format!("{id}@{parent}"),
            None => id,
        },
        label: group.name.clone(),
        icon: group.icon.clone(),
        kind: Some(group.kind.label().to_string()),
        count: Some(group_nodes.get(&group.id).map_or(0, Vec::len)),
        disabled: !group.enabled,
        current: current_of(selections, &group.name),
        children: Vec::new(),
    }
}

/// The member a group points at, as the core says it.
///
/// The core says which member the group uses now ✓; when it says none ✓, the
/// pinned member is shown instead ✓ — and marked as pinned ✓, so the user can
/// tell the two apart ✓.
fn current_of(selections: &HashMap<String, GroupSelection>, name: &str) -> Option<CurrentMember> {
    let selection = selections.get(name)?;
    if let Some(name) = selection.now.clone() {
        return Some(CurrentMember {
            name,
            pinned: false,
        });
    }
    selection
        .fixed
        .clone()
        .map(|name| CurrentMember { name, pinned: true })
}

/// The rows of the members of a group, in the order they were picked.
///
/// A member that is gone contributes nothing, and neither does a member that
/// points at the group itself.
fn member_rows(
    members: &[PolicyMember],
    own_id: &str,
    policies: &[PolicyGroup],
    exits: &[NodeGroup],
    group_nodes: &HashMap<String, Vec<String>>,
    by_id: &HashMap<&str, &NodeEntry>,
) -> Vec<MemberRow> {
    members
        .iter()
        .filter_map(|member| match member {
            PolicyMember::Group { id } if id == own_id => None,
            PolicyMember::Group { id } if id == DEFAULT_GROUP_ID => {
                let built_in = policies
                    .iter()
                    .find(|policy| policy.id == DEFAULT_GROUP_ID)?;
                Some(MemberRow::Group {
                    id: DEFAULT_GROUP_ID.to_string(),
                    name: built_in.name.clone(),
                    icon: built_in.icon.clone(),
                    kind: built_in.kind.label().to_string(),
                    nodes: held_nodes(&built_in.members, &built_in.id, exits, group_nodes),
                })
            }
            PolicyMember::Group { id } => exits
                .iter()
                .find(|group| group.id == *id)
                .map(|group| group_row(group, group_nodes)),
            PolicyMember::Node { id } => by_id.get(id.as_str()).map(|node| node_row(node)),
        })
        .collect()
}

/// An exit group, as a row of the table.
fn group_row(group: &NodeGroup, group_nodes: &HashMap<String, Vec<String>>) -> MemberRow {
    MemberRow::Group {
        id: group.id.clone(),
        name: group.name.clone(),
        icon: group.icon.clone(),
        kind: group.kind.label().to_string(),
        nodes: group_nodes.get(&group.id).map_or(0, Vec::len),
    }
}

/// A single node, as a row of the table.
fn node_row(node: &NodeEntry) -> MemberRow {
    MemberRow::Node {
        id: node.id.clone(),
        name: node.runtime_name.clone(),
        subscription: node.subscription.clone(),
        kind: node.kind.clone(),
    }
}

/// How many different nodes the exit groups of a group hold together.
fn held_nodes(
    members: &[PolicyMember],
    own_id: &str,
    exits: &[NodeGroup],
    group_nodes: &HashMap<String, Vec<String>>,
) -> usize {
    let mut names: Vec<&str> = Vec::new();
    for member in members {
        let PolicyMember::Group { id } = member else {
            continue;
        };
        if id == own_id || id == DEFAULT_GROUP_ID {
            continue;
        }
        let Some(group) = exits.iter().find(|group| group.id == *id) else {
            continue;
        };
        let Some(nodes) = group_nodes.get(&group.id) else {
            continue;
        };
        for name in nodes {
            if !names.contains(&name.as_str()) {
                names.push(name.as_str());
            }
        }
    }
    names.len()
}

/// The core's own entries, which every policy group holds.
fn core_rows() -> Vec<MemberRow> {
    vec![
        MemberRow::Core {
            name: DIRECT.to_string(),
        },
        MemberRow::Core {
            name: REJECT.to_string(),
        },
    ]
}

/// How far a node of the tree is moved to the right for every level it is
/// under another one.
const INDENT: f32 = 16.;

/// How tall a row of the tree is.
const ROW_HEIGHT: f32 = 32.;

/// What dropping one node of the tree on another one does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TreeMove {
    /// Two policy groups change places.
    PolicyGroups { moved: String, target: String },
    /// Two exit groups of the 出口分组 tab change places.
    ExitGroups { moved: String, target: String },
    /// Two members of a group change places.
    Members {
        group_id: String,
        moved: PolicyMember,
        target: PolicyMember,
    },
}

/// What a dragged node of the tree carries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeDrag {
    /// The tree the node was dragged from.
    pub tree: &'static str,
    /// The id of the node.
    pub id: String,
    /// The id of the parent of the node; a root has none.
    pub parent: String,
    /// The name shown while the node is dragged.
    pub label: String,
}

/// What dropping one node of the tree on another one does.
///
/// Only nodes with the same parent change places: a node dropped on a node of
/// another group stays where it is. The nodes that stand for something else do
/// not move: 「全部分组」 and 「漏网之鱼」 stay where they are, and the built-in
/// policy group is always the first one.
pub fn tree_move(
    dragged: &str,
    dragged_parent: &str,
    target: &str,
    target_parent: &str,
) -> Option<TreeMove> {
    if dragged == target || dragged_parent != target_parent {
        return None;
    }
    // A node under another one carries the id of its parent; what moves is the
    // group itself.
    let dragged = dragged.split('@').next().unwrap_or(dragged);
    let target = target.split('@').next().unwrap_or(target);
    // The two built-in groups stay where they are: they are neither dragged
    // nor dropped on.
    if is_builtin_node(dragged) || is_builtin_node(target) {
        return None;
    }
    if dragged_parent.is_empty() {
        if let (Some(moved), Some(target)) = (
            dragged.strip_prefix("policy:"),
            target.strip_prefix("policy:"),
        ) {
            return Some(TreeMove::PolicyGroups {
                moved: moved.to_string(),
                target: target.to_string(),
            });
        }
        if let (Some(moved), Some(target)) =
            (dragged.strip_prefix("exit:"), target.strip_prefix("exit:"))
        {
            return Some(TreeMove::ExitGroups {
                moved: moved.to_string(),
                target: target.to_string(),
            });
        }
        return None;
    }
    // The members of a group: the policy group `dragged_parent`, or 漏网之鱼.
    let group_id = match dragged_parent {
        FALLBACK_ID => crate::features::node_groups::FALLBACK_EXIT_ID.to_string(),
        parent => parent.strip_prefix("policy:")?.to_string(),
    };
    let member = |id: &str| -> Option<PolicyMember> {
        let id = id
            .strip_prefix("exit:")
            .or_else(|| id.strip_prefix("policy:"))?;
        Some(PolicyMember::Group { id: id.to_string() })
    };
    Some(TreeMove::Members {
        group_id,
        moved: member(dragged)?,
        target: member(target)?,
    })
}

/// Whether the node of the tree stands for one of the two built-in groups, or
/// for the root that stands for every exit group.
///
/// The built-in 默认节点 holds the exit groups and 漏网之鱼 catches the traffic
/// that matches no rule: they stay where they are, so nothing is dragged from
/// or onto them.
fn is_builtin_node(id: &str) -> bool {
    let own = id.split('@').next().unwrap_or(id);
    if own == EXIT_ALL_ID || own == FALLBACK_ID {
        return true;
    }
    let group = own
        .strip_prefix("policy:")
        .or_else(|| own.strip_prefix("exit:"))
        .unwrap_or(own);
    group == DEFAULT_GROUP_ID || group == crate::features::node_groups::FALLBACK_EXIT_ID
}

/// Whether the node can be dragged to another place among its siblings.
pub fn can_drag(id: &str, _parent: &str) -> bool {
    !is_builtin_node(id)
}

/// The member a group points at, as the core says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CurrentMember {
    /// The name of the member the core knows.
    pub name: String,
    /// Whether the member is the pinned one, so the row can mark it.
    pub pinned: bool,
}

/// One node of the tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeNode {
    pub id: String,
    pub label: String,
    /// The address of the icon of the group, if it has one.
    pub icon: Option<String>,
    /// How many nodes the group holds, when it is a group of nodes.
    pub count: Option<usize>,
    /// The type of the group, when the node stands for a proxy group.
    pub kind: Option<String>,
    /// A disabled group is still in the tree, but it is not used.
    pub disabled: bool,
    /// The member the group points at, when the core says which one it is.
    pub current: Option<CurrentMember>,
    pub children: Vec<TreeNode>,
}

/// One row of the table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MemberRow {
    /// An exit group, or the built-in group with the exit groups.
    Group {
        id: String,
        name: String,
        icon: Option<String>,
        /// How many nodes the group holds.
        nodes: usize,
        /// The type of the group.
        kind: String,
    },
    /// A single node, by the name the core knows it by.
    Node {
        id: String,
        name: String,
        subscription: String,
        kind: String,
    },
    /// One of the core's own entries: `DIRECT` or `REJECT`.
    Core { name: String },
}

/// The group the rows belong to, as the core knows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Owner {
    /// The name the core knows the group by.
    pub name: String,
    /// The strategy of the group: only a group the user picks a member of
    /// listens.
    pub kind: GroupKind,
    /// Whether the group holds nodes the user picked by hand.
    pub manual_nodes: bool,
}

/// What can be tested: an exit group or a single node.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TestTarget {
    /// An exit group, by the id the program keeps it by.
    ExitGroup(String),
    /// A node, by the provider it belongs to and the name the core knows it by.
    Node { provider: String, name: String },
}

/// Works out what a member of a group can be tested as.
///
/// A member that is an exit group is tested as a group ✓; a member that is a
/// node is tested as that node ✓ — with the provider it belongs to ✓, so the
/// core finds it ✓.
pub fn test_target(app: &App, member: &str) -> Option<TestTarget> {
    if let Some(group) = app
        .node_groups
        .groups
        .iter()
        .find(|group| group.name == member)
    {
        return Some(TestTarget::ExitGroup(group.id.clone()));
    }
    let node = app.nodes.iter().find(|node| node.runtime_name == member)?;
    Some(TestTarget::Node {
        provider: node.subscription.clone(),
        name: node.runtime_name.clone(),
    })
}

/// Tests what a target is ✓.
fn run_test(target: TestTarget, app: &mut App, cx: &mut Context<App>) {
    match target {
        TestTarget::ExitGroup(id) => app.measure_group_latency(id, cx),
        TestTarget::Node { provider, name } => app.measure_node_speed(provider, name, cx),
    }
}

/// The item of the menu that tests what a group points at ✓.
///
/// The member the group points at is the one that is tested ✓: an exit group
/// is tested as a group ✓, a node is tested as that node ✓.
pub fn test_item(app: &App, group: &str) -> Option<PopupMenuItem> {
    let member = app
        .policy_groups
        .selections
        .get(group)
        .and_then(|selection| selection.now.clone().or_else(|| selection.fixed.clone()))?;
    let target = test_target(app, &member)?;
    Some(
        PopupMenuItem::new("测试延迟").on_click(move |_, window, cx| {
            let Some(app) = app_entity(window, cx) else {
                return;
            };
            app.update(cx, |app, cx| run_test(target.clone(), app, cx));
        }),
    )
}

/// The item of the menu that tests an exit group ✓.
pub fn test_group_item(group_id: &str) -> PopupMenuItem {
    let group_id = group_id.to_string();
    PopupMenuItem::new("测试延迟").on_click(move |_, window, cx| {
        let Some(app) = app_entity(window, cx) else {
            return;
        };
        app.update(cx, |app, cx| {
            app.measure_group_latency(group_id.clone(), cx)
        });
    })
}

/// How the rows of a table can be put into another order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RowOrder {
    /// The rows cannot be dragged.
    None,
    /// The rows are the members of a policy group; the id is the group's.
    Members { group_id: String },
    /// The rows are the exit groups themselves.
    ExitGroups,
}

/// What a dragged row carries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowDrag {
    /// The table the row was dragged from.
    pub table: String,
    /// The member the row stands for.
    pub member: PolicyMember,
    /// The name shown while the row is dragged.
    pub label: String,
}

/// What the delay cell says while the node is being tested ✓.
const TESTING_TEXT: &str = "测速中…";

/// The columns of the table: the key, the name and the width.
const COLUMNS: [(&str, &str, f32); 7] = [
    ("pick", "", 44.),
    ("name", "名称", 320.),
    ("kind", "类型", 110.),
    ("delay", "延迟", 100.),
    ("protocol", "协议", 100.),
    ("subscription", "订阅", 180.),
    ("caps", "能力", 200.),
];

/// The delegate of the table of the members.
pub struct MemberDelegate {
    /// All the rows the table has.
    rows: Vec<MemberRow>,
    /// The rows that are shown, in the order they are shown. They are indexes
    /// into `rows`, so filtering and sorting do not undo each other.
    visible: Vec<usize>,
    /// The columns, their order and widths, the sort and the filter.
    shell: TableShell,
    /// The group the rows belong to.
    owner: Option<Owner>,
    /// How the rows can be put into another order.
    order: RowOrder,
    /// The delay of every node, by the name the core knows it by.
    latency: HashMap<String, Latency>,
    /// What every node can carry, by the name the core knows it by.
    caps: HashMap<String, NodeCaps>,
    /// The node that is being tested right now.
    testing: Option<String>,
    /// What the core says about every group, by the name of the group.
    selections: HashMap<String, GroupSelection>,
    /// The member the group points at.
    active: Option<String>,
    /// The exit groups that are ticked for the batch action.
    ticked: Vec<String>,
    /// The row a dragged row is over right now, and where in it the pointer is.
    drag_over: Option<DragOver>,
}

/// Where a dragged row is over right now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DragOver {
    /// The row the pointer is over.
    pub row: usize,
    /// Whether the pointer is in the lower half of the row, so the dragged row
    /// goes after the one it is over.
    pub after: bool,
}

impl DragOver {
    /// The row the pointer is over, and which side of it the dragged row goes.
    pub fn at<T>(row: usize, event: &DragMoveEvent<T>) -> Self {
        Self {
            row,
            after: Self::after(event),
        }
    }

    /// Whether the pointer is over the element at all.
    pub fn inside<T>(event: &DragMoveEvent<T>) -> bool {
        pointer_is_over(event.bounds, event.event.position)
    }

    /// Whether the pointer is in the lower half of the element, so what is
    /// dragged goes after it.
    pub fn after<T>(event: &DragMoveEvent<T>) -> bool {
        let height = f32::from(event.bounds.size.height);
        let y = f32::from(event.event.position.y - event.bounds.origin.y).clamp(0., height);
        y > height / 2.
    }
}

/// The line that shows where what is dragged goes.
///
/// It sits on the edge of the row the pointer is over — the top edge when it
/// goes before the row, the bottom edge when it goes after it — and spans the
/// whole row. That is the way the table draws the line of a column that is
/// dragged to another place.
pub fn drop_line(after: bool, cx: &gpui_kit::App) -> Div {
    let line = div()
        .absolute()
        .left_0()
        .right_0()
        .h(px(2.))
        .bg(cx.theme().drag_border);
    if after {
        line.bottom_0()
    } else {
        line.top_0()
    }
}

/// Whether a pointer at `position` is over an element with the given `bounds`.
///
/// Every element that listens to a drag move is asked on every move of the
/// pointer, whether the pointer is over it or not. Only the one under the
/// pointer may answer.
pub fn pointer_is_over(bounds: Bounds<Pixels>, position: Point<Pixels>) -> bool {
    bounds.contains(&position)
}

/// The place a dragged row takes when it is dropped on the row at `to`,
/// counted after the dragged row was taken out.
///
/// `from` is the place the dragged row had, `after` says whether it goes
/// behind the row it was dropped on.
pub fn place_of(from: usize, to: usize, after: bool) -> usize {
    match (from < to, after) {
        // The row it was dropped on moves up one place when the dragged row
        // came from before it.
        (true, false) => to - 1,
        (true, true) => to,
        (false, false) => to,
        (false, true) => to + 1,
    }
}

impl MemberDelegate {
    /// A delegate over no rows.
    pub fn new() -> Self {
        Self {
            rows: Vec::new(),
            visible: Vec::new(),
            shell: TableShell::new(columns()),
            owner: None,
            order: RowOrder::None,
            latency: HashMap::new(),
            caps: HashMap::new(),
            testing: None,
            selections: HashMap::new(),
            active: None,
            ticked: Vec::new(),
            drag_over: None,
        }
    }

    /// Puts the given rows in place of the old ones.
    ///
    /// Answers whether anything changed, so the table is only drawn again when
    /// it has to be.
    #[allow(clippy::too_many_arguments)]
    pub fn set_rows(
        &mut self,
        rows: &[MemberRow],
        owner: Option<Owner>,
        order: RowOrder,
        latency: &HashMap<String, Latency>,
        caps: &HashMap<String, NodeCaps>,
        testing: Option<&str>,
        selections: &HashMap<String, GroupSelection>,
        active: Option<&str>,
        ticked: &[String],
    ) -> bool {
        let testing = testing.map(str::to_string);
        let active = active.map(str::to_string);
        if self.rows == rows
            && self.owner == owner
            && self.order == order
            && self.latency == *latency
            && self.caps == *caps
            && self.testing == testing
            && self.selections == *selections
            && self.active == active
            && self.ticked == ticked
        {
            return false;
        }
        self.rows = rows.to_vec();
        self.owner = owner;
        self.order = order;
        self.latency = latency.clone();
        self.caps = caps.clone();
        self.testing = testing;
        self.selections = selections.clone();
        self.active = active;
        self.ticked = ticked.to_vec();
        self.rebuild_rows();
        true
    }

    /// Whether the row can be ticked for the batch action: only an exit group
    /// can, not a node and not one of the core's own entries.
    pub fn can_tick(&self, row_ix: usize) -> bool {
        match self.row(row_ix) {
            Some(MemberRow::Group { id, .. }) => id != DEFAULT_GROUP_ID,
            _ => false,
        }
    }

    /// What dragging the row carries, when the row can be dragged.
    ///
    /// A row cannot be dragged while the rows are filtered or sorted: the
    /// places of the rows on the screen are not the places of the members then.
    pub fn drag_of(&self, row_ix: usize) -> Option<RowDrag> {
        if self.order == RowOrder::None
            || !self.shell.keyword().is_empty()
            || self.shell.sort().is_some()
        {
            return None;
        }
        let (member, label) = match self.row(row_ix)? {
            MemberRow::Group { id, name, .. } => {
                // The two built-in groups stay where they are.
                if id == DEFAULT_GROUP_ID || id == crate::features::node_groups::FALLBACK_EXIT_ID {
                    return None;
                }
                (PolicyMember::Group { id: id.clone() }, name.clone())
            }
            MemberRow::Node { id, name, .. } => {
                (PolicyMember::Node { id: id.clone() }, name.clone())
            }
            MemberRow::Core { .. } => return None,
        };
        Some(RowDrag {
            table: self.table_key(),
            member,
            label,
        })
    }

    /// What clicking the row does: it makes the group use that member.
    pub fn pick_action(&self, row_ix: usize) -> ClickAction {
        let row = self.row(row_ix)?;
        let Some(owner) = &self.owner else {
            return None;
        };
        let name = match row {
            MemberRow::Group { name, .. }
            | MemberRow::Node { name, .. }
            | MemberRow::Core { name } => name.as_str(),
        };
        super::pick_member(Some(&owner.name), name, owner.kind, owner.manual_nodes)
    }

    /// The table the rows belong to, so a drop knows whether it is one of its
    /// own rows.
    fn table_key(&self) -> String {
        match &self.order {
            RowOrder::None => String::new(),
            RowOrder::Members { group_id } => policy_tree_id(group_id),
            RowOrder::ExitGroups => EXIT_ALL_ID.to_string(),
        }
    }

    /// The ids of the rows that can be ticked: the exit groups of the table.
    fn tickable_ids(&self) -> Vec<String> {
        (0..self.visible.len())
            .filter_map(|row_ix| match self.row(row_ix) {
                Some(MemberRow::Group { id, .. }) if id != DEFAULT_GROUP_ID => Some(id.clone()),
                _ => None,
            })
            .collect()
    }

    /// The row that is shown at the given place.
    fn row(&self, row_ix: usize) -> Option<&MemberRow> {
        self.visible.get(row_ix).map(|&row| &self.rows[row])
    }

    /// The name of a row, which the filter and the sort go by.
    fn name_of(row: &MemberRow) -> &str {
        match row {
            MemberRow::Group { name, .. }
            | MemberRow::Node { name, .. }
            | MemberRow::Core { name } => name,
        }
    }

    /// The name of the node whose delay the row shows.
    fn delay_name_of(&self, row: &MemberRow) -> Option<String> {
        match row {
            MemberRow::Node { name, .. } => Some(name.clone()),
            // A group that was measured itself (through the delay interface of
            // the core, by this window or the panel) shows that shared result;
            // otherwise it shows the delay of the node it points at.
            MemberRow::Group { name, .. } => {
                if self.latency.contains_key(name) {
                    Some(name.clone())
                } else {
                    self.selections.get(name).and_then(|s| s.now.clone())
                }
            }
            MemberRow::Core { .. } => None,
        }
    }

    /// Whether a row is kept by the filter.
    fn keeps(&self, row: &MemberRow) -> bool {
        if self.shell.keyword().is_empty() {
            return true;
        }
        if self.shell.matches(Self::name_of(row)) {
            return true;
        }
        match row {
            MemberRow::Node {
                subscription, kind, ..
            } => self.shell.matches(subscription) || self.shell.matches(&protocol_label(kind)),
            _ => false,
        }
    }

    /// Sorts the rows that are shown by the column that is sorted.
    fn sort_rows(&mut self) {
        let Some((key, order)) = self.shell.sort() else {
            return;
        };
        let rows = &self.rows;
        let latency = &self.latency;
        let selections = &self.selections;
        let delay = |row: &MemberRow| -> Option<u128> {
            let name = match row {
                MemberRow::Node { name, .. } => Some(name.clone()),
                MemberRow::Group { name, .. } => {
                    if latency.contains_key(name) {
                        Some(name.clone())
                    } else {
                        selections.get(name).and_then(|s| s.now.clone())
                    }
                }
                MemberRow::Core { .. } => None,
            }?;
            match latency.get(&name) {
                Some(Latency::Measured { rtt, .. }) => Some(rtt.as_millis()),
                _ => None,
            }
        };
        self.visible.sort_by(|left, right| {
            let (left, right) = (&rows[*left], &rows[*right]);
            let ordering = match key {
                "name" => Self::name_of(left).cmp(Self::name_of(right)),
                "delay" => match (delay(left), delay(right)) {
                    (Some(x), Some(y)) => x.cmp(&y),
                    (Some(_), None) => std::cmp::Ordering::Less,
                    (None, Some(_)) => std::cmp::Ordering::Greater,
                    (None, None) => Self::name_of(left).cmp(Self::name_of(right)),
                },
                _ => std::cmp::Ordering::Equal,
            };
            if order == ColumnSort::Descending {
                ordering.reverse()
            } else {
                ordering
            }
        });
    }

    /// The cell that ticks an exit group for the batch action.
    fn pick_cell(&self, id: &str, row_ix: usize) -> AnyElement {
        if !self.can_tick(row_ix) {
            return div().into_any_element();
        }
        let Some(MemberRow::Group {
            id: group_id, name, ..
        }) = self.row(row_ix)
        else {
            return div().into_any_element();
        };
        let ticked = self.ticked.iter().any(|ticked| ticked == group_id);
        let group_id = group_id.clone();
        // The box sits in the middle of the cell, the way the box of the
        // header does, so the two line up.
        div()
            .w_full()
            .flex()
            .items_center()
            .justify_center()
            .child(
                Checkbox::new(SharedString::from(id.to_string()))
                    .checked(ticked)
                    .accessibility_label(format!("选中 {name}"))
                    .on_click(move |_, window, cx| {
                        // Ticking a group must not make the group use it.
                        cx.stop_propagation();
                        if let Some(app) = app_entity(window, cx) {
                            app.update(cx, |app, cx| {
                                app.toggle_exit_group_selection(&group_id, cx)
                            });
                        }
                    }),
            )
            .into_any_element()
    }

    /// The cell with the name of the row, which can be dragged.
    fn name_cell(&self, id: &str, row_ix: usize, cx: &mut Context<TableState<Self>>) -> AnyElement {
        let Some(row) = self.row(row_ix) else {
            return div().into_any_element();
        };
        let (name, icon) = match row {
            MemberRow::Group { name, icon, .. } => (name.clone(), icon.clone()),
            MemberRow::Node { name, .. } | MemberRow::Core { name } => (name.clone(), None),
        };
        let active = self.active.as_deref() == Some(name.as_str());
        let mut content = div()
            .id(SharedString::from(id.to_string()))
            .flex()
            .items_center()
            .gap_2()
            .min_w_0()
            .w_full();
        if active {
            content = content.child(div().size(px(6.)).rounded_full().bg(cx.theme().primary));
        }
        content = content.child(match group_icon_sized(icon.as_deref(), 18., cx) {
            Some(image) => image,
            None => div().size(px(18.)).into_any_element(),
        });
        content
            .child(div().text_sm().truncate().child(name))
            .into_any_element()
    }

    /// The cell as the handle of a row that can be dragged: pressing it and
    /// moving starts the drag, and a row dropped on it takes its place.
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
        let table = self.table_key();
        let target = match self.row(row_ix) {
            Some(MemberRow::Group { id, .. }) => PolicyMember::Group { id: id.clone() },
            Some(MemberRow::Node { id, .. }) => PolicyMember::Node { id: id.clone() },
            _ => return cell,
        };
        let group_id = match &self.order {
            RowOrder::Members { group_id } => group_id.clone(),
            _ => String::new(),
        };
        let label = drag.label.clone();
        let table_entity = cx.entity();
        div()
            .id(SharedString::from(id.to_string()))
            .w_full()
            .h_full()
            .on_drag(drag, move |_drag, _offset, _window, cx| {
                cx.new(|_| RowDragPreview {
                    label: label.clone(),
                })
            })
            .on_drop(move |drag: &RowDrag, window, cx| {
                // Where in the row the pointer was when it was let go: the
                // lower half puts the row after the one it is on.
                let after = table_entity
                    .read(cx)
                    .delegate()
                    .drag_over
                    .is_some_and(|over| over.after);
                table_entity.update(cx, |table, cx| {
                    table.delegate_mut().drag_over = None;
                    cx.notify();
                });
                // A row of another table does not belong here.
                if drag.table != table {
                    return;
                }
                // The two built-in groups stay where they are: nothing is
                // dropped on them.
                if matches!(&target, PolicyMember::Group { id }
                    if id == DEFAULT_GROUP_ID
                        || id == crate::features::node_groups::FALLBACK_EXIT_ID)
                {
                    return;
                }
                let Some(app) = app_entity(window, cx) else {
                    return;
                };
                let moved = drag.member.clone();
                let target = target.clone();
                let group_id = group_id.clone();
                app.update(cx, |app, cx| match group_id.as_str() {
                    "" => {
                        // The exit groups themselves: the dragged one takes the
                        // place of the one it was dropped on.
                        let (PolicyMember::Group { id: moved }, PolicyMember::Group { id: target }) =
                            (&moved, &target)
                        else {
                            return;
                        };
                        let place = {
                            let groups = &app.node_groups.groups;
                            match (
                                groups.iter().position(|group| group.id == *moved),
                                groups.iter().position(|group| group.id == *target),
                            ) {
                                (Some(from), Some(to)) => Some(place_of(from, to, after)),
                                _ => None,
                            }
                        };
                        if let Some(place) = place {
                            app.move_node_group(moved, place, cx);
                        }
                    }
                    group_id => app.move_policy_member(group_id, moved, target, after, cx),
                });
            })
            .child(cell)
            .into_any_element()
    }

    /// The cell with the delay of the node the row shows.
    ///
    /// The delay is plain text ✓ — the colour of the bands says how fast the
    /// node is ✓. A node that is being tested ✓ has no delay yet ✓, so the
    /// cell says so ✓ instead of the delay ✓.
    fn delay_cell(
        &self,
        id: String,
        row_ix: usize,
        cx: &mut Context<TableState<Self>>,
    ) -> AnyElement {
        let Some(row) = self.row(row_ix) else {
            return div().into_any_element();
        };
        let Some(name) = self.delay_name_of(row) else {
            return div().into_any_element();
        };
        let latency = self.latency.get(&name).cloned().unwrap_or(Latency::Pending);
        let testing = self.testing.as_deref() == Some(name.as_str());
        let (text, color) = delay_of(&latency, testing, cx.theme());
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

    /// The text a screen reader reads for the cell.
    fn cell_text(&self, row_ix: usize, col_ix: usize) -> String {
        let Some(row) = self.row(row_ix) else {
            return String::new();
        };
        match self.shell.key_at(col_ix) {
            "name" => Self::name_of(row).to_string(),
            "kind" => match row {
                MemberRow::Group { kind, .. } => kind.clone(),
                _ => String::new(),
            },
            "delay" => self
                .delay_name_of(row)
                .and_then(|name| self.latency.get(&name).cloned())
                .map(|latency| delay_text(&latency, &gpui_kit::component::Theme::default()).0)
                .unwrap_or_default(),
            "protocol" => match row {
                MemberRow::Node { kind, .. } => protocol_label(kind).to_string(),
                _ => String::new(),
            },
            "subscription" => match row {
                MemberRow::Node { subscription, .. } => subscription.clone(),
                _ => String::new(),
            },
            "caps" => self
                .caps_name_of(row)
                .map(|name| self.caps_text(&name))
                .unwrap_or_default(),
            _ => String::new(),
        }
    }

    /// The name of the node whose capabilities the row shows.
    ///
    /// A group shows the capabilities of the node it points at ✓ — the same
    /// node whose delay it shows ✓.
    fn caps_name_of(&self, row: &MemberRow) -> Option<String> {
        match row {
            MemberRow::Node { name, .. } => Some(name.clone()),
            // The capabilities belong to the node a group points at, even when
            // the delay of the group is the one it was measured itself.
            MemberRow::Group { name, .. } => self.selections.get(name).and_then(|s| s.now.clone()),
            MemberRow::Core { .. } => None,
        }
    }

    /// The text of the cell that says what a node can carry.
    fn caps_text(&self, name: &str) -> String {
        let caps = self.caps.get(name).copied().unwrap_or_default();
        let mut parts = Vec::new();
        if caps.udp {
            parts.push("UDP");
        }
        if caps.uot {
            parts.push("UOT");
        }
        if caps.xudp {
            parts.push("XUDP");
        }
        if caps.tfo {
            parts.push("TFO");
        }
        if caps.mptcp {
            parts.push("MPTCP");
        }
        if caps.smux {
            parts.push("SMUX");
        }
        if caps.alive {
            parts.push("存活");
        }
        parts.join(" · ")
    }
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

/// The columns of the table of the members.
fn columns() -> Vec<TableColumn> {
    COLUMNS
        .iter()
        .map(|(key, name, width)| {
            let column = TableColumn {
                // Only the name and the delay are sorted by clicking them.
                sortable: matches!(*key, "name" | "delay"),
                ..TableColumn::new(key, name, *width)
            };
            match *key {
                // The name stays in sight when the table is scrolled sideways.
                "name" => column.fixed_left(),
                // The delays are numbers, so they line up on the right.
                "delay" => column.right(),
                _ => column,
            }
        })
        .collect()
}

impl ShellDelegate for MemberDelegate {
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
        self.sort_rows();
    }
}

impl TableDelegate for MemberDelegate {
    fn columns_count(&self, _: &gpui_kit::App) -> usize {
        self.shell.columns_count()
    }

    fn rows_count(&self, _: &gpui_kit::App) -> usize {
        self.visible.len()
    }

    fn column(&self, col_ix: usize, _: &gpui_kit::App) -> Column {
        self.shell.column(col_ix)
    }

    fn perform_sort(
        &mut self,
        col_ix: usize,
        sort: ColumnSort,
        _window: &mut Window,
        _cx: &mut Context<TableState<Self>>,
    ) {
        self.shell.set_sort(col_ix, sort);
        self.sort_rows();
    }

    /// The menu of a row: a node can be tested, and so can a group.
    fn context_menu(
        &mut self,
        row_ix: usize,
        menu: PopupMenu,
        _window: &mut Window,
        _cx: &mut Context<TableState<Self>>,
    ) -> PopupMenu {
        match self.row(row_ix) {
            Some(MemberRow::Node {
                name, subscription, ..
            }) => {
                let provider = subscription.clone();
                let name = name.clone();
                menu.item(
                    PopupMenuItem::new("测试延迟").on_click(move |_, window, cx| {
                        if let Some(app) = app_entity(window, cx) {
                            app.update(cx, |app, cx| {
                                app.measure_node_speed(provider.clone(), name.clone(), cx)
                            });
                        }
                    }),
                )
            }
            Some(MemberRow::Group { id, name, .. }) => {
                // An exit group is tested as a group ✓; the built-in policy
                // group is tested through the member it points at ✓.
                let id = id.clone();
                let name = name.clone();
                menu.item(
                    PopupMenuItem::new("测试延迟").on_click(move |_, window, cx| {
                        let Some(app) = app_entity(window, cx) else {
                            return;
                        };
                        app.update(cx, |app, cx| {
                            let target =
                                if id == DEFAULT_GROUP_ID {
                                    let member = app.policy_groups.selections.get(&name).and_then(
                                        |selection| {
                                            selection
                                                .now
                                                .clone()
                                                .or_else(|| selection.fixed.clone())
                                        },
                                    );
                                    match member {
                                        Some(member) => test_target(app, &member),
                                        None => None,
                                    }
                                } else {
                                    Some(TestTarget::ExitGroup(id.clone()))
                                };
                            if let Some(target) = target {
                                run_test(target, app, cx);
                            }
                        });
                    }),
                )
            }
            _ => menu,
        }
    }

    fn render_td(
        &mut self,
        row_ix: usize,
        col_ix: usize,
        _window: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let key = self.shell.key_at(col_ix);
        let id = format!("member-cell-{row_ix}-{col_ix}");
        let content: AnyElement = match key {
            // The cells the program draws itself stand in the middle of the
            // row ✓.
            "pick" => cell(format!("{id}-cell"), self.pick_cell(&id, row_ix)),
            "name" => cell(format!("{id}-cell"), self.name_cell(&id, row_ix, cx)),
            "kind" => match self.row(row_ix) {
                Some(MemberRow::Group { kind, .. }) => cell_text(id, kind.clone(), None),
                _ => div().into_any_element(),
            },
            "delay" => self.delay_cell(id.clone(), row_ix, cx),
            "protocol" => match self.row(row_ix) {
                Some(MemberRow::Node { kind, .. }) => cell_text(id, protocol_label(kind), None),
                _ => div().into_any_element(),
            },
            "subscription" => match self.row(row_ix) {
                Some(MemberRow::Node { subscription, .. }) => {
                    cell_text(id, subscription.clone(), None)
                }
                _ => div().into_any_element(),
            },
            "caps" => match self.row(row_ix) {
                // A group shows the capabilities of the node it points at ✓.
                Some(row) => match self.caps_name_of(row) {
                    Some(name) => cell_text(id, self.caps_text(&name), None),
                    None => div().into_any_element(),
                },
                None => div().into_any_element(),
            },
            _ => div().into_any_element(),
        };
        // Every cell of a row that can be dragged is a handle, so the whole
        // row can be dragged and dropped on. The tick box is not one: it is
        // clicked.
        if key == "pick" {
            return content;
        }
        self.draggable(
            &format!("member-drag-{row_ix}-{col_ix}"),
            row_ix,
            content,
            cx,
        )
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
        let mut row = div().id(("member-row", row_ix)).relative();
        if let Some(over) = self.drag_over.filter(|over| over.row == row_ix) {
            row = row.child(drop_line(over.after, cx));
        }
        row.on_drag_move(move |event: &DragMoveEvent<RowDrag>, _window, cx| {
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

    /// The header of a column: the box that ticks every exit group of the table
    /// in the column of the ticks, the name of the column in the others.
    fn render_th(
        &mut self,
        col_ix: usize,
        _window: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        if self.shell.key_at(col_ix) != "pick" {
            return div()
                .w_full()
                .child(self.column(col_ix, cx).name)
                .into_any_element();
        }
        let tickable = self.tickable_ids();
        // A table whose rows cannot be ticked has no box to tick them all with.
        if tickable.is_empty() {
            return div().w_full().into_any_element();
        }
        let all = tickable.iter().all(|id| self.ticked.contains(id));
        div()
            .w_full()
            .flex()
            .items_center()
            .justify_center()
            .child(
                Checkbox::new(SharedString::from("member-tick-all"))
                    .checked(all)
                    .accessibility_label("全选")
                    .on_click(move |_, window, cx| {
                        let Some(app) = app_entity(window, cx) else {
                            return;
                        };
                        app.update(cx, |app, cx| {
                            app.set_exit_groups_ticked(&tickable, !all, cx)
                        });
                    }),
            )
            .into_any_element()
    }

    fn cell_label(&self, row_ix: usize, col_ix: usize, _: &gpui_kit::App) -> Option<SharedString> {
        let text = self.cell_text(row_ix, col_ix);
        (!text.is_empty()).then(|| text.into())
    }

    /// The width the column needs to show its content whole.
    fn fit_column(
        &mut self,
        col_ix: usize,
        _window: &mut Window,
        _cx: &mut Context<TableState<Self>>,
    ) -> Option<Pixels> {
        let mut widest = 0.0f32;
        for row_ix in 0..self.visible.len() {
            let text = self.cell_text(row_ix, col_ix);
            widest = widest.max(measure_text_width(&text.into(), px(14.), _window));
        }
        let header = self.shell.name_at(col_ix);
        let mut header_width = measure_text_width(&header.into(), px(14.), _window);
        if self.shell.sortable_at(col_ix) {
            header_width += 16.;
        }
        widest = widest.max(header_width);
        Some(px(widest))
    }
}

/// What is shown while a row is dragged.
struct RowDragPreview {
    label: String,
}

impl Render for RowDragPreview {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_2()
            .py_1()
            .rounded(cx.theme().radius)
            .bg(cx.theme().background)
            .border_1()
            .border_color(cx.theme().border)
            .text_sm()
            .child(self.label.clone())
    }
}

/// The keyword box of the table, which also listens to the rows that are
/// clicked.
pub struct MemberTable {
    controls: Entity<TableControls<MemberDelegate>>,
    _rows: Subscription,
}

impl MemberTable {
    /// Creates the controls of the given table.
    pub fn new(
        window: &mut Window,
        cx: &mut Context<Self>,
        table: Entity<TableState<MemberDelegate>>,
    ) -> Self {
        let controls =
            cx.new(|cx| TableControls::new(window, cx, table.clone(), "member-table", &[]));
        let rows = cx.subscribe_in(
            &table,
            window,
            |_this, table, event: &TableEvent, window, cx| {
                if let TableEvent::SelectRow(row_ix) = event {
                    if let Some(action) = table.read(cx).delegate().pick_action(*row_ix) {
                        action(window, cx);
                    }
                }
            },
        );
        Self {
            controls,
            _rows: rows,
        }
    }
}

impl Render for MemberTable {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .justify_end()
            .child(self.controls.clone())
    }
}

/// What the menu of a node of the tree is built from.
pub type TreeMenu = Rc<dyn Fn(&str, PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu>;

/// What the tree draws next to the name of a node ✓.
#[derive(Clone, Debug, Default)]
struct NodeExtra {
    /// The address of the icon of the group, if it has one.
    icon: Option<String>,
    /// How many nodes the group holds.
    count: Option<usize>,
    /// The type of the group.
    kind: Option<String>,
    /// The member the group points at.
    current: Option<CurrentMember>,
}

/// The icon, the count and the current member of every node, by its id.
type NodeExtras = HashMap<String, NodeExtra>;

/// Where the lines of a row of the tree go.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeRow {
    /// How deep the node is; a root is 0.
    pub depth: usize,
    /// Whether the node is the last one of its parent.
    pub last: bool,
    /// For every level above the node, whether the node of that level has a
    /// next sibling, so the line of that level goes on below the node.
    pub open: Vec<bool>,
    /// The id of the parent of the node; a root has none.
    pub parent: String,
}

/// Where the lines of every row of the tree go, by the id of the node.
///
/// The lines follow the tree the page holds, so they are worked out before the
/// tree is drawn: the rows of the tree are drawn by the tree component, which
/// cannot be asked about its neighbours while it draws them.
pub fn tree_layout(nodes: &[TreeNode]) -> HashMap<String, TreeRow> {
    fn walk(
        nodes: &[TreeNode],
        depth: usize,
        open: &[bool],
        parent: &str,
        out: &mut HashMap<String, TreeRow>,
    ) {
        let count = nodes.len();
        for (at, node) in nodes.iter().enumerate() {
            let last = at + 1 == count;
            out.insert(
                node.id.clone(),
                TreeRow {
                    depth,
                    last,
                    open: open.to_vec(),
                    parent: parent.to_string(),
                },
            );
            let mut above = open.to_vec();
            above.push(!last);
            walk(&node.children, depth + 1, &above, &node.id, out);
        }
    }
    let mut out = HashMap::new();
    walk(nodes, 0, &[], "", &mut out);
    out
}

/// The tree of the groups, kept in the window so that it stays where it was.
pub struct GroupTree {
    /// The name of the tree, so a node of another tree is not dropped here.
    key: &'static str,
    state: Entity<TreeState>,
    /// The icon and the count of every node, by its id.
    extras: Rc<NodeExtras>,
    /// Where the lines of every row go, by the id of the node.
    layout: Rc<HashMap<String, TreeRow>>,
    /// The nodes the tree showed when its items were last put in.
    shown: Vec<TreeNode>,
    /// What the menu of a node is built from.
    menu: TreeMenu,
    /// The node a dragged node is over right now, and where in it the pointer
    /// is.
    drag_over: Option<TreeDragOver>,
    _selection: Subscription,
}

/// Where a dragged node of the tree is over right now.
#[derive(Clone, Debug, PartialEq)]
struct TreeDragOver {
    /// The id of the node the pointer is over.
    id: String,
    /// Whether the pointer is in the lower half of the row, so the dragged node
    /// goes after the one it is over.
    after: bool,
}

impl GroupTree {
    /// Creates a tree that tells the program which node is picked.
    pub fn new(
        window: &mut Window,
        cx: &mut Context<Self>,
        app: Entity<App>,
        key: &'static str,
        policy: bool,
        menu: TreeMenu,
    ) -> Self {
        let state = cx.new(|cx| TreeState::new(cx));
        let selection = cx.observe_in(&state, window, move |_tree, state, _window, cx| {
            let picked = state
                .read(cx)
                .selected_item()
                .map(|item| item.id.to_string());
            app.update(cx, |app, cx| {
                if policy {
                    app.set_policy_tree_selection(picked, cx);
                } else {
                    app.set_exit_tree_selection(picked, cx);
                }
            });
        });
        Self {
            key,
            state,
            extras: Rc::new(NodeExtras::new()),
            layout: Rc::new(HashMap::new()),
            shown: Vec::new(),
            menu,
            drag_over: None,
            _selection: selection,
        }
    }

    /// Puts the given nodes into the tree when they are not the ones it shows,
    /// and makes the tree show the node that is picked.
    pub fn set_nodes(
        &mut self,
        nodes: &[TreeNode],
        selection: Option<&str>,
        cx: &mut Context<Self>,
    ) {
        if self.shown != nodes {
            // The nodes that are open stay open.
            let open: Vec<String> = all_ids(nodes)
                .into_iter()
                .filter(|id| self.is_open(id, cx))
                .collect();
            self.extras = Rc::new(extras_of(nodes));
            self.layout = Rc::new(tree_layout(nodes));
            let items: Vec<TreeItem> = nodes.iter().map(|node| tree_item(node, &open)).collect();
            self.state
                .update(cx, |state, cx| state.set_items(items, cx));
            self.shown = nodes.to_vec();
        }
        let current = self
            .state
            .read(cx)
            .selected_item()
            .map(|item| item.id.to_string());
        let wanted = settled_selection(selection, nodes);
        if current != wanted {
            if let Some(wanted) = wanted {
                let id = SharedString::from(wanted);
                let ix = self.state.read(cx).index_of(&id);
                self.state
                    .update(cx, |state, cx| state.set_selected_index(ix, cx));
            }
        }
    }

    /// Whether the node with the given id is open right now.
    fn is_open(&self, id: &str, cx: &mut Context<Self>) -> bool {
        let id = SharedString::from(id);
        let state = self.state.read(cx);
        state
            .index_of(&id)
            .and_then(|ix| state.entry(ix))
            .is_some_and(|entry| entry.is_expanded())
    }
}

impl Render for GroupTree {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let extras = self.extras.clone();
        let layout = self.layout.clone();
        let builder = self.menu.clone();
        let key = self.key;
        let drag_over = self.drag_over.clone();
        let tree = cx.entity();
        Tree::new(&self.state, move |ix, entry, _selected, _window, cx| {
            let item = entry.item();
            let id = item.id.to_string();
            let extra = extras.get(item.id.as_ref()).cloned().unwrap_or_default();
            let (icon, count, kind, current) = (extra.icon, extra.count, extra.kind, extra.current);
            // Where the lines of the levels above go, whether the node is the
            // last one of its parent, and who its parent is: all of it follows
            // the tree the page holds and was worked out before this row was
            // drawn.
            let (depth, last, open, parent) = match layout.get(item.id.as_ref()) {
                Some(row) => (row.depth, row.last, row.open.clone(), row.parent.clone()),
                None => (entry.depth(), true, Vec::new(), String::new()),
            };
            let line = cx.theme().border;
            let mut row = div()
                .id(SharedString::from(format!("group-tree-row-{ix}")))
                .relative()
                .flex()
                .items_center()
                .gap_2()
                .w_full()
                .min_w_0()
                .h(px(ROW_HEIGHT));
            // The line that shows where a dragged node goes sits on the edge
            // of the row the pointer is over.
            if let Some(over) = drag_over.as_ref().filter(|over| over.id == id) {
                row = row.child(drop_line(over.after, cx));
            }
            if depth > 0 {
                let mut guides = div()
                    .relative()
                    .flex_shrink_0()
                    .h_full()
                    .w(px(INDENT * depth as f32));
                for (level, goes_on) in open.iter().enumerate() {
                    let x = INDENT * level as f32 + INDENT / 2.;
                    if level + 1 < depth {
                        // The line of a level above goes on below the node when
                        // the node of that level has a next sibling.
                        if *goes_on {
                            guides = guides.child(
                                div()
                                    .absolute()
                                    .left(px(x))
                                    .top_0()
                                    .bottom_0()
                                    .w(px(1.))
                                    .bg(line),
                            );
                        }
                    } else {
                        // The elbow from the line of the parent to the node.
                        guides = guides
                            .child(
                                div()
                                    .absolute()
                                    .left(px(x))
                                    .top_0()
                                    .h(px(ROW_HEIGHT / 2.))
                                    .w(px(1.))
                                    .bg(line),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .left(px(x))
                                    .top(px(ROW_HEIGHT / 2.))
                                    .w(px(INDENT / 2.))
                                    .h(px(1.))
                                    .bg(line),
                            );
                        if !last {
                            guides = guides.child(
                                div()
                                    .absolute()
                                    .left(px(x))
                                    .top(px(ROW_HEIGHT / 2.))
                                    .bottom_0()
                                    .w(px(1.))
                                    .bg(line),
                            );
                        }
                    }
                }
                row = row.child(guides);
            }
            row = row.child(match group_icon_sized(icon.as_deref(), 18., cx) {
                Some(image) => image,
                None => div().size(px(18.)).into_any_element(),
            });
            row = row.child(div().text_sm().truncate().child(item.label.clone()));
            // The member the group points at ✓: the one the core uses now ✓,
            // or the pinned one ✓ — which is marked as pinned ✓.
            if let Some(current) = current {
                let text = if current.pinned {
                    format!("固定 · {}", current.name)
                } else {
                    format!("· {}", current.name)
                };
                row = row.child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .truncate()
                        .child(text),
                );
            }
            if let Some(count) = count {
                row = row.child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(format!("{count}")),
                );
            }
            if let Some(kind) = kind {
                row = row.child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(kind),
                );
            }
            if can_drag(&id, &parent) {
                let label = item.label.to_string();
                let target_id = id.clone();
                let target_parent = parent.clone();
                let move_id = id.clone();
                let tree_for_move = tree.clone();
                let tree_for_drop = tree.clone();
                row = row
                    .on_drag_move(move |event: &DragMoveEvent<TreeDrag>, _window, cx| {
                        // Every row is asked on every move of the pointer: only
                        // the one under the pointer answers, and a row the
                        // pointer left takes its line away.
                        if !DragOver::inside(event) {
                            tree_for_move.update(cx, |tree, cx| {
                                if tree.drag_over.as_ref().map(|over| over.id.as_str())
                                    == Some(move_id.as_str())
                                {
                                    tree.drag_over = None;
                                    cx.notify();
                                }
                            });
                            return;
                        }
                        let wanted = TreeDragOver {
                            id: move_id.clone(),
                            after: DragOver::after(event),
                        };
                        tree_for_move.update(cx, |tree, cx| {
                            if tree.drag_over.as_ref() != Some(&wanted) {
                                tree.drag_over = Some(wanted);
                                cx.notify();
                            }
                        });
                    })
                    .on_drag(
                        TreeDrag {
                            tree: key,
                            id: id.clone(),
                            parent: parent.clone(),
                            label: label.clone(),
                        },
                        move |_drag, _offset, _window, cx| {
                            cx.new(|_| RowDragPreview {
                                label: label.clone(),
                            })
                        },
                    )
                    .on_drop(move |drag: &TreeDrag, window, cx| {
                        // A node of another tree does not belong here.
                        if drag.tree != key {
                            return;
                        }
                        // Where in the row the pointer was when it was let go:
                        // the lower half puts the node after the one it is on.
                        let after = tree_for_drop
                            .read(cx)
                            .drag_over
                            .as_ref()
                            .is_some_and(|over| over.id == target_id && over.after);
                        tree_for_drop.update(cx, |tree, cx| {
                            tree.drag_over = None;
                            cx.notify();
                        });
                        let Some(moved) =
                            tree_move(&drag.id, &drag.parent, &target_id, &target_parent)
                        else {
                            return;
                        };
                        let Some(app) = app_entity(window, cx) else {
                            return;
                        };
                        app.update(cx, |app, cx| match moved {
                            TreeMove::PolicyGroups { moved, target } => {
                                let place = {
                                    let groups = &app.policy_groups.groups;
                                    match (
                                        groups.iter().position(|group| group.id == moved),
                                        groups.iter().position(|group| group.id == target),
                                    ) {
                                        (Some(from), Some(to)) => Some(place_of(from, to, after)),
                                        _ => None,
                                    }
                                };
                                if let Some(place) = place {
                                    app.move_policy_group(&moved, place, cx);
                                }
                            }
                            TreeMove::ExitGroups { moved, target } => {
                                let place = {
                                    let groups = &app.node_groups.groups;
                                    match (
                                        groups.iter().position(|group| group.id == moved),
                                        groups.iter().position(|group| group.id == target),
                                    ) {
                                        (Some(from), Some(to)) => Some(place_of(from, to, after)),
                                        _ => None,
                                    }
                                };
                                if let Some(place) = place {
                                    app.move_node_group(&moved, place, cx);
                                }
                            }
                            TreeMove::Members {
                                group_id,
                                moved,
                                target,
                            } => app.move_policy_member(&group_id, moved, target, after, cx),
                        });
                    });
            } else {
                // A node that cannot be dropped on shows no line.
                let tree_for_move = tree.clone();
                row = row.on_drag_move(move |event: &DragMoveEvent<TreeDrag>, _window, cx| {
                    // Only when the pointer is over this node: every row is
                    // asked on every move.
                    if !DragOver::inside(event) {
                        return;
                    }
                    tree_for_move.update(cx, |tree, cx| {
                        if tree.drag_over.is_some() {
                            tree.drag_over = None;
                            cx.notify();
                        }
                    });
                });
            }
            ListItem::new(("group-tree-row", ix)).child(row)
        })
        .context_menu(move |_ix, entry, menu, window, cx| {
            builder(entry.item().id.as_ref(), menu, window, cx)
        })
    }
}

/// The tree on the left of the tab.
pub fn tree_panel(
    window: &mut Window,
    cx: &mut Context<App>,
    key: &'static str,
    policy: bool,
    menu: TreeMenu,
    nodes: &[TreeNode],
    selection: Option<&str>,
) -> AnyElement {
    let tree = window.use_keyed_state(SharedString::from(key), cx, |window, cx| {
        let app = app_entity(window, cx).expect("the page is drawn by the application");
        GroupTree::new(window, cx, app, key, policy, menu)
    });
    tree.update(cx, |tree, cx| tree.set_nodes(nodes, selection, cx));
    div()
        .w(px(280.))
        .h_full()
        .flex_shrink_0()
        .border_r_1()
        .border_color(cx.theme().border)
        .child(tree)
        .into_any_element()
}

/// The table of the next level on the right of the tab.
#[allow(clippy::too_many_arguments)]
pub fn member_panel(
    app: &App,
    window: &mut Window,
    cx: &mut Context<App>,
    key: &'static str,
    controls_key: &'static str,
    rows: &[MemberRow],
    owner: Option<Owner>,
    order: RowOrder,
    empty: &str,
) -> AnyElement {
    let table = window.use_keyed_state(SharedString::from(key), cx, |window, cx| {
        TableState::new(MemberDelegate::new(), window, cx)
            .sortable(true)
            .row_selectable(true)
            .col_selectable(false)
            // The ticks are the table's own selection of several rows.
            .select_on_modifier_click(false)
    });
    let active = owner
        .as_ref()
        .and_then(|owner| app.policy_groups.selections.get(&owner.name))
        .and_then(|selection| selection.now.as_deref());
    table.update(cx, |table, cx| {
        // The table is only drawn again when its rows changed.
        if table.delegate_mut().set_rows(
            rows,
            owner,
            order,
            &app.subscriptions.latency,
            &app.subscriptions.node_caps,
            app.subscriptions.latency_target.as_deref(),
            &app.policy_groups.selections,
            active,
            &app.node_groups.selected,
        ) {
            cx.notify();
        }
    });
    let controls = window.use_keyed_state(SharedString::from(controls_key), cx, |window, cx| {
        MemberTable::new(window, cx, table.clone())
    });
    let content: AnyElement = if rows.is_empty() {
        Empty::new()
            .header(
                EmptyHeader::new()
                    .title(EmptyTitle::new().child(empty.to_string()))
                    .description(EmptyDescription::new().child("在左边选一个分组。")),
            )
            .into_any_element()
    } else {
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
                    .accessibility_label("成员"),
            )
            .into_any_element()
    };
    div()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .flex()
        .flex_col()
        .gap_2()
        .p_3()
        .child(div().flex().items_center().justify_end().child(controls))
        .child(content)
        .into_any_element()
}

/// The ids of every node of the tree.
fn all_ids(nodes: &[TreeNode]) -> Vec<String> {
    let mut ids = Vec::new();
    for node in nodes {
        ids.push(node.id.clone());
        ids.extend(all_ids(&node.children));
    }
    ids
}

/// The icon, the count and the current member of every node, by its id.
fn extras_of(nodes: &[TreeNode]) -> NodeExtras {
    let mut extras = HashMap::new();
    for node in nodes {
        extras.insert(
            node.id.clone(),
            NodeExtra {
                icon: node.icon.clone(),
                count: node.count,
                kind: node.kind.clone(),
                current: node.current.clone(),
            },
        );
        extras.extend(extras_of(&node.children));
    }
    extras
}

/// A node of the tree, as the item the tree component holds.
fn tree_item(node: &TreeNode, open: &[String]) -> TreeItem {
    TreeItem::new(node.id.clone(), node.label.clone())
        .children(node.children.iter().map(|child| tree_item(child, open)))
        .expanded(open.iter().any(|id| id == &node.id))
        .disabled(node.disabled)
}

#[cfg(test)]
mod tests {
    // The parent's glob import brings in `gpui_kit::*`, whose `test` module
    // shadows the built-in `#[test]` attribute, so the imports are explicit.
    use super::{
        can_drag, exit_tree_nodes, place_of, pointer_is_over, policy_tree_nodes,
        rows_for_selection, settled_selection, tree_layout, tree_move, CurrentMember,
        MemberDelegate, MemberRow, Owner, RowOrder, TreeMove, TreeNode, EXIT_ALL_ID, FALLBACK_ID,
    };
    use crate::features::node_groups::{self, GroupKind, NodeGroup};
    use crate::features::policy_groups::{
        GroupSelection, PolicyGroup, PolicyMember, DEFAULT_GROUP_ID, DEFAULT_GROUP_NAME,
    };
    use crate::features::subscription_manager::nodes::{NodeCaps, NodeEntry};
    use crate::pages::components::data_table::ShellDelegate as _;
    use gpui_kit::component::table::ColumnSort;
    use gpui_kit::{px, size, Bounds, Point};
    use std::collections::HashMap;

    fn exit(id: &str, name: &str, nodes: &[&str]) -> NodeGroup {
        let mut group = NodeGroup::new(name.to_string());
        group.id = id.to_string();
        group.nodes = nodes.iter().map(|name| name.to_string()).collect();
        group
    }

    fn policy(id: &str, name: &str, members: Vec<PolicyMember>) -> PolicyGroup {
        let mut group = PolicyGroup::new(name.to_string());
        group.id = id.to_string();
        group.members = members;
        group
    }

    fn node(name: &str) -> NodeEntry {
        NodeEntry {
            id: format!("sub/{name}"),
            subscription: "sub".to_string(),
            node: name.to_string(),
            runtime_name: name.to_string(),
            kind: "vless".to_string(),
            server: String::new(),
            port: None,
        }
    }

    fn group_member(id: &str) -> PolicyMember {
        PolicyMember::Group { id: id.to_string() }
    }

    fn node_member(name: &str) -> PolicyMember {
        PolicyMember::Node {
            id: format!("sub/{name}"),
        }
    }

    fn node_row(name: &str) -> MemberRow {
        MemberRow::Node {
            id: format!("sub/{name}"),
            name: name.to_string(),
            subscription: "sub".to_string(),
            kind: "vless".to_string(),
        }
    }

    /// The nodes of every exit group, the way the program keeps them.
    fn members_of(exits: &[NodeGroup], nodes: &[NodeEntry]) -> HashMap<String, Vec<String>> {
        exits
            .iter()
            .map(|group| {
                (
                    group.id.clone(),
                    node_groups::matching_nodes(group, nodes)
                        .into_iter()
                        .map(|node| node.runtime_name.clone())
                        .collect(),
                )
            })
            .collect()
    }

    fn ids(nodes: &[TreeNode]) -> Vec<String> {
        nodes.iter().map(|node| node.id.clone()).collect()
    }

    #[allow(clippy::type_complexity)]
    fn the_groups() -> (
        Vec<PolicyGroup>,
        PolicyGroup,
        Vec<NodeGroup>,
        HashMap<String, Vec<String>>,
        Vec<NodeEntry>,
    ) {
        let default = policy(
            DEFAULT_GROUP_ID,
            DEFAULT_GROUP_NAME,
            vec![group_member("g1"), group_member("g2")],
        );
        let media = policy(
            "p-media",
            "媒体",
            vec![
                PolicyMember::Group {
                    id: DEFAULT_GROUP_ID.to_string(),
                },
                group_member("g1"),
                node_member("01"),
            ],
        );
        let fallback = policy(
            crate::features::node_groups::FALLBACK_EXIT_ID,
            crate::features::node_groups::FALLBACK_EXIT_NAME,
            vec![
                PolicyMember::Group {
                    id: DEFAULT_GROUP_ID.to_string(),
                },
                group_member("g1"),
            ],
        );
        let exits = vec![
            exit("g1", "香港", &["01", "02"]),
            exit("g2", "台湾", &["03"]),
        ];
        let nodes = vec![node("01"), node("02"), node("03")];
        let members = members_of(&exits, &nodes);
        (vec![default, media], fallback, exits, members, nodes)
    }
    #[test]
    fn the_policy_tree_holds_the_built_in_group_first_and_the_fallback_last() {
        let (policies, fallback, exits, members, _) = the_groups();
        let tree = policy_tree_nodes(
            &policies,
            Some(&fallback),
            &exits,
            &members,
            &Default::default(),
        );
        assert_eq!(
            ids(&tree),
            [
                format!("policy:{DEFAULT_GROUP_ID}"),
                "policy:p-media".to_string(),
                "fallback".to_string()
            ]
        );
    }

    #[test]
    fn the_policy_tree_stops_at_the_exit_groups() {
        let (policies, fallback, exits, members, _) = the_groups();
        let tree = policy_tree_nodes(
            &policies,
            Some(&fallback),
            &exits,
            &members,
            &Default::default(),
        );
        // The single node is not in the tree, and the built-in group is not
        // repeated under the group that holds it.
        assert_eq!(
            ids(&tree[1].children),
            ["exit:g1@policy:p-media".to_string()]
        );
        // The built-in group holds the exit groups.
        assert_eq!(
            ids(&tree[0].children),
            [
                format!("exit:g1@policy:{DEFAULT_GROUP_ID}"),
                format!("exit:g2@policy:{DEFAULT_GROUP_ID}")
            ]
        );
        // How many nodes a group holds is written next to it.
        assert_eq!(tree[0].children[0].count, Some(2));
    }

    #[test]
    fn the_policy_tree_leaves_out_members_that_are_gone() {
        let (mut policies, fallback, exits, members, _) = the_groups();
        policies[1].members = vec![group_member("gone"), node_member("gone")];
        let tree = policy_tree_nodes(
            &policies,
            Some(&fallback),
            &exits,
            &members,
            &Default::default(),
        );
        assert!(tree[1].children.is_empty());
    }

    #[test]
    fn the_tree_and_the_rows_leave_out_the_group_itself() {
        let (mut policies, fallback, exits, members, nodes) = the_groups();
        // The built-in group holds itself: the member is ignored.
        policies[0].members = vec![
            PolicyMember::Group {
                id: DEFAULT_GROUP_ID.to_string(),
            },
            group_member("g1"),
        ];
        let tree = policy_tree_nodes(
            &policies,
            Some(&fallback),
            &exits,
            &members,
            &Default::default(),
        );
        assert_eq!(
            ids(&tree[0].children),
            [format!("exit:g1@policy:{DEFAULT_GROUP_ID}")]
        );
        let rows = rows_for_selection(
            Some(&format!("policy:{DEFAULT_GROUP_ID}")),
            &policies,
            Some(&fallback),
            &exits,
            &members,
            &nodes,
        );
        assert_eq!(
            rows,
            vec![
                MemberRow::Group {
                    id: "g1".to_string(),
                    name: "香港".to_string(),
                    icon: None,
                    kind: "手动选择".to_string(),
                    nodes: 2
                },
                MemberRow::Core {
                    name: "DIRECT".to_string()
                },
                MemberRow::Core {
                    name: "REJECT".to_string()
                },
            ]
        );
    }

    #[test]
    fn the_exit_tree_lists_every_group_under_one_root() {
        let (_, _, exits, members, _) = the_groups();
        let tree = exit_tree_nodes(&exits, &members, &Default::default());
        assert_eq!(
            ids(&tree),
            [
                "exit-all".to_string(),
                "exit:g1".to_string(),
                "exit:g2".to_string()
            ]
        );
        assert!(tree[0].children.is_empty());
    }

    #[test]
    fn the_rows_of_a_policy_group_hold_its_members_and_the_core_entries() {
        let (policies, fallback, exits, members, nodes) = the_groups();
        let rows = rows_for_selection(
            Some("policy:p-media"),
            &policies,
            Some(&fallback),
            &exits,
            &members,
            &nodes,
        );
        assert_eq!(
            rows,
            vec![
                MemberRow::Group {
                    id: DEFAULT_GROUP_ID.to_string(),
                    name: DEFAULT_GROUP_NAME.to_string(),
                    icon: None,
                    kind: "手动选择".to_string(),
                    nodes: 3
                },
                MemberRow::Group {
                    id: "g1".to_string(),
                    name: "香港".to_string(),
                    icon: None,
                    kind: "手动选择".to_string(),
                    nodes: 2
                },
                node_row("01"),
                MemberRow::Core {
                    name: "DIRECT".to_string()
                },
                MemberRow::Core {
                    name: "REJECT".to_string()
                },
            ]
        );
    }

    #[test]
    fn the_rows_of_an_exit_group_hold_its_nodes() {
        let (policies, fallback, exits, members, nodes) = the_groups();
        let rows = rows_for_selection(
            Some("exit:g1"),
            &policies,
            Some(&fallback),
            &exits,
            &members,
            &nodes,
        );
        assert_eq!(rows, vec![node_row("01"), node_row("02")]);
    }

    #[test]
    fn the_rows_of_all_the_exit_groups_hold_every_group() {
        let (policies, fallback, exits, members, nodes) = the_groups();
        let rows = rows_for_selection(
            Some("exit-all"),
            &policies,
            Some(&fallback),
            &exits,
            &members,
            &nodes,
        );
        assert_eq!(
            rows,
            vec![
                MemberRow::Group {
                    id: "g1".to_string(),
                    name: "香港".to_string(),
                    icon: None,
                    kind: "手动选择".to_string(),
                    nodes: 2
                },
                MemberRow::Group {
                    id: "g2".to_string(),
                    name: "台湾".to_string(),
                    icon: None,
                    kind: "手动选择".to_string(),
                    nodes: 1
                },
            ]
        );
    }

    #[test]
    fn the_rows_of_the_fallback_hold_its_members() {
        let (policies, fallback, exits, members, nodes) = the_groups();
        let rows = rows_for_selection(
            Some("fallback"),
            &policies,
            Some(&fallback),
            &exits,
            &members,
            &nodes,
        );
        assert_eq!(
            rows,
            vec![
                MemberRow::Group {
                    id: DEFAULT_GROUP_ID.to_string(),
                    name: DEFAULT_GROUP_NAME.to_string(),
                    icon: None,
                    kind: "手动选择".to_string(),
                    nodes: 3
                },
                MemberRow::Group {
                    id: "g1".to_string(),
                    name: "香港".to_string(),
                    icon: None,
                    kind: "手动选择".to_string(),
                    nodes: 2
                },
                MemberRow::Core {
                    name: "DIRECT".to_string()
                },
                MemberRow::Core {
                    name: "REJECT".to_string()
                },
            ]
        );
    }

    #[test]
    fn nothing_selected_holds_no_rows() {
        let (policies, fallback, exits, members, nodes) = the_groups();
        assert!(
            rows_for_selection(None, &policies, Some(&fallback), &exits, &members, &nodes)
                .is_empty()
        );
        assert!(rows_for_selection(
            Some("policy:gone"),
            &policies,
            Some(&fallback),
            &exits,
            &members,
            &nodes
        )
        .is_empty());
    }

    #[test]
    fn a_selection_that_is_gone_falls_back_to_the_first_root() {
        let (policies, fallback, exits, members, _) = the_groups();
        let tree = policy_tree_nodes(
            &policies,
            Some(&fallback),
            &exits,
            &members,
            &Default::default(),
        );
        assert_eq!(
            settled_selection(Some("policy:gone"), &tree),
            Some(format!("policy:{DEFAULT_GROUP_ID}"))
        );
        assert_eq!(
            settled_selection(None, &tree),
            Some(format!("policy:{DEFAULT_GROUP_ID}"))
        );
    }

    #[test]
    fn a_selection_that_is_there_is_kept() {
        let (policies, fallback, exits, members, _) = the_groups();
        let tree = policy_tree_nodes(
            &policies,
            Some(&fallback),
            &exits,
            &members,
            &Default::default(),
        );
        let under_the_built_in = format!("exit:g1@policy:{DEFAULT_GROUP_ID}");
        assert_eq!(
            settled_selection(Some(&under_the_built_in), &tree),
            Some(under_the_built_in.clone())
        );
        assert_eq!(
            settled_selection(Some("policy:p-media"), &tree),
            Some("policy:p-media".to_string())
        );
    }

    /// A delegate over the rows of the members of a policy group.
    fn delegate_of_the_members() -> MemberDelegate {
        let (policies, fallback, exits, members, nodes) = the_groups();
        let rows = rows_for_selection(
            Some("policy:p-media"),
            &policies,
            Some(&fallback),
            &exits,
            &members,
            &nodes,
        );
        let mut delegate = MemberDelegate::new();
        delegate.set_rows(
            &rows,
            Some(Owner {
                name: "媒体".to_string(),
                kind: GroupKind::Select,
                manual_nodes: false,
            }),
            RowOrder::Members {
                group_id: "p-media".to_string(),
            },
            &Default::default(),
            &Default::default(),
            None,
            &Default::default(),
            None,
            &[],
        );
        delegate
    }

    #[test]
    fn the_table_has_a_column_for_the_tick_and_the_columns_of_a_node() {
        let delegate = MemberDelegate::new();
        assert_eq!(delegate.shell().columns_count(), 7);
        assert_eq!(delegate.shell().key_at(0), "pick");
        assert_eq!(delegate.shell().name_at(1), "名称");
        assert_eq!(delegate.shell().name_at(2), "类型");
        assert_eq!(delegate.shell().name_at(3), "延迟");
        assert_eq!(delegate.shell().name_at(4), "协议");
        assert_eq!(delegate.shell().name_at(5), "订阅");
        assert_eq!(delegate.shell().name_at(6), "能力");
        // Only the name and the delay are sorted by clicking them.
        assert!(delegate.shell().sortable_at(1));
        assert!(delegate.shell().sortable_at(3));
        assert!(!delegate.shell().sortable_at(4));
    }

    #[test]
    fn a_keyword_keeps_the_rows_that_hold_it() {
        let mut delegate = delegate_of_the_members();
        assert_eq!(delegate.visible.len(), 5);
        delegate.shell_mut().set_keyword("香港");
        delegate.rebuild_rows();
        assert_eq!(delegate.visible.len(), 1);
    }

    #[test]
    fn only_an_exit_group_can_be_ticked() {
        let delegate = delegate_of_the_members();
        // The built-in group, the exit group, the node, DIRECT, REJECT.
        assert!(!delegate.can_tick(0));
        assert!(delegate.can_tick(1));
        assert!(!delegate.can_tick(2));
        assert!(!delegate.can_tick(3));
        assert!(!delegate.can_tick(4));
    }

    #[test]
    fn the_members_of_a_group_can_be_dragged_but_the_core_entries_cannot() {
        let delegate = delegate_of_the_members();
        // The built-in group stays where it is.
        assert!(delegate.drag_of(0).is_none());
        // The exit group and the node are members; their order is the order
        // the group lists them in.
        assert!(delegate.drag_of(1).is_some());
        assert!(delegate.drag_of(2).is_some());
        // DIRECT and REJECT are not members the user arranged.
        assert!(delegate.drag_of(3).is_none());
        assert!(delegate.drag_of(4).is_none());
    }

    #[test]
    fn a_row_cannot_be_dragged_while_the_rows_are_filtered_or_sorted() {
        let mut delegate = delegate_of_the_members();
        delegate.shell_mut().set_keyword("香港");
        delegate.rebuild_rows();
        assert!(delegate.drag_of(0).is_none());
        // The same holds when a column is sorted: the rows on the screen are
        // not the members in their order then.
        let mut delegate = delegate_of_the_members();
        delegate.shell_mut().set_sort(1, ColumnSort::Ascending);
        delegate.rebuild_rows();
        assert!(delegate.drag_of(0).is_none());
    }

    /// The rows come from the nodes the program keeps for every group: the page
    /// does not work them out again, which is what made it slow.
    #[test]
    fn the_rows_come_from_the_members_the_program_keeps() {
        let (policies, fallback, exits, mut members, nodes) = the_groups();
        // A group whose conditions pick nothing still shows the nodes it holds.
        members.insert("g2".to_string(), vec!["01".to_string()]);
        let rows = rows_for_selection(
            Some("exit:g2"),
            &policies,
            Some(&fallback),
            &exits,
            &members,
            &nodes,
        );
        assert_eq!(rows, vec![node_row("01")]);
        // And the tree counts them the same way.
        let tree = exit_tree_nodes(&exits, &members, &Default::default());
        assert_eq!(tree[2].count, Some(1));
    }

    #[test]
    fn two_policy_groups_change_places_when_one_is_dropped_on_the_other() {
        assert_eq!(
            tree_move("policy:p-media", "", "policy:p-other", ""),
            Some(TreeMove::PolicyGroups {
                moved: "p-media".to_string(),
                target: "p-other".to_string(),
            })
        );
        // The built-in group stays where it is: nothing is dropped on it.
        assert_eq!(
            tree_move(
                "policy:p-media",
                "",
                &format!("policy:{DEFAULT_GROUP_ID}"),
                ""
            ),
            None
        );
    }

    #[test]
    fn two_exit_groups_of_the_exit_tab_change_places() {
        assert_eq!(
            tree_move("exit:g1", "", "exit:g2", ""),
            Some(TreeMove::ExitGroups {
                moved: "g1".to_string(),
                target: "g2".to_string(),
            })
        );
    }

    #[test]
    fn two_exit_groups_of_one_group_change_places() {
        let built_in = format!("policy:{DEFAULT_GROUP_ID}");
        assert_eq!(
            tree_move("exit:g1", &built_in, "exit:g2", &built_in),
            Some(TreeMove::Members {
                group_id: DEFAULT_GROUP_ID.to_string(),
                moved: PolicyMember::Group {
                    id: "g1".to_string()
                },
                target: PolicyMember::Group {
                    id: "g2".to_string()
                },
            })
        );
        // Under 漏网之鱼 the members belong to the fallback group.
        assert_eq!(
            tree_move("exit:g1", FALLBACK_ID, "exit:g2", FALLBACK_ID),
            Some(TreeMove::Members {
                group_id: crate::features::node_groups::FALLBACK_EXIT_ID.to_string(),
                moved: PolicyMember::Group {
                    id: "g1".to_string()
                },
                target: PolicyMember::Group {
                    id: "g2".to_string()
                },
            })
        );
    }

    #[test]
    fn a_node_dropped_on_a_node_of_another_group_stays_where_it_is() {
        let built_in = format!("policy:{DEFAULT_GROUP_ID}");
        assert_eq!(
            tree_move("exit:g1", "policy:p-media", "exit:g2", &built_in),
            None
        );
        assert_eq!(tree_move("exit:g1", "", "exit:g2", "policy:p-media"), None);
        assert_eq!(tree_move("exit:g1", "", "exit:g1", ""), None);
    }

    #[test]
    fn the_built_in_nodes_do_not_move() {
        let built_in = format!("policy:{DEFAULT_GROUP_ID}");
        assert!(!can_drag(&built_in, ""));
        assert!(!can_drag(FALLBACK_ID, ""));
        assert!(!can_drag(EXIT_ALL_ID, ""));
        // The built-in group is a member of 漏网之鱼, and it stays there too.
        assert!(!can_drag(&built_in, FALLBACK_ID));
        assert!(!can_drag(&format!("{built_in}@{FALLBACK_ID}"), FALLBACK_ID));
        assert!(can_drag("policy:p-media", ""));
        assert!(can_drag("exit:g1", ""));
        assert_eq!(tree_move(&built_in, "", "policy:p-media", ""), None);
        assert_eq!(tree_move("fallback", "", "policy:p-media", ""), None);
        assert_eq!(tree_move("exit-all", "", "exit:g1", ""), None);
        // Nothing is dropped on them either: their place does not change.
        assert_eq!(tree_move("policy:p-media", "", &built_in, ""), None);
        assert_eq!(
            tree_move(
                "exit:g1",
                FALLBACK_ID,
                &format!("{built_in}@{FALLBACK_ID}"),
                FALLBACK_ID
            ),
            None
        );
    }

    /// The lines of the tree follow the siblings: a node is the last one of its
    /// parent or not, and the line of a level above goes on when the node of
    /// that level has a next sibling.
    #[test]
    fn the_lines_of_the_tree_follow_the_siblings() {
        let (policies, fallback, exits, members, _) = the_groups();
        let tree = policy_tree_nodes(
            &policies,
            Some(&fallback),
            &exits,
            &members,
            &Default::default(),
        );
        let layout = tree_layout(&tree);
        // A root: no parent and no line above it.
        let media = &layout["policy:p-media"];
        assert_eq!(media.depth, 0);
        assert!(media.parent.is_empty());
        assert!(media.open.is_empty());
        // The exit group under 媒体: one level down, the only one of its parent.
        let under_media = &layout["exit:g1@policy:p-media"];
        assert_eq!(under_media.depth, 1);
        assert_eq!(under_media.parent, "policy:p-media");
        assert!(under_media.last);
        // 媒体 has a next sibling (漏网之鱼), so its line goes on below the
        // node.
        assert_eq!(under_media.open, [true]);
        // The exit groups of the built-in group: the first one has a next
        // sibling, the second one does not.
        let first = &layout[&format!("exit:g1@policy:{DEFAULT_GROUP_ID}")];
        let second = &layout[&format!("exit:g2@policy:{DEFAULT_GROUP_ID}")];
        assert!(!first.last);
        assert!(second.last);
        // The built-in group has a next sibling (媒体), so its line goes on
        // below both of them.
        assert_eq!(first.open, [true]);
        assert_eq!(second.open, [true]);
    }

    /// A node under another one carries the id of its parent; what the table
    /// shows and what moves is the group itself.
    #[test]
    fn the_place_in_the_tree_is_read_from_the_id_of_a_node() {
        let (policies, fallback, exits, members, nodes) = the_groups();
        let under_the_built_in = format!("exit:g1@policy:{DEFAULT_GROUP_ID}");
        assert_eq!(
            rows_for_selection(
                Some(&under_the_built_in),
                &policies,
                Some(&fallback),
                &exits,
                &members,
                &nodes,
            ),
            vec![node_row("01"), node_row("02")]
        );
        assert_eq!(
            tree_move(
                &under_the_built_in,
                &format!("policy:{DEFAULT_GROUP_ID}"),
                &format!("exit:g2@policy:{DEFAULT_GROUP_ID}"),
                &format!("policy:{DEFAULT_GROUP_ID}"),
            ),
            Some(TreeMove::Members {
                group_id: DEFAULT_GROUP_ID.to_string(),
                moved: PolicyMember::Group {
                    id: "g1".to_string()
                },
                target: PolicyMember::Group {
                    id: "g2".to_string()
                },
            })
        );
    }

    /// A row and a node of the tree that stand for a proxy group carry its
    /// type; a node of the table has none.
    #[test]
    fn a_row_and_a_node_of_a_group_carry_its_type() {
        let (policies, fallback, mut exits, members, nodes) = the_groups();
        exits[0].kind = GroupKind::UrlTest;
        let rows = rows_for_selection(
            Some("policy:p-media"),
            &policies,
            Some(&fallback),
            &exits,
            &members,
            &nodes,
        );
        let kind_of_g1 = rows.iter().find_map(|row| match row {
            MemberRow::Group { id, kind, .. } if id == "g1" => Some(kind.as_str()),
            _ => None,
        });
        assert_eq!(kind_of_g1, Some(exits[0].kind.label()));
        // A node row has no type.
        assert!(rows.iter().any(|row| matches!(row, MemberRow::Node { .. })));
        // The node of the tree carries it too.
        let tree = policy_tree_nodes(
            &policies,
            Some(&fallback),
            &exits,
            &members,
            &Default::default(),
        );
        let under_media = tree[1]
            .children
            .iter()
            .find(|node| node.id == "exit:g1@policy:p-media")
            .expect("the exit group is under 媒体");
        assert_eq!(under_media.kind.as_deref(), Some(exits[0].kind.label()));
        // 「全部分组」 stands for no group.
        assert!(exit_tree_nodes(&exits, &members, &Default::default())[0]
            .kind
            .is_none());
    }
    /// The place a dragged row takes: before or after the row it is over ✓.
    #[test]
    fn a_dragged_row_goes_before_or_after_the_row_it_is_over() {
        // The dragged row comes from before the row it is over: taking it out
        // moves that row one place up ✓.
        assert_eq!(place_of(0, 2, false), 1);
        assert_eq!(place_of(0, 2, true), 2);
        // From after it: the place of the row it is over stays ✓.
        assert_eq!(place_of(2, 0, false), 0);
        assert_eq!(place_of(2, 0, true), 1);
        // The row next to it: before is its own place, after is the next ✓.
        assert_eq!(place_of(1, 0, false), 0);
        assert_eq!(place_of(1, 0, true), 1);
        assert_eq!(place_of(0, 1, false), 0);
        assert_eq!(place_of(0, 1, true), 1);
    }
    /// Only the row the pointer is over answers a move: every row is asked, so
    /// a row that is not under the pointer must keep quiet ✓.
    #[test]
    fn only_the_row_under_the_pointer_answers() {
        let row = Bounds {
            origin: Point::new(px(0.), px(100.)),
            size: size(px(300.), px(32.)),
        };
        assert!(pointer_is_over(row, Point::new(px(10.), px(110.))));
        assert!(pointer_is_over(row, Point::new(px(299.), px(131.))));
        // Above, below, left and right of it ✓.
        assert!(!pointer_is_over(row, Point::new(px(10.), px(99.))));
        assert!(!pointer_is_over(row, Point::new(px(10.), px(133.))));
        assert!(!pointer_is_over(row, Point::new(px(-1.), px(110.))));
        assert!(!pointer_is_over(row, Point::new(px(301.), px(110.))));
    }

    /// The table of the members, drawn in a window without a screen.
    struct TableHarness {
        rows: Vec<MemberRow>,
    }

    impl gpui_kit::Render for TableHarness {
        fn render(
            &mut self,
            window: &mut gpui_kit::Window,
            cx: &mut gpui_kit::Context<Self>,
        ) -> impl gpui_kit::IntoElement {
            use gpui_kit::component::table::{DataTable, TableState};
            use gpui_kit::component::Sizable as _;

            let table = window.use_keyed_state(
                gpui_kit::SharedString::from("test-member-table"),
                cx,
                |window, cx| {
                    TableState::new(MemberDelegate::new(), window, cx)
                        .sortable(true)
                        .row_selectable(true)
                        .col_selectable(false)
                },
            );
            table.update(cx, |table, cx| {
                if table.delegate_mut().set_rows(
                    &self.rows,
                    None,
                    RowOrder::None,
                    &Default::default(),
                    &Default::default(),
                    None,
                    &Default::default(),
                    None,
                    &[],
                ) {
                    cx.notify();
                }
            });
            DataTable::new(&table).with_size(gpui_kit::component::Size::Small)
        }
    }

    /// Draws a table over the given rows and hands the window to the check.
    fn draw_table<R>(
        cx: &mut gpui_kit::TestAppContext,
        rows: Vec<MemberRow>,
        check: impl FnOnce(&mut gpui_kit::Window, &mut gpui_kit::App) -> R,
    ) -> R {
        use gpui_kit::test::TestWindowExt as _;
        use gpui_kit::AppContext as _;

        cx.update(gpui_kit::init);
        let window = cx.add_window(move |window, cx| {
            gpui_kit::base::Root::new(cx.new(|_| TableHarness { rows }), window, cx)
        });
        cx.update_window(window.into(), |_, window, cx| {
            window.render_frame(cx);
            check(window, cx)
        })
        .expect("the window of the test is there")
    }

    /// An exit group as a row of the table.
    fn exit_row(id: &str, name: &str) -> MemberRow {
        MemberRow::Group {
            id: id.to_string(),
            name: name.to_string(),
            icon: None,
            nodes: 1,
            kind: "手动选择".to_string(),
        }
    }

    /// The box that ticks every row of the header lines up with the boxes of
    /// the rows.
    #[gpui_kit::test]
    fn the_box_of_the_header_lines_up_with_the_boxes_of_the_rows(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        use gpui_kit::test::TestQueryExt as _;

        draw_table(
            cx,
            vec![exit_row("g1", "香港"), exit_row("g2", "日本")],
            |window, _cx| {
                let header = window.try_find_by_label("全选").expect("表头有全选框");
                let row = window.try_find_by_label("选中 香港").expect("行有选择框");
                assert_eq!(
                    header.bounds().origin.x,
                    row.bounds().origin.x,
                    "表头全选框没有和行的选择框对齐"
                );
                assert_eq!(header.bounds().size, row.bounds().size);
            },
        );
    }

    /// A table whose rows cannot be ticked has no box to tick them all with.
    #[gpui_kit::test]
    fn a_table_whose_rows_cannot_be_ticked_has_no_box_for_all_of_them(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        use gpui_kit::test::TestQueryExt as _;

        draw_table(cx, vec![node_row("01")], |window, _cx| {
            assert!(
                window.try_find_by_label("全选").is_none(),
                "没有可勾选的行时不应有全选框"
            );
        });
    }

    /// The tree shows the member a group points at ✓: the one the core uses
    /// now ✓, or the pinned one ✓ — which is marked as pinned ✓.
    #[test]
    fn the_tree_shows_the_member_a_group_points_at() {
        let (policies, fallback, exits, members, _) = the_groups();
        let mut selections = HashMap::new();
        selections.insert(
            "媒体".to_string(),
            GroupSelection {
                now: Some("香港".to_string()),
                ..Default::default()
            },
        );
        let tree = policy_tree_nodes(&policies, Some(&fallback), &exits, &members, &selections);
        assert_eq!(
            tree[1].current,
            Some(CurrentMember {
                name: "香港".to_string(),
                pinned: false
            })
        );
        // A group that points at nothing shows the member that is pinned ✓.
        selections.insert(
            "媒体".to_string(),
            GroupSelection {
                now: None,
                fixed: Some("日本 02".to_string()),
                ..Default::default()
            },
        );
        let tree = policy_tree_nodes(&policies, Some(&fallback), &exits, &members, &selections);
        assert_eq!(
            tree[1].current,
            Some(CurrentMember {
                name: "日本 02".to_string(),
                pinned: true
            })
        );
        // A group the core says nothing about shows nothing ✓.
        let tree = policy_tree_nodes(
            &policies,
            Some(&fallback),
            &exits,
            &members,
            &Default::default(),
        );
        assert_eq!(tree[1].current, None);
    }

    /// The tree of the exit groups shows the member of every group too ✓.
    #[test]
    fn the_exit_tree_shows_the_member_of_every_group() {
        let (_, _, exits, members, _) = the_groups();
        let mut selections = HashMap::new();
        selections.insert(
            "香港".to_string(),
            GroupSelection {
                now: Some("01".to_string()),
                ..Default::default()
            },
        );
        let tree = exit_tree_nodes(&exits, &members, &selections);
        assert_eq!(
            tree[1].current,
            Some(CurrentMember {
                name: "01".to_string(),
                pinned: false
            })
        );
        // The group the core says nothing about shows nothing ✓.
        assert_eq!(tree[2].current, None);
    }

    /// The row of a group shows the delay of the node the group points at ✓,
    /// and what that node can carry ✓.
    #[test]
    fn the_row_of_a_group_shows_what_its_member_can_do() {
        let (policies, fallback, exits, members, nodes) = the_groups();
        let rows = rows_for_selection(
            Some("policy:p-media"),
            &policies,
            Some(&fallback),
            &exits,
            &members,
            &nodes,
        );
        let mut selections = HashMap::new();
        selections.insert(
            "香港".to_string(),
            GroupSelection {
                now: Some("01".to_string()),
                ..Default::default()
            },
        );
        let mut caps = HashMap::new();
        caps.insert(
            "01".to_string(),
            NodeCaps {
                udp: true,
                uot: true,
                alive: true,
                ..Default::default()
            },
        );
        let mut delegate = MemberDelegate::new();
        delegate.set_rows(
            &rows,
            Some(Owner {
                name: "媒体".to_string(),
                kind: GroupKind::Select,
                manual_nodes: false,
            }),
            RowOrder::Members {
                group_id: "p-media".to_string(),
            },
            &Default::default(),
            &caps,
            None,
            &selections,
            None,
            &[],
        );
        // The group is the second row ✓.
        assert_eq!(delegate.delay_name_of(&rows[1]), Some("01".to_string()));
        assert_eq!(delegate.caps_text("01"), "UDP · UOT · 存活");

        // A result measured for the group itself wins over the node it points
        // at, while the capabilities still belong to that node.
        let mut latency = HashMap::new();
        latency.insert(
            "香港".to_string(),
            crate::features::node_latency::Latency::Failed("节点不可达".to_string()),
        );
        delegate.set_rows(
            &rows,
            Some(Owner {
                name: "媒体".to_string(),
                kind: GroupKind::Select,
                manual_nodes: false,
            }),
            RowOrder::Members {
                group_id: "p-media".to_string(),
            },
            &latency,
            &caps,
            None,
            &selections,
            None,
            &[],
        );
        assert_eq!(delegate.delay_name_of(&rows[1]), Some("香港".to_string()));
        assert_eq!(delegate.caps_name_of(&rows[1]), Some("01".to_string()));
    }
}
