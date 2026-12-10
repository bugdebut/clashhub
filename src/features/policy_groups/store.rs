//! Reads and writes the policy groups.
//!
//! The groups live in the application's SQLite database, next to the
//! subscriptions and the nodes they refer to. The picked members are kept in
//! the `policy_group_members` table, so the order the user arranged them in
//! survives a restart.

use crate::features::subscription_manager::store::{
    PolicyGroupRow, PolicyMemberRow, SubscriptionStore,
};

use super::{PolicyGroup, PolicyMember};

/// The source of a member: an exit group or a single node.
const SOURCE_GROUP: &str = "group";
const SOURCE_NODE: &str = "node";

/// Reads the groups from the database.
pub fn load(store: &SubscriptionStore) -> Result<Vec<PolicyGroup>, String> {
    let mut groups = Vec::new();
    for row in store.list_policy_groups()? {
        let members = store
            .list_policy_group_members(&row.id)?
            .into_iter()
            .map(member_from_row)
            .collect();
        groups.push(group_from_row(row, members));
    }
    Ok(groups)
}

/// Writes a group and its members.
pub fn save(store: &SubscriptionStore, group: &PolicyGroup) -> Result<(), String> {
    store.save_policy_group(&group_to_row(group))?;
    store.sync_policy_group_members(&group.id, &member_rows(group))
}

/// Removes a group and its members.
pub fn delete(store: &SubscriptionStore, id: &str) -> Result<(), String> {
    store.delete_policy_group(id)
}

/// The row a group is stored as.
fn group_to_row(group: &PolicyGroup) -> PolicyGroupRow {
    PolicyGroupRow {
        id: group.id.clone(),
        name: group.name.clone(),
        kind: group.kind.config_name().to_string(),
        params: serde_json::to_string(&group.params).unwrap_or_else(|_| "{}".to_string()),
        enabled: group.enabled,
        position: group.position,
        icon: group.icon.clone().unwrap_or_default(),
        default_selected: group.default_selected.clone().unwrap_or_default(),
    }
}

/// The group a stored row describes.
fn group_from_row(row: PolicyGroupRow, members: Vec<PolicyMember>) -> PolicyGroup {
    PolicyGroup {
        id: row.id,
        name: row.name,
        kind: crate::features::node_groups::GroupKind::ALL
            .into_iter()
            .find(|kind| kind.config_name() == row.kind)
            .unwrap_or_default(),
        params: serde_json::from_str(&row.params).unwrap_or_default(),
        members,
        enabled: row.enabled,
        position: row.position,
        icon: Some(row.icon).filter(|icon| !icon.is_empty()),
        default_selected: Some(row.default_selected).filter(|name| !name.is_empty()),
    }
}

/// The row a member is stored as.
fn member_rows(group: &PolicyGroup) -> Vec<PolicyMemberRow> {
    group
        .members
        .iter()
        .map(|member| PolicyMemberRow {
            source: match member {
                PolicyMember::Group { .. } => SOURCE_GROUP.to_string(),
                PolicyMember::Node { .. } => SOURCE_NODE.to_string(),
            },
            reference: member.reference().to_string(),
        })
        .collect()
}

/// The member a stored row describes.
fn member_from_row(row: PolicyMemberRow) -> PolicyMember {
    match row.source.as_str() {
        SOURCE_GROUP => PolicyMember::Group { id: row.reference },
        _ => PolicyMember::Node { id: row.reference },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::node_groups::{GroupKind, GroupParams};

    fn group(name: &str) -> PolicyGroup {
        PolicyGroup {
            icon: None,
            default_selected: None,
            id: "p1".to_string(),
            name: name.to_string(),
            kind: GroupKind::UrlTest,
            params: GroupParams::default(),
            members: vec![
                PolicyMember::Group {
                    id: "g1".to_string(),
                },
                PolicyMember::Node {
                    id: "sub/01".to_string(),
                },
            ],
            enabled: true,
            position: 3,
        }
    }

    #[test]
    fn a_group_survives_the_round_trip_through_a_row() {
        let original = group("我的策略");
        let row = group_to_row(&original);
        assert_eq!(row.kind, "url-test");
        assert_eq!(row.position, 3);
        let restored = group_from_row(
            row,
            vec![
                PolicyMember::Group {
                    id: "g1".to_string(),
                },
                PolicyMember::Node {
                    id: "sub/01".to_string(),
                },
            ],
        );
        assert_eq!(restored, original);
    }

    #[test]
    fn the_icon_of_a_group_survives_the_round_trip() {
        let mut original = group("我的策略");
        original.icon = Some("https://example.com/streaming.png".to_string());
        let row = group_to_row(&original);
        assert_eq!(row.icon, "https://example.com/streaming.png");
        let restored = group_from_row(row, Vec::new());
        assert_eq!(restored.icon, original.icon);

        // A group without an icon stores nothing.
        let plain = group("我的策略");
        assert_eq!(group_to_row(&plain).icon, "");
        assert_eq!(group_from_row(group_to_row(&plain), Vec::new()).icon, None);
    }

    /// The proxy a group points at when the core starts survives the round
    /// trip ✓.
    #[test]
    fn the_default_selection_survives_the_round_trip() {
        let mut original = group("我的策略");
        original.default_selected = Some("DIRECT".to_string());
        let row = group_to_row(&original);
        assert_eq!(row.default_selected, "DIRECT");
        let restored = group_from_row(row, Vec::new());
        assert_eq!(restored.default_selected.as_deref(), Some("DIRECT"));

        // A group that does not say stores nothing ✓.
        let plain = group("我的策略");
        assert_eq!(group_to_row(&plain).default_selected, "");
        assert_eq!(
            group_from_row(group_to_row(&plain), Vec::new()).default_selected,
            None
        );
    }

    #[test]
    fn the_members_keep_their_kind_and_their_order() {
        let rows = member_rows(&group("我的策略"));
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].source, "group");
        assert_eq!(rows[0].reference, "g1");
        assert_eq!(rows[1].source, "node");
        assert_eq!(rows[1].reference, "sub/01");
    }

    #[test]
    fn an_unknown_source_is_read_as_a_node() {
        let member = member_from_row(PolicyMemberRow {
            source: "something".to_string(),
            reference: "x".to_string(),
        });
        assert_eq!(
            member,
            PolicyMember::Node {
                id: "x".to_string()
            }
        );
    }
}
