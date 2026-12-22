//! Policy groups: the routing groups of the core, with their members picked by
//! hand.
//!
//! A policy group is like an exit group, but it does not filter nodes by a
//! condition. Its members are picked directly: whole exit groups or single
//! nodes. `DIRECT` and `REJECT` are always in a policy group, so the core
//! always has a way out and a way to block.
//!
//! The groups become the `proxy-groups` of the runtime configuration. The
//! traffic runs rule → policy group → exit group, and the built-in exit group
//! 漏网之鱼 catches every node.

pub mod store;

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::features::node_groups::{generate_id, GroupKind, GroupParams};

/// The name the core knows the direct connection by.
pub const DIRECT: &str = "DIRECT";

/// The name the core knows the rejecting connection by.
pub const REJECT: &str = "REJECT";

/// The id of the built-in group that holds the exit groups.
///
/// The group is always the first one ✓ and every other policy group holds it
/// as its first member ✓, so the exit groups are in every policy group ✓
/// without picking them one by one ✓.
pub const DEFAULT_GROUP_ID: &str = "built-in-default-nodes";

/// The name of the built-in group that holds the exit groups.
pub const DEFAULT_GROUP_NAME: &str = "默认节点";

/// The member every policy group holds first: the built-in group with the
/// exit groups.
pub fn default_member() -> PolicyMember {
    PolicyMember::Group {
        id: DEFAULT_GROUP_ID.to_string(),
    }
}

/// Puts the built-in group first in the members.
///
/// The group is in every policy group ✓, so it is always the first member ✓
/// and it is never picked twice ✓.
pub fn with_default_member(members: Vec<PolicyMember>) -> Vec<PolicyMember> {
    let mut result = vec![default_member()];
    for member in members {
        if member != default_member() && !result.contains(&member) {
            result.push(member);
        }
    }
    result
}

/// Leaves out the members that point at the group itself ✓.
///
/// A group that reaches itself is refused by the core ✓ (`loop is detected in
/// ProxyGroup`), so such a member is ignored ✓ instead of being an error ✓.
pub fn without_itself(group: &PolicyGroup) -> Vec<PolicyMember> {
    group
        .members
        .iter()
        .filter(|member| member.reference() != group.id)
        .cloned()
        .collect()
}

/// The members a group shows in the editor.
///
/// Every policy group holds the built-in group first ✓ — except the built-in
/// group itself ✓, which holds the exit groups ✓.
pub fn members_for_editing(group: &PolicyGroup) -> Vec<PolicyMember> {
    let members = without_itself(group);
    if is_default_group(group) {
        members
    } else {
        with_default_member(members)
    }
}

/// Puts `moved` where `target` is, when both are members of the list ✓.
///
/// The member that was moved is taken out first ✓, so it ends up right before
/// the one it was dropped on ✓. Nothing happens when one of them is not there ✓
/// or when they are the same member ✓.
/// Puts `moved` right before or right after `target` ✓, when both are members
/// of the list ✓.
///
/// The member that was moved is taken out first ✓. Nothing happens when one of
/// them is not there ✓ or when they are the same member ✓.
pub fn move_member_to(
    members: &mut Vec<PolicyMember>,
    moved: &PolicyMember,
    target: &PolicyMember,
    after: bool,
) -> bool {
    let Some(from) = members.iter().position(|member| member == moved) else {
        return false;
    };
    if moved == target || !members.iter().any(|member| member == target) {
        return false;
    }
    let member = members.remove(from);
    // The place of the target moved when the member was taken out ✓.
    let at = members
        .iter()
        .position(|member| member == target)
        .unwrap_or(members.len());
    let to = if after { at + 1 } else { at };
    members.insert(to, member);
    true
}

/// Adds the given members to the ones a group has ✓.
///
/// A member that is already there is not added twice ✓, and the order of the
/// ones that are there stays ✓.
pub fn add_members(members: &[PolicyMember], added: &[PolicyMember]) -> Vec<PolicyMember> {
    let mut result = members.to_vec();
    for member in added {
        if !result.contains(member) {
            result.push(member.clone());
        }
    }
    result
}

