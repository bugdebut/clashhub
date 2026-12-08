//! Reads and writes the node groups.
//!
//! The groups live in the application's SQLite database, next to the
//! subscriptions and the nodes they refer to. The nodes of a group are kept in
//! the `node_group_members` table, so the relation survives a restart.

use crate::features::subscription_manager::nodes::NodeEntry;
use crate::features::subscription_manager::store::SubscriptionStore;

use super::{matches_group, NodeFacts, NodeGroup};

/// Reads the groups from the database.
pub fn load(store: &SubscriptionStore) -> Result<Vec<NodeGroup>, String> {
    Ok(store
        .list_groups()?
        .iter()
        .map(NodeGroup::from_row)
        .collect())
}

/// Writes a group.
pub fn save(store: &SubscriptionStore, group: &NodeGroup) -> Result<(), String> {
    store.save_group(&group.to_row())
}

/// Removes a group and its nodes.
pub fn delete(store: &SubscriptionStore, id: &str) -> Result<(), String> {
    store.delete_group(id)
}

/// Recomputes the nodes of the groups.
///
/// The groups are defined by conditions, so their nodes follow the nodes that
/// are stored and the conditions that the user wrote. The relation is written
/// to the database so it can be queried without repeating the matching.
pub fn sync_members(
    store: &SubscriptionStore,
    groups: &[NodeGroup],
    nodes: &[NodeEntry],
) -> Result<(), String> {
    for group in groups {
        let mut matched = Vec::new();
        // The nodes the user picked by hand are the members of the group ✓; the
        // conditions only pick the nodes when there are none ✓.
        for node in nodes {
            if !group.nodes.is_empty() {
                if group.nodes.iter().any(|name| name == &node.runtime_name) {
                    matched.push(node.id.clone());
                }
                continue;
            }
            let facts = NodeFacts {
                name: node.runtime_name.as_str(),
                kind: node.kind.as_str(),
                subscription: node.subscription.as_str(),
            };
            if matches_group(group, &facts) {
                matched.push(node.id.clone());
            }
        }
        // The relation is only written when it changed: opening the page
        // writes nothing while the groups still hold the same nodes.
        if same_members(&store.group_member_ids(&group.id)?, &matched) {
            continue;
        }
        store.sync_group_members(&group.id, &matched)?;
    }
    Ok(())
}

/// Whether the members a group has in the database are the ones it should
/// have. The order does not matter: `existing` is sorted.
fn same_members(existing: &[String], wanted: &[String]) -> bool {
    if existing.len() != wanted.len() {
        return false;
    }
    let mut wanted: Vec<&str> = wanted.iter().map(String::as_str).collect();
    wanted.sort_unstable();
    existing.iter().map(String::as_str).eq(wanted)
}

/// Moves a group to another place in the order.
///
/// The groups are numbered from zero; the moved group takes the place of the
/// group that was there and the others move one step.
pub fn move_group(groups: &mut Vec<NodeGroup>, id: &str, target: usize) -> Result<(), String> {
    let Some(index) = groups.iter().position(|group| group.id == id) else {
        return Err("未找到该出口分组".to_string());
    };
    let target = target.min(groups.len().saturating_sub(1));
    if index == target {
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
    use crate::features::node_groups::{Combinator, Condition, ConditionField, ConditionOperator};

    fn group(name: &str, position: i64) -> NodeGroup {
        NodeGroup {
            icon: None,
            id: format!("g{position}"),
            name: name.to_string(),
            combinator: Combinator::All,
            nodes: Vec::new(),
            conditions: vec![Condition {
                field: ConditionField::Name,
                operator: ConditionOperator::Contains,
                value: "香港".to_string(),
            }],
            enabled: true,
            position,
            kind: crate::features::node_groups::GroupKind::default(),
            params: crate::features::node_groups::GroupParams::default(),
        }
    }

    #[test]
    fn a_group_survives_the_round_trip_through_a_row() {
        let original = group("香港", 3);
        let row = original.to_row();
        assert_eq!(row.combinator, "all");
        assert_eq!(row.position, 3);
        assert!(row.enabled);
        let restored = NodeGroup::from_row(&row);
        assert_eq!(restored, original);
    }

    #[test]
    fn the_icon_of_a_group_survives_the_round_trip() {
        let mut original = group("香港", 0);
        original.icon = Some("https://example.com/hongkong.png".to_string());
        let row = original.to_row();
        assert_eq!(row.icon, "https://example.com/hongkong.png");
        assert_eq!(NodeGroup::from_row(&row).icon, original.icon);

        // A group without an icon stores nothing.
        let plain = group("日本", 0);
        assert_eq!(plain.to_row().icon, "");
        assert_eq!(NodeGroup::from_row(&plain.to_row()).icon, None);
    }

    #[test]
    fn any_is_stored_as_its_own_word() {
        let mut group = group("香港", 0);
        group.combinator = Combinator::Any;
        assert_eq!(group.to_row().combinator, "any");
    }

    #[test]
    fn moving_a_group_renumbers_the_others() {
        let mut groups = vec![group("a", 0), group("b", 1), group("c", 2)];
        move_group(&mut groups, "g0", 2).unwrap();
        let names: Vec<&str> = groups.iter().map(|group| group.name.as_str()).collect();
        assert_eq!(names, ["b", "c", "a"]);
        let positions: Vec<i64> = groups.iter().map(|group| group.position).collect();
        assert_eq!(positions, [0, 1, 2]);
    }

    #[test]
    fn moving_an_unknown_group_is_an_error() {
        let mut groups = vec![group("a", 0)];
        assert!(move_group(&mut groups, "nope", 0).is_err());
    }
    /// The members a group already has are not written again ✓.
    #[test]
    fn the_members_a_group_already_has_are_not_written_again() {
        let ids = |ids: &[&str]| ids.iter().map(|id| id.to_string()).collect::<Vec<String>>();
        // The same members in another order are the same members ✓.
        assert!(same_members(&ids(&["a", "b"]), &ids(&["b", "a"])));
        assert!(same_members(&[], &[]));
        // One more, one less, or another one is a change ✓.
        assert!(!same_members(&ids(&["a"]), &ids(&["a", "b"])));
        assert!(!same_members(&ids(&["a", "b"]), &ids(&["a"])));
        assert!(!same_members(&ids(&["a"]), &ids(&["b"])));
    }
}
