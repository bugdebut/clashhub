//! Reads and writes the policy groups.
//!
//! The groups live in the application's SQLite database, next to the
//! subscriptions and the nodes they refer to. The picked members are kept in
//! the `policy_group_members` table, so the order the user arranged them in
//! survives a restart.

use std::path::Path;
use std::time::Duration;

use rusqlite::{Connection, OpenFlags};

use crate::features::subscription_manager::store::{
    PolicyGroupRow, PolicyMemberRow, SubscriptionStore,
};

use super::{PolicyGroup, PolicyGroupHeader, PolicyMember};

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

/// Reads only the order, names and icons of the policy groups.
///
/// The connection is read-only, so the host panel can read the order without
/// touching the schema or racing a writer in the main window. The rows come
/// in the same order the main window reads them.
pub fn load_headers(path: &Path) -> Result<Vec<PolicyGroupHeader>, String> {
    let connection = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|error| format!("打开订阅数据库失败：{error}"))?;
    connection
        .busy_timeout(Duration::from_millis(500))
        .map_err(|error| format!("打开订阅数据库失败：{error}"))?;
    let mut statement = connection
        .prepare("SELECT id, name, icon FROM policy_groups ORDER BY position, name")
        .map_err(|error| format!("读取策略组顺序失败：{error}"))?;
    let rows = statement
        .query_map([], |row| {
            let icon: String = row.get(2)?;
            Ok(PolicyGroupHeader {
                id: row.get(0)?,
                name: row.get(1)?,
                icon: Some(icon).filter(|icon| !icon.is_empty()),
            })
        })
        .map_err(|error| format!("读取策略组顺序失败：{error}"))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("读取策略组顺序失败：{error}"))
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
    fn the_headers_are_read_in_the_stored_order_with_their_icons() {
        let root = std::env::temp_dir().join(format!(
            "clashhub-policy-headers-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let database = root.join("subscriptions.sqlite3");
        let store = SubscriptionStore::new(&database, root.join("subscribes")).unwrap();
        let mut first = group("第一");
        first.id = "first".to_string();
        first.position = 2;
        let mut second = group("第二");
        second.id = "second".to_string();
        second.position = 1;
        second.icon = Some("https://example.com/second.png".to_string());
        save(&store, &first).unwrap();
        save(&store, &second).unwrap();

        let headers = load_headers(&database).unwrap();
        assert_eq!(
            headers,
            vec![
                PolicyGroupHeader {
                    id: "second".to_string(),
                    name: "第二".to_string(),
                    icon: Some("https://example.com/second.png".to_string()),
                },
                PolicyGroupHeader {
                    id: "first".to_string(),
                    name: "第一".to_string(),
                    icon: None,
                },
            ]
        );
        let _ = std::fs::remove_dir_all(root);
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