/// Every exit group, as a member of a policy group ✓.
pub fn all_exit_members(exit_ids: &[String]) -> Vec<PolicyMember> {
    exit_ids
        .iter()
        .map(|id| PolicyMember::Group { id: id.clone() })
        .collect()
}

/// Gives every policy group every exit group ✓.
///
/// The built-in group 默认节点 is one of them ✓: it holds the exit groups
/// itself ✓, so it gets them as well ✓ — otherwise it would keep the exit
/// groups of a time that is long gone ✓. The groups that changed are
/// returned ✓: running it a second time returns nothing ✓.
pub fn with_every_exit_group(groups: &[PolicyGroup], exit_ids: &[String]) -> Vec<PolicyGroup> {
    let added = all_exit_members(exit_ids);
    groups
        .iter()
        .filter_map(|group| {
            let members = add_members(&group.members, &added);
            (members != group.members).then(|| PolicyGroup {
                members,
                ..group.clone()
            })
        })
        .collect()
}

/// Whether the group is the built-in one with the exit groups.
pub fn is_default_group(group: &PolicyGroup) -> bool {
    group.id == DEFAULT_GROUP_ID
}

/// Whether the group is the built-in one the traffic that matches no rule
/// goes through.
pub fn is_fallback_group(group: &PolicyGroup) -> bool {
    group.id == crate::features::node_groups::FALLBACK_EXIT_ID
}

/// The name of a member that is one of the built-in groups.
///
/// The built-in group 默认节点 is a policy group ✓ and the built-in group
/// 漏网之鱼 is an exit group ✓; both are members of the groups the user picks ✓,
/// so they are named here ✓ instead of being looked up among the exit groups
/// ✓ (where the policy group would not be found ✓).
pub fn builtin_member_name(id: &str) -> Option<&'static str> {
    match id {
        DEFAULT_GROUP_ID => Some(DEFAULT_GROUP_NAME),
        crate::features::node_groups::FALLBACK_EXIT_ID => {
            Some(crate::features::node_groups::FALLBACK_EXIT_NAME)
        }
        _ => None,
    }
}

/// Leaves out the members that are gone.
///
/// A member that points at an exit group that is not there any more is left
/// out ✓, and so is a member that points at a node that is not there any
/// more ✓. The built-in group is always there ✓, so it stays ✓.
///
/// The ids that are not known (`None`) ✓ mean that the caller could not read
/// them ✓: nothing is left out then ✓, because a member that is there may
/// look like one that is gone ✓.
///
/// The node ids are the nodes the core knows ✓: a subscription that is off
/// does not give its nodes to the core ✓, so the members that point at them
/// are left out ✓.
pub fn existing_members(
    members: &[PolicyMember],
    exit_ids: Option<&[String]>,
    node_ids: Option<&[String]>,
) -> Vec<PolicyMember> {
    members
        .iter()
        .filter(|member| match member {
            PolicyMember::Group { id } => {
                // The built-in groups are always there ✓.
                id == DEFAULT_GROUP_ID
                    || id == crate::features::node_groups::FALLBACK_EXIT_ID
                    || exit_ids.is_none_or(|ids| ids.contains(id))
            }
            PolicyMember::Node { id } => node_ids.is_none_or(|ids| ids.contains(id)),
        })
        .cloned()
        .collect()
}

/// What a policy group picks as a member.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum PolicyMember {
    /// An exit group; its nodes are added to the proxy group.
    Group {
        /// The id of the exit group.
        id: String,
    },
    /// A single node.
    Node {
        /// The id of the node.
        id: String,
    },
}

impl PolicyMember {
    /// The id this member refers to.
    pub fn reference(&self) -> &str {
        match self {
            Self::Group { id } | Self::Node { id } => id,
        }
    }
}

/// A group of proxies the core can route through.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PolicyGroup {
    /// A stable identifier, so renaming a group does not break editing.
    #[serde(default)]
    pub id: String,
    pub name: String,
    /// The strategy of the group.
    #[serde(default)]
    pub kind: GroupKind,
    /// The parameters of the strategy.
    #[serde(default)]
    pub params: GroupParams,
    /// The picked members, in the order the user arranged them.
    #[serde(default)]
    pub members: Vec<PolicyMember>,
    /// A disabled group stays in the list but is not written to the runtime
    /// configuration.
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    /// The order the user arranged the groups in.
    #[serde(default)]
    pub position: i64,
    /// The address of the icon of the proxy group, if it has one.
    #[serde(default)]
    pub icon: Option<String>,
    /// The proxy the group points at when the core starts.
    ///
    /// The name is the one the core knows the proxy by: `DIRECT` or
    /// `REJECT`. Without it the group does not say, and the core picks the
    /// first proxy of the group.
    #[serde(default)]
    pub default_selected: Option<String>,
}

/// The fields of a stored policy group needed for ordering and its icon.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PolicyGroupHeader {
    /// The stable identifier of the group.
    pub id: String,
    /// The name the core knows the group by.
    pub name: String,
    /// The address of the icon of the group, when it has one.
    pub icon: Option<String>,
}

fn default_enabled() -> bool {
    true
}

impl PolicyGroupsState {
    /// Whether the policy view draws only the chains that carry a connection.
    ///
    /// The chain is drawn whole ✓: the diagram shows the way a connection goes
    /// ✓, not only the pieces of it that carry traffic right now ✓.
    pub fn only_active(&self) -> bool {
        self.view_only_active.unwrap_or(false)
    }
}

impl PolicyGroup {
    /// A new, empty group with a fresh identifier.
    pub fn new(name: String) -> Self {
        Self {
            icon: None,
            default_selected: None,
            id: generate_id(),
            name,
            kind: GroupKind::Select,
            params: GroupParams::default(),
            members: Vec::new(),
            enabled: true,
            position: 0,
        }
    }
}

/// What the core says about one group.
///
/// The core tells which member a group points at ✓, and a few more things
/// about it ✓: the member that is pinned ✓, the member the group falls back
/// to when it has none ✓ and the delay it measured last ✓.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GroupSelection {
    /// The member the group points at right now.
    pub now: Option<String>,
    /// The member of the group that is pinned.
    pub fixed: Option<String>,
    /// The member the group falls back to when it has none.
    pub empty_fallback: Option<String>,
    /// The last measured delay of the group, in ms.
    pub delay: Option<u64>,
}

/// What the core says about every group it knows.
///
/// Only the groups are kept ✓: a node points at nothing ✓, so it is not a
/// group ✓.
pub fn selections_from_proxies(
    proxies: &[crate::features::mihomo_controller::CoreProxy],
) -> HashMap<String, GroupSelection> {
    proxies
        .iter()
        .filter(|proxy| proxy.is_group())
        .map(|proxy| {
            (
                proxy.name.clone(),
                GroupSelection {
                    now: proxy.now.clone(),
                    fixed: proxy.fixed.clone(),
                    empty_fallback: proxy.empty_fallback.clone(),
                    delay: proxy.delay,
                },
            )
        })
        .collect()
}

/// The page's state for the policy groups.
#[derive(Clone, Debug, Default)]
pub struct PolicyGroupsState {
    /// The saved groups.
    pub groups: Vec<PolicyGroup>,
    /// The built-in group 漏网之鱼: the members the user picked ✓.
    ///
    /// It is not one of the policy groups of the list ✓: it is the group the
    /// traffic that matches no rule goes through ✓, and it is always the last
    /// card of the page ✓.
    pub fallback: Option<PolicyGroup>,
    /// Why the groups could not be read, written or validated.
    pub error: Option<String>,
    /// The node of the tree that is picked.
    pub tree_selected: Option<String>,
    /// Whether the policy view draws only the links that carry a connection.
    /// `None` is the default: every link is drawn.
    pub view_only_active: Option<bool>,
    /// The tab of the page that is shown, in the order the traffic flows: 0 the
    /// routing rules, 1 the policy groups, 2 the exit groups, 3 the policy
    /// view.
    pub tab: usize,
    /// What the core says about every group, by the name of the group.
    ///
    /// The core says which member a group has picked ✓, so the page can show
    /// the delay of the node a group is really using ✓.
    pub selections: std::collections::HashMap<String, GroupSelection>,
}

/// Checks a policy group before it is saved.
pub fn validate(group: &PolicyGroup) -> Result<(), String> {
    let name = group.name.trim();
    if name.is_empty() {
        return Err("策略名称不能为空".to_string());
    }
    if name == crate::features::node_groups::FALLBACK_EXIT_NAME {
        return Err(format!(
            "「{}」是内置出口分组，不能使用这个名字",
            crate::features::node_groups::FALLBACK_EXIT_NAME
        ));
    }
    if name.chars().count() > 64 {
        return Err("策略名称不能超过 64 个字符".to_string());
    }
    if group.members.is_empty() {
        return Err("至少需要一个成员".to_string());
    }
    Ok(())
}

/// The names of the proxies the members of a group stand for.
///
/// `group_proxies` holds the proxy group of every exit group, by the group's
/// id, and `node_names` the name of every node, by the node's id.
#[derive(Clone, Debug, Default)]
pub struct MemberNames {
    /// The proxy group of each exit group, by the group's id.
    pub group_proxies: HashMap<String, String>,
    /// The name of each node, by the node's id.
    pub node_names: HashMap<String, String>,
    /// The proxy group of the built-in group with the exit groups.
    ///
    /// Every policy group holds it ✓, so it is the first member ✓.
    pub default_group: Option<String>,
}

impl MemberNames {
    /// The names of the proxies the members stand for, in the order the user
    /// picked them.
    ///
    /// A member that points at an exit group contributes that group's proxy
    /// group, not the nodes inside it. A node that is gone contributes nothing.
    pub fn picked(&self, group: &PolicyGroup) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        for member in &group.members {
            let name = match member {
                // The built-in group is a policy group ✓, so the core knows it
                // by its own name ✓.
                PolicyMember::Group { id } if id == DEFAULT_GROUP_ID => self.default_group.as_ref(),
                PolicyMember::Group { id } => self.group_proxies.get(id),
                PolicyMember::Node { id } => self.node_names.get(id),
            };
            let Some(name) = name else {
                continue;
            };
            // A group that reaches itself is refused by the core ✓.
            if name == &group.name {
                continue;
            }
            if !names.contains(name) {
                names.push(name.clone());
            }
        }
        names
    }

    /// The members the core gets for this group: the picked nodes plus
    /// `DIRECT` and `REJECT`, which every policy group always has.
    pub fn proxies(&self, group: &PolicyGroup) -> Vec<String> {
        let mut names = self.picked(group);
        for always in [DIRECT, REJECT] {
            if !names.iter().any(|name| name == always) {
                names.push(always.to_string());
            }
        }
        names
    }
}

/// Moves a group to another place in the order.
///
/// The groups are numbered from zero; the moved group takes the place of the
/// group that was there and the others move one step.
pub fn move_group(groups: &mut Vec<PolicyGroup>, id: &str, target: usize) -> Result<(), String> {
    let Some(index) = groups.iter().position(|group| group.id == id) else {
        return Err("未找到该策略组".to_string());
    };
    let target = target.min(groups.len().saturating_sub(1));
    if index == target {
        return Ok(());
    }
    // The built-in group is always the first one ✓, so no group goes before
    // it ✓.
    if groups.first().is_some_and(is_default_group) {
        let group = groups.remove(index);
        let target = target.max(1).min(groups.len());
        groups.insert(target, group);
        for (position, group) in groups.iter_mut().enumerate() {
            group.position = position as i64;
        }
        return Ok(());
    }
    let group = groups.remove(index);
    groups.insert(target, group);
    for (position, group) in groups.iter_mut().enumerate() {
        group.position = position as i64;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn group(name: &str, members: Vec<PolicyMember>) -> PolicyGroup {
        PolicyGroup {
            icon: None,
            default_selected: None,
            id: "p1".to_string(),
            name: name.to_string(),
            kind: GroupKind::Select,
            params: GroupParams::default(),
            members,
            enabled: true,
            position: 0,
        }
    }

    fn names() -> MemberNames {
        let mut group_proxies = HashMap::new();
        group_proxies.insert("g1".to_string(), "香港".to_string());
        let mut node_names = HashMap::new();
        node_names.insert("sub/01".to_string(), "HK 01".to_string());
        node_names.insert("sub/02".to_string(), "HK 02".to_string());
        node_names.insert("sub/03".to_string(), "TW 03".to_string());
        MemberNames {
            group_proxies,
            default_group: None,
            node_names,
        }
    }

    fn exits(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|id| id.to_string()).collect()
    }

    /// A member that is already there is not added twice ✓, and the order of
    /// the ones that are there stays ✓.
    #[test]
    fn a_member_that_is_there_is_not_added_twice() {
        let members = vec![
            default_member(),
            PolicyMember::Group {
                id: "g1".to_string(),
            },
        ];
        let added = vec![
            PolicyMember::Group {
                id: "g1".to_string(),
            },
            PolicyMember::Group {
                id: "g2".to_string(),
            },
        ];
        assert_eq!(
            add_members(&members, &added),
            vec![
                default_member(),
                PolicyMember::Group {
                    id: "g1".to_string()
                },
                PolicyMember::Group {
                    id: "g2".to_string()
                },
            ]
        );
    }

    /// Every policy group gets every exit group ✓; the built-in group that
    /// holds them itself gets them as well ✓ — otherwise it would keep the
    /// exit groups of a time that is long gone ✓.
    #[test]
    fn every_group_gets_every_exit_group() {
        let mut media = group("媒体", vec![default_member()]);
        media.id = "p-media".to_string();
        let mut default = group(
            DEFAULT_GROUP_NAME,
            vec![PolicyMember::Group {
                id: "g1".to_string(),
            }],
        );
        default.id = DEFAULT_GROUP_ID.to_string();
        let groups = vec![default.clone(), media.clone()];
        let changed = with_every_exit_group(&groups, &exits(&["g1", "g2"]));
        assert_eq!(changed.len(), 2, "{changed:?}");
        // The built-in group holds the exit groups ✓.
        assert_eq!(changed[0].id, DEFAULT_GROUP_ID);
        assert_eq!(
            changed[0].members,
            vec![
                PolicyMember::Group {
                    id: "g1".to_string()
                },
                PolicyMember::Group {
                    id: "g2".to_string()
                },
            ]
        );
        assert_eq!(changed[1].id, "p-media");
        assert_eq!(
            changed[1].members,
            vec![
                default_member(),
                PolicyMember::Group {
                    id: "g1".to_string()
                },
                PolicyMember::Group {
                    id: "g2".to_string()
                },
            ]
        );
        // The groups that were given are not touched ✓.
        assert_eq!(groups[0].members, default.members);
    }

    /// Giving the exit groups a second time changes nothing ✓.
    #[test]
    fn giving_every_exit_group_twice_changes_nothing() {
        let mut media = group("媒体", vec![default_member()]);
        media.id = "p-media".to_string();
        let once = with_every_exit_group(&[media], &exits(&["g1", "g2"]));
        let twice = with_every_exit_group(&once, &exits(&["g1", "g2"]));
        assert!(twice.is_empty(), "{twice:?}");
    }

    #[test]
    fn the_built_in_groups_are_named_as_members() {
        assert_eq!(
            builtin_member_name(DEFAULT_GROUP_ID),
            Some(DEFAULT_GROUP_NAME)
        );
        assert_eq!(
            builtin_member_name(crate::features::node_groups::FALLBACK_EXIT_ID),
            Some(crate::features::node_groups::FALLBACK_EXIT_NAME)
        );
        assert_eq!(builtin_member_name("some-exit-group"), None);
    }

    #[test]
    fn the_built_in_group_stays_the_first_one() {
        let mut groups = vec![
            PolicyGroup {
                icon: None,
                default_selected: None,
                id: DEFAULT_GROUP_ID.to_string(),
                name: DEFAULT_GROUP_NAME.to_string(),
                kind: GroupKind::Select,
                params: GroupParams::default(),
                members: Vec::new(),
                enabled: true,
                position: 0,
            },
            PolicyGroup {
                icon: None,
                default_selected: None,
                id: "p2".to_string(),
                name: "媒体".to_string(),
                kind: GroupKind::Select,
                params: GroupParams::default(),
                members: Vec::new(),
                enabled: true,
                position: 1,
            },
            PolicyGroup {
                icon: None,
                default_selected: None,
                id: "p3".to_string(),
                name: "AI".to_string(),
                kind: GroupKind::Select,
                params: GroupParams::default(),
                members: Vec::new(),
                enabled: true,
                position: 2,
            },
        ];
        // The group that is moved wants to go before the built-in one ✓.
        move_group(&mut groups, "p3", 0).unwrap();
        // The built-in group is still the first one ✓.
        assert_eq!(groups[0].id, DEFAULT_GROUP_ID);
        assert_eq!(groups[1].id, "p3");
        assert_eq!(groups[2].id, "p2");
        // The order of the groups is written down ✓.
        assert_eq!(groups[0].position, 0);
        assert_eq!(groups[1].position, 1);
        assert_eq!(groups[2].position, 2);
    }

    #[test]
    fn a_member_that_is_gone_is_left_out() {
        let members = vec![
            default_member(),
            PolicyMember::Group {
                id: "g1".to_string(),
            },
            PolicyMember::Group {
                id: "g-gone".to_string(),
            },
            PolicyMember::Node {
                id: "sub/01".to_string(),
            },
            PolicyMember::Node {
                id: "sub/gone".to_string(),
            },
        ];
        let kept = existing_members(
            &members,
            Some(&["g1".to_string()]),
            Some(&["sub/01".to_string()]),
        );
        // The built-in group stays ✓, the ones that are gone are left out ✓.
        assert_eq!(kept.len(), 3);
        assert_eq!(kept[0], default_member());
        assert_eq!(kept[1], members[1]);
        assert_eq!(kept[2], members[3]);
    }

    #[test]
    fn a_member_stays_when_the_ids_are_not_known() {
        let members = vec![
            PolicyMember::Group {
                id: "g1".to_string(),
            },
            PolicyMember::Node {
                id: "sub/01".to_string(),
            },
        ];
        // The ids could not be read ✓, so nothing is left out ✓.
        let kept = existing_members(&members, None, None);
        assert_eq!(kept, members);
    }

    #[test]
    fn a_group_picks_its_nodes_and_the_groups_it_points_at() {
        let group = group(
            "我的策略",
            vec![
                PolicyMember::Node {
                    id: "sub/01".to_string(),
                },
                PolicyMember::Group {
                    id: "g1".to_string(),
                },
            ],
        );
        // An exit group is named by its own proxy group, not by the nodes in it.
        assert_eq!(names().picked(&group), ["HK 01", "香港"]);
    }

    #[test]
    fn a_node_is_only_added_once() {
        let group = group(
            "我的策略",
            vec![
                PolicyMember::Node {
                    id: "sub/01".to_string(),
                },
                PolicyMember::Node {
                    id: "sub/01".to_string(),
                },
            ],
        );
        assert_eq!(names().picked(&group), ["HK 01"]);
    }

    #[test]
    fn a_node_that_is_gone_contributes_nothing() {
        let group = group(
            "我的策略",
            vec![PolicyMember::Node {
                id: "sub/gone".to_string(),
            }],
        );
        assert!(names().picked(&group).is_empty());
    }

    #[test]
    fn an_exit_group_that_is_gone_contributes_nothing() {
        let group = group(
            "我的策略",
            vec![PolicyMember::Group {
                id: "gone".to_string(),
            }],
        );
        assert!(names().picked(&group).is_empty());
    }

    #[test]
    fn every_group_also_has_direct_and_reject() {
        let group = group(
            "我的策略",
            vec![PolicyMember::Node {
                id: "sub/01".to_string(),
            }],
        );
        assert_eq!(names().proxies(&group), ["HK 01", "DIRECT", "REJECT"]);
    }

    #[test]
    fn validation_needs_a_name_and_a_member() {
        let mut group = group("我的策略", vec![PolicyMember::Node { id: "a".into() }]);
        assert!(validate(&group).is_ok());
        group.name = "  ".to_string();
        assert!(validate(&group).unwrap_err().contains("名称"));
        group.name = "我的策略".to_string();
        group.members.clear();
        assert!(validate(&group).unwrap_err().contains("成员"));
    }

    #[test]
    fn the_built_in_name_cannot_be_used() {
        let group = group(
            crate::features::node_groups::FALLBACK_EXIT_NAME,
            vec![PolicyMember::Node { id: "a".into() }],
        );
        assert!(validate(&group).unwrap_err().contains("内置"));
    }

    /// The built-in group does not hold itself in the editor ✓: a group that
    /// reaches itself is refused by the core ✓.
    #[test]
    fn the_built_in_group_does_not_hold_itself_in_the_editor() {
        let mut default = group(
            DEFAULT_GROUP_NAME,
            vec![PolicyMember::Group {
                id: "g1".to_string(),
            }],
        );
        default.id = DEFAULT_GROUP_ID.to_string();
        assert_eq!(
            members_for_editing(&default),
            vec![PolicyMember::Group {
                id: "g1".to_string()
            }]
        );
        // A member that points at itself is left out ✓.
        default.members = vec![
            default_member(),
            PolicyMember::Group {
                id: "g1".to_string(),
            },
        ];
        assert_eq!(
            members_for_editing(&default),
            vec![PolicyMember::Group {
                id: "g1".to_string()
            }]
        );
        // Every other group holds the built-in group first ✓.
        let other = group(
            "我的策略",
            vec![PolicyMember::Group {
                id: "g1".to_string(),
            }],
        );
        assert_eq!(
            members_for_editing(&other),
            vec![
                default_member(),
                PolicyMember::Group {
                    id: "g1".to_string()
                }
            ]
        );
    }

    /// A member that points at the group itself is ignored ✓: the core refuses
    /// a group that reaches itself ✓, so it is dropped and not an error ✓.
    #[test]
    fn a_member_that_points_at_the_group_itself_is_ignored() {
        let mut default = group(
            DEFAULT_GROUP_NAME,
            vec![
                default_member(),
                PolicyMember::Group {
                    id: "g1".to_string(),
                },
            ],
        );
        default.id = DEFAULT_GROUP_ID.to_string();
        // Not an error ✓.
        assert!(validate(&default).is_ok());
        assert_eq!(
            without_itself(&default),
            vec![PolicyMember::Group {
                id: "g1".to_string()
            }]
        );
        // Every other group keeps the built-in group ✓.
        let other = group("我的策略", vec![default_member()]);
        assert_eq!(without_itself(&other), vec![default_member()]);
    }

    #[test]
    fn a_group_does_not_pick_itself() {
        let mut names = names();
        names.default_group = Some(DEFAULT_GROUP_NAME.to_string());
        let mut default = group(
            DEFAULT_GROUP_NAME,
            vec![
                default_member(),
                PolicyMember::Group {
                    id: "g1".to_string(),
                },
            ],
        );
        default.id = DEFAULT_GROUP_ID.to_string();
        assert_eq!(names.proxies(&default), ["香港", "DIRECT", "REJECT"]);
    }

    /// A member that is dragged onto another one takes its place ✓.
    #[test]
    fn a_member_takes_the_place_of_the_one_it_is_dropped_on() {
        let a = PolicyMember::Node { id: "a".into() };
        let b = PolicyMember::Node { id: "b".into() };
        let c = PolicyMember::Node { id: "c".into() };
        let mut members = vec![a.clone(), b.clone(), c.clone()];
        assert!(move_member_to(&mut members, &c, &a, false));
        assert_eq!(members, vec![c.clone(), a.clone(), b.clone()]);
        // And back again ✓.
        assert!(move_member_to(&mut members, &a, &c, false));
        assert_eq!(members, vec![a.clone(), c.clone(), b.clone()]);
        // Nothing to do when one of them is not there, or when they are the
        // same member ✓.
        assert!(!move_member_to(&mut members, &a, &a, false));
        let gone = PolicyMember::Node { id: "gone".into() };
        assert!(!move_member_to(&mut members, &a, &gone, false));
        assert!(!move_member_to(&mut members, &gone, &a, false));
    }

    #[test]
    fn moving_a_group_renumbers_the_others() {
        let mut groups = vec![group("a", vec![]), group("b", vec![]), group("c", vec![])];
        groups[0].id = "a".to_string();
        groups[1].id = "b".to_string();
        groups[2].id = "c".to_string();
        move_group(&mut groups, "a", 2).unwrap();
        let names: Vec<&str> = groups.iter().map(|group| group.name.as_str()).collect();
        assert_eq!(names, ["b", "c", "a"]);
        let positions: Vec<i64> = groups.iter().map(|group| group.position).collect();
        assert_eq!(positions, [0, 1, 2]);
    }

    #[test]
    fn moving_an_unknown_group_is_an_error() {
        let mut groups = vec![group("a", vec![])];
        assert!(move_group(&mut groups, "nope", 0).is_err());
    }
    /// A member dropped on the lower half of another one goes after it ✓.
    #[test]
    fn a_member_dropped_on_the_lower_half_goes_after_the_one_it_is_on() {
        let a = PolicyMember::Node { id: "a".into() };
        let b = PolicyMember::Node { id: "b".into() };
        let c = PolicyMember::Node { id: "c".into() };
        let mut members = vec![a.clone(), b.clone(), c.clone()];
        // From before it: the one it was dropped on moves up one place ✓.
        assert!(move_member_to(&mut members, &a, &c, true));
        assert_eq!(members, vec![b.clone(), c.clone(), a.clone()]);
        // From after it: it goes right behind the one it was dropped on ✓.
        let mut members = vec![a.clone(), b.clone(), c.clone()];
        assert!(move_member_to(&mut members, &c, &a, true));
        assert_eq!(members, vec![a.clone(), c.clone(), b.clone()]);
        // The lower half of the one before it is its own place ✓.
        assert!(!move_member_to(&mut members, &a, &a, true));
    }

    /// What the core says about a group is kept as it is ✓.
    #[test]
    fn what_the_core_says_about_a_group_is_kept() {
        let group = crate::features::mihomo_controller::CoreProxy {
            name: "我的策略".to_string(),
            kind: "Selector".to_string(),
            now: Some("HK 01".to_string()),
            fixed: Some("HK 02".to_string()),
            empty_fallback: Some("DIRECT".to_string()),
            all: vec!["HK 01".to_string(), "HK 02".to_string()],
            delay: Some(88),
            ..Default::default()
        };
        let node = crate::features::mihomo_controller::CoreProxy {
            name: "HK 01".to_string(),
            kind: "Vless".to_string(),
            ..Default::default()
        };
        let selections = selections_from_proxies(&[group, node]);
        assert_eq!(selections.len(), 1, "a node is not a group");
        assert_eq!(
            selections.get("我的策略"),
            Some(&GroupSelection {
                now: Some("HK 01".to_string()),
                fixed: Some("HK 02".to_string()),
                empty_fallback: Some("DIRECT".to_string()),
                delay: Some(88),
            })
        );
    }
}
