use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use rusqlite::{params, Connection};

use crate::features::config_support::atomic_write;
use crate::features::core_manager;

use super::model::{Subscription, SubscriptionPayload, SubscriptionSettingsPatch};
use super::nodes::NodeRecord;

static NEXT_ID: AtomicU64 = AtomicU64::new(0);

/// An exit group as stored in the database.
///
/// The group model itself lives in `features::node_groups`; the store keeps the
/// row in its own terms so the two features stay independent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupRow {
    pub id: String,
    pub name: String,
    /// `all` or `any`.
    pub combinator: String,
    /// The conditions as JSON.
    pub conditions: String,
    pub enabled: bool,
    pub position: i64,
    /// The strategy of the proxy group: `select`, `url-test`, `fallback` or
    /// `load-balance`.
    pub kind: String,
    /// The nodes the user picked by hand, as JSON.
    pub nodes: String,
    /// The parameters of the proxy group as JSON.
    pub params: String,
    /// The address of the icon of the proxy group; empty when it has none.
    pub icon: String,
}

/// A policy group as stored in the database.
///
/// The group model itself lives in `features::policy_groups`; the store keeps
/// the row in its own terms so the two features stay independent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PolicyGroupRow {
    pub id: String,
    pub name: String,
    /// The strategy of the proxy group: `select`, `url-test`, `fallback` or
    /// `load-balance`.
    pub kind: String,
    /// The parameters of the proxy group as JSON.
    pub params: String,
    pub enabled: bool,
    pub position: i64,
    /// The address of the icon of the proxy group; empty when it has none.
    pub icon: String,
    /// The proxy the group points at when the core starts; empty when the
    /// group does not say.
    pub default_selected: String,
}

/// One member of a policy group, as stored in the database.
///
/// `source` is `group` for an exit group and `node` for a single node;
/// `reference` is the id it points at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PolicyMemberRow {
    pub source: String,
    pub reference: String,
}

/// A routing rule as stored in the database.
///
/// The rule model itself lives in `features::routing_rules`; the store keeps
/// the row in its own terms so the two features stay independent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoutingRuleRow {
    pub id: String,
    /// The kind of the rule, as the core knows it: `DOMAIN`, `GEOSITE` …
    pub kind: String,
    /// What the rule matches. Empty for `MATCH`.
    pub value: String,
    /// The proxy group the matched traffic goes to: the id of a policy group,
    /// or `DIRECT` or `REJECT`.
    pub target: String,
    /// Whether the rule does not resolve the domain before it matches.
    pub no_resolve: bool,
    /// Whether the rule matches the source address instead of the target one.
    pub src: bool,
    /// The settings of the rule set the rule points at, as JSON.
    ///
    /// Empty when the rule points at no rule set.
    pub rule_set: String,
    pub enabled: bool,
    pub position: i64,
}

/// The last measured delay of a node.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NodeDelay {
    /// The node this measurement belongs to.
    pub node_id: String,
    /// The measured delay in ms; `None` means the node could not be reached.
    pub delay: Option<u64>,
    /// How the measurement was made, shown when hovering the tag.
    pub via: String,
    /// When the measurement was made, in unix seconds.
    pub tested_at: u64,
}

/// The store for the subscriptions, the nodes and the exit groups.
#[derive(Clone, Debug)]
pub struct SubscriptionStore {
    database_path: PathBuf,
    files_dir: PathBuf,
}

/// The path of the subscriptions database in the application's data directory.
///
/// A reader that only needs a few columns can open the file read-only without
/// creating or upgrading the schema.
pub fn default_database_path() -> Result<PathBuf, String> {
    let directory = core_manager::app_data_dir().map_err(|error| error.to_string())?;
    Ok(directory.join("subscriptions.sqlite3"))
}

impl SubscriptionStore {
    pub fn from_app_data() -> Result<Self, String> {
        let directory = core_manager::app_data_dir().map_err(|error| error.to_string())?;
        Self::new(
            directory.join("subscriptions.sqlite3"),
            directory.join("subscribes"),
        )
    }

    pub fn new(
        database_path: impl Into<PathBuf>,
        files_dir: impl Into<PathBuf>,
    ) -> Result<Self, String> {
        let store = Self {
            database_path: database_path.into(),
            files_dir: files_dir.into(),
        };
        if let Some(parent) = store.database_path.parent() {
            fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        fs::create_dir_all(&store.files_dir).map_err(|error| error.to_string())?;
        store.initialize()?;
        Ok(store)
    }

    pub fn list(&self) -> Result<Vec<Subscription>, String> {
        let connection = self.connect()?;
        let mut statement = connection
            .prepare(
                "SELECT s.id, s.name, s.url, s.user_agent, s.enabled, s.file_name, s.upload, s.download, s.total, s.expire, s.updated_at, s.last_error, s.created_at, s.name_prefix, s.auto_update,
                        (SELECT COUNT(*) FROM nodes n WHERE n.subscription_id = s.id) AS node_count
                 FROM subscriptions s ORDER BY s.created_at DESC, s.id DESC",
            )
            .map_err(|error| error.to_string())?;
        let rows = statement
            .query_map([], subscription_from_row)
            .map_err(|error| error.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|error| error.to_string())
    }

    pub fn get(&self, id: &str) -> Result<Subscription, String> {
        let connection = self.connect()?;
        connection
            .query_row(
                "SELECT s.id, s.name, s.url, s.user_agent, s.enabled, s.file_name, s.upload, s.download, s.total, s.expire, s.updated_at, s.last_error, s.created_at, s.name_prefix, s.auto_update,
                        (SELECT COUNT(*) FROM nodes n WHERE n.subscription_id = s.id) AS node_count
                 FROM subscriptions s WHERE s.id = ?1",
                params![id],
                subscription_from_row,
            )
            .map_err(|error| format!("未找到订阅：{error}"))
    }

    pub fn add(
        &self,
        url: &str,
        user_agent: &str,
        payload: &SubscriptionPayload,
    ) -> Result<Subscription, String> {
        let id = generate_id();
        let file_name = format!("{id}.yaml");
        let name = payload
            .name
            .clone()
            .filter(|name| !name.trim().is_empty())
            .unwrap_or_else(|| super::parser::derive_name_from_url(url));
        let file_path = self.files_dir.join(&file_name);
        atomic_write(&file_path, payload.profile_text.as_bytes())?;

        let now = now_seconds();
        let result = self.connect()?.execute(
            "INSERT INTO subscriptions
             (id, name, url, user_agent, enabled, file_name, upload, download, total, expire, updated_at, created_at, last_error)
             VALUES (?1, ?2, ?3, ?4, 1, ?5, ?6, ?7, ?8, ?9, ?10, ?10, NULL)",
            params![
                id,
                name,
                url,
                user_agent,
                file_name,
                payload.usage.upload,
                payload.usage.download,
                payload.usage.total,
                payload.usage.expire.map(|value| value as i64),
                now,
            ],
        );

        match result {
            Ok(_) => {
                self.sync_nodes(
                    &id,
                    &super::nodes::nodes_from_profile(&id, &payload.profile_text),
                )?;
                self.get(&id)
            }
            Err(error) => {
                let _ = fs::remove_file(file_path);
                Err(format!("保存订阅设置失败：{error}"))
            }
        }
    }

    pub fn update_settings(
        &self,
        id: &str,
        patch: SubscriptionSettingsPatch,
    ) -> Result<Subscription, String> {
        let current = self.get(id)?;
        let name = patch
            .name
            .map(|name| name.trim().to_string())
            .filter(|name| !name.is_empty())
            .unwrap_or(current.name);
        let url = patch
            .url
            .map(|url| url.trim().to_string())
            .filter(|url| !url.is_empty())
            .unwrap_or(current.url);
        let user_agent = patch
            .user_agent
            .map(|user_agent| user_agent.trim().to_string())
            .filter(|user_agent| !user_agent.is_empty())
            .unwrap_or(current.user_agent);
        let enabled = patch.enabled.unwrap_or(current.enabled);
        let auto_update = patch.auto_update.unwrap_or(current.auto_update);
        // Not trimmed: a trailing space is the user's separator (e.g. "HK "), and
        // trimming it would change the node names they asked for.
        let name_prefix = patch.name_prefix.unwrap_or(current.name_prefix);

        self.connect()?
            .execute(
                "UPDATE subscriptions SET name = ?1, url = ?2, user_agent = ?3, enabled = ?4, name_prefix = ?5, auto_update = ?6 WHERE id = ?7",
                params![
                    name,
                    url,
                    user_agent,
                    enabled as i32,
                    name_prefix,
                    auto_update as i32,
                    id
                ],
            )
            .map_err(|error| format!("更新订阅设置失败：{error}"))?;
        self.get(id)
    }

    pub fn mark_updated(
        &self,
        id: &str,
        payload: &SubscriptionPayload,
    ) -> Result<Subscription, String> {
        let current = self.get(id)?;
        let file_path = self.files_dir.join(&current.file_name);
        atomic_write(&file_path, payload.profile_text.as_bytes())?;
        self.connect()?
            .execute(
                "UPDATE subscriptions SET upload = ?1, download = ?2, total = ?3, expire = ?4, updated_at = ?5, last_error = NULL WHERE id = ?6",
                params![
                    payload.usage.upload,
                    payload.usage.download,
                    payload.usage.total,
                    payload.usage.expire.map(|value| value as i64),
                    now_seconds(),
                    id,
                ],
            )
            .map_err(|error| format!("更新订阅信息失败：{error}"))?;
        self.sync_nodes(
            id,
            &super::nodes::nodes_from_profile(id, &payload.profile_text),
        )?;
        self.get(id)
    }

    pub fn set_error(&self, id: &str, error: &str) -> Result<(), String> {
        self.connect()?
            .execute(
                "UPDATE subscriptions SET last_error = ?1, updated_at = ?2 WHERE id = ?3",
                params![error, now_seconds(), id],
            )
            .map_err(|error| format!("记录订阅错误失败：{error}"))?;
        Ok(())
    }

    /// Takes the error of the last update off the subscription.
    ///
    /// The update starts with a clean card, so it does not keep saying what
    /// happened last time while the new update is running.
    pub fn clear_error(&self, id: &str) -> Result<(), String> {
        self.connect()?
            .execute(
                "UPDATE subscriptions SET last_error = NULL WHERE id = ?1",
                params![id],
            )
            .map_err(|error| format!("清除订阅错误失败：{error}"))?;
        Ok(())
    }

    pub fn read_profile(&self, subscription: &Subscription) -> Result<String, String> {
        let file_path = self.files_dir.join(&subscription.file_name);
        fs::read_to_string(&file_path)
            .map_err(|error| format!("读取订阅「{}」失败：{error}", subscription.name))
    }

    /// When the automatic update last ran, in seconds since the epoch.
    ///
    /// `None` when it has never run.
    pub fn last_auto_update_round(&self) -> Result<Option<u64>, String> {
        let connection = self.connect()?;
        let mut statement = connection
            .prepare("SELECT ran_at FROM auto_update_rounds WHERE id = 1")
            .map_err(|error| format!("读取定期更新时间失败：{error}"))?;
        let mut rows = statement
            .query([])
            .map_err(|error| format!("读取定期更新时间失败：{error}"))?;
        match rows
            .next()
            .map_err(|error| format!("读取定期更新时间失败：{error}"))?
        {
            Some(row) => {
                let ran_at: i64 = row
                    .get(0)
                    .map_err(|error| format!("读取定期更新时间失败：{error}"))?;
                Ok(Some(ran_at.max(0) as u64))
            }
            None => Ok(None),
        }
    }

    /// Records that the automatic update ran at the given time.
    ///
    /// The time is when the round started, so a slow round does not make the
    /// next one run on top of it.
    pub fn record_auto_update_round(&self, ran_at: u64) -> Result<(), String> {
        self.connect()?
            .execute(
                "INSERT INTO auto_update_rounds (id, ran_at) VALUES (1, ?1)
                 ON CONFLICT(id) DO UPDATE SET ran_at = excluded.ran_at",
                params![ran_at as i64],
            )
            .map(|_| ())
            .map_err(|error| format!("记录定期更新时间失败：{error}"))
    }

    pub fn remove(&self, id: &str) -> Result<(), String> {
        let current = self.get(id)?;
        self.connect()?
            .execute("DELETE FROM subscriptions WHERE id = ?1", params![id])
            .map_err(|error| format!("删除订阅失败：{error}"))?;
        // The nodes of a removed subscription go with it.
        self.connect()?
            .execute("DELETE FROM nodes WHERE subscription_id = ?1", params![id])
            .map_err(|error| format!("删除订阅节点失败：{error}"))?;
        let file_path = self.files_dir.join(current.file_name);
        if file_path.exists() {
            fs::remove_file(&file_path).map_err(|error| format!("删除订阅文件失败：{error}"))?;
        }
        Ok(())
    }

    /// Writes the nodes of one subscription.
    ///
    /// The connection information of the nodes that are still there is updated,
    /// new nodes are inserted and the nodes that the subscription no longer has
    /// are deleted.
    pub fn sync_nodes(&self, subscription_id: &str, nodes: &[NodeRecord]) -> Result<(), String> {
        let mut connection = self.connect()?;
        let transaction = connection
            .transaction()
            .map_err(|error| format!("同步节点失败：{error}"))?;
        {
            let mut upsert = transaction
                .prepare(
                    "INSERT INTO nodes (id, subscription_id, name, kind, server, port, position, config)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                     ON CONFLICT(id) DO UPDATE SET
                        subscription_id = excluded.subscription_id,
                        name = excluded.name,
                        kind = excluded.kind,
                        server = excluded.server,
                        port = excluded.port,
                        position = excluded.position,
                        config = excluded.config",
                )
                .map_err(|error| format!("同步节点失败：{error}"))?;
            for node in nodes {
                upsert
                    .execute(params![
                        node.id,
                        node.subscription_id,
                        node.name,
                        node.kind,
                        node.server,
                        node.port.map(|port| port as i64),
                        node.position,
                        node.config,
                    ])
                    .map_err(|error| format!("写入节点失败：{error}"))?;
            }
        }
        // The nodes the subscription no longer has are gone.
        let ids = serde_json::to_string(
            &nodes
                .iter()
                .map(|node| node.id.clone())
                .collect::<Vec<String>>(),
        )
        .map_err(|error| format!("删除过期节点失败：{error}"))?;
        transaction
            .execute(
                "DELETE FROM nodes WHERE subscription_id = ?1 AND id NOT IN (SELECT value FROM json_each(?2))",
                params![subscription_id, ids],
            )
            .map_err(|error| format!("删除过期节点失败：{error}"))?;
        transaction
            .commit()
            .map_err(|error| format!("同步节点失败：{error}"))?;
        Ok(())
    }

    /// The stored nodes of the given subscriptions, in subscription order.
    pub fn list_nodes(&self, subscription_ids: &[String]) -> Result<Vec<NodeRecord>, String> {
        if subscription_ids.is_empty() {
            return Ok(Vec::new());
        }
        // One placeholder per subscription, so the ids can be bound one by one.
        let placeholders = (1..=subscription_ids.len())
            .map(|index| format!("?{index}"))
            .collect::<Vec<_>>()
            .join(", ");
        let sql = format!(
            "SELECT id, subscription_id, name, kind, server, port, position, config
             FROM nodes WHERE subscription_id IN ({placeholders})
             ORDER BY subscription_id, position, name"
        );
        let connection = self.connect()?;
        let mut statement = connection
            .prepare(&sql)
            .map_err(|error| error.to_string())?;
        let rows = statement
            .query_map(
                rusqlite::params_from_iter(subscription_ids.iter()),
                node_from_row,
            )
            .map_err(|error| error.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|error| error.to_string())
    }

    /// Writes the measured delays of the nodes.
    pub fn save_node_delays(&self, delays: &[NodeDelay]) -> Result<(), String> {
        if delays.is_empty() {
            return Ok(());
        }
        let mut connection = self.connect()?;
        let transaction = connection
            .transaction()
            .map_err(|error| format!("保存测速结果失败：{error}"))?;
        {
            let mut upsert = transaction
                .prepare(
                    "INSERT INTO node_delays (node_id, delay, via, tested_at)
                     VALUES (?1, ?2, ?3, ?4)
                     ON CONFLICT(node_id) DO UPDATE SET
                        delay = excluded.delay,
                        via = excluded.via,
                        tested_at = excluded.tested_at",
                )
                .map_err(|error| format!("保存测速结果失败：{error}"))?;
            for delay in delays {
                upsert
                    .execute(params![
                        delay.node_id,
                        delay.delay.map(|value| value as i64),
                        delay.via,
                        delay.tested_at as i64,
                    ])
                    .map_err(|error| format!("保存测速结果失败：{error}"))?;
            }
        }
        transaction
            .commit()
            .map_err(|error| format!("保存测速结果失败：{error}"))
    }

    /// The measured delays of the nodes.
    pub fn list_node_delays(&self) -> Result<Vec<NodeDelay>, String> {
        let connection = self.connect()?;
        let mut statement = connection
            .prepare("SELECT node_id, delay, via, tested_at FROM node_delays")
            .map_err(|error| error.to_string())?;
        let rows = statement
            .query_map([], |row| {
                let delay: Option<i64> = row.get(1)?;
                Ok(NodeDelay {
                    node_id: row.get(0)?,
                    delay: delay.and_then(|value| u64::try_from(value).ok()),
                    via: row.get(2)?,
                    tested_at: row.get::<_, i64>(3)?.max(0) as u64,
                })
            })
            .map_err(|error| error.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|error| error.to_string())
    }

    /// The policy groups, in the order the user arranged them.
    pub fn list_policy_groups(&self) -> Result<Vec<PolicyGroupRow>, String> {
        let connection = self.connect()?;
        let mut statement = connection
            .prepare(
                "SELECT id, name, kind, params, enabled, position, icon, default_selected
                 FROM policy_groups ORDER BY position, name",
            )
            .map_err(|error| error.to_string())?;
        let rows = statement
            .query_map([], policy_group_from_row)
            .map_err(|error| error.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|error| error.to_string())
    }

    /// Writes a policy group, replacing the one with the same id.
    pub fn save_policy_group(&self, group: &PolicyGroupRow) -> Result<(), String> {
        self.connect()?
            .execute(
                "INSERT INTO policy_groups
                     (id, name, kind, params, enabled, position, icon, default_selected)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT(id) DO UPDATE SET
                    name = excluded.name,
                    kind = excluded.kind,
                    params = excluded.params,
                    enabled = excluded.enabled,
                    position = excluded.position,
                    icon = excluded.icon,
                    default_selected = excluded.default_selected",
                params![
                    group.id,
                    group.name,
                    group.kind,
                    group.params,
                    group.enabled as i32,
                    group.position,
                    group.icon,
                    group.default_selected,
                ],
            )
            .map_err(|error| format!("保存策略组失败：{error}"))?;
        Ok(())
    }

    /// Removes a policy group and its members.
    pub fn delete_policy_group(&self, id: &str) -> Result<(), String> {
        let mut connection = self.connect()?;
        let transaction = connection
            .transaction()
            .map_err(|error| format!("删除策略组失败：{error}"))?;
        transaction
            .execute(
                "DELETE FROM policy_group_members WHERE group_id = ?1",
                params![id],
            )
            .map_err(|error| format!("删除策略组失败：{error}"))?;
        transaction
            .execute("DELETE FROM policy_groups WHERE id = ?1", params![id])
            .map_err(|error| format!("删除策略组失败：{error}"))?;
        transaction
            .commit()
            .map_err(|error| format!("删除策略组失败：{error}"))
    }

    /// The members of one policy group, in the order the user arranged them.
    pub fn list_policy_group_members(
        &self,
        group_id: &str,
    ) -> Result<Vec<PolicyMemberRow>, String> {
        let connection = self.connect()?;
        let mut statement = connection
            .prepare(
                "SELECT source, reference FROM policy_group_members
                 WHERE group_id = ?1 ORDER BY position",
            )
            .map_err(|error| error.to_string())?;
        let rows = statement
            .query_map(params![group_id], |row| {
                Ok(PolicyMemberRow {
                    source: row.get(0)?,
                    reference: row.get(1)?,
                })
            })
            .map_err(|error| error.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|error| error.to_string())
    }

    /// Replaces the members of one policy group.
    pub fn sync_policy_group_members(
        &self,
        group_id: &str,
        members: &[PolicyMemberRow],
    ) -> Result<(), String> {
        let mut connection = self.connect()?;
        let transaction = connection
            .transaction()
            .map_err(|error| format!("更新策略组成员失败：{error}"))?;
        transaction
            .execute(
                "DELETE FROM policy_group_members WHERE group_id = ?1",
                params![group_id],
            )
            .map_err(|error| format!("更新策略组成员失败：{error}"))?;
        {
            let mut insert = transaction
                .prepare(
                    "INSERT INTO policy_group_members (group_id, position, source, reference)
                     VALUES (?1, ?2, ?3, ?4)",
                )
                .map_err(|error| format!("更新策略组成员失败：{error}"))?;
            for (position, member) in members.iter().enumerate() {
                insert
                    .execute(params![
                        group_id,
                        position as i64,
                        member.source,
                        member.reference
                    ])
                    .map_err(|error| format!("更新策略组成员失败：{error}"))?;
            }
        }
        transaction
            .commit()
            .map_err(|error| format!("更新策略组成员失败：{error}"))
    }

    /// The routing rules, in the order they are tried in.
    pub fn list_routing_rules(&self) -> Result<Vec<RoutingRuleRow>, String> {
        let connection = self.connect()?;
        let mut statement = connection
            .prepare(
                "SELECT id, kind, value, target, no_resolve, src, rule_set, enabled, position
                 FROM routing_rules
                 ORDER BY position, id",
            )
            .map_err(|error| error.to_string())?;
        let rows = statement
            .query_map([], routing_rule_from_row)
            .map_err(|error| error.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|error| error.to_string())
    }

    /// Writes a rule, replacing the one with the same id.
    pub fn save_routing_rule(&self, rule: &RoutingRuleRow) -> Result<(), String> {
        self.connect()?
            .execute(
                "INSERT INTO routing_rules
                 (id, kind, value, target, no_resolve, src, rule_set, enabled, position)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                 ON CONFLICT(id) DO UPDATE SET
                    kind = excluded.kind,
                    value = excluded.value,
                    target = excluded.target,
                    no_resolve = excluded.no_resolve,
                    src = excluded.src,
                    rule_set = excluded.rule_set,
                    enabled = excluded.enabled,
                    position = excluded.position",
                params![
                    rule.id,
                    rule.kind,
                    rule.value,
                    rule.target,
                    rule.no_resolve as i32,
                    rule.src as i32,
                    rule.rule_set,
                    rule.enabled as i32,
                    rule.position,
                ],
            )
            .map_err(|error| format!("保存路由规则失败：{error}"))?;
        Ok(())
    }

    /// Removes a rule.
    pub fn delete_routing_rule(&self, id: &str) -> Result<(), String> {
        self.connect()?
            .execute("DELETE FROM routing_rules WHERE id = ?1", params![id])
            .map_err(|error| format!("删除路由规则失败：{error}"))?;
        Ok(())
    }

    /// The exit groups, in the order the user arranged them.
    pub fn list_groups(&self) -> Result<Vec<GroupRow>, String> {
        let connection = self.connect()?;
        let mut statement = connection
            .prepare(
                "SELECT id, name, combinator, conditions, enabled, position, kind, params, icon, nodes
                 FROM node_groups ORDER BY position, name",
            )
            .map_err(|error| error.to_string())?;
        let rows = statement
            .query_map([], group_from_row)
            .map_err(|error| error.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|error| error.to_string())
    }

    /// Writes an exit group, replacing the one with the same id.
    pub fn save_group(&self, group: &GroupRow) -> Result<(), String> {
        self.connect()?
            .execute(
                "INSERT INTO node_groups (id, name, combinator, conditions, enabled, position, kind, params, icon, nodes)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
                 ON CONFLICT(id) DO UPDATE SET
                    name = excluded.name,
                    combinator = excluded.combinator,
                    conditions = excluded.conditions,
                    enabled = excluded.enabled,
                    position = excluded.position,
                    kind = excluded.kind,
                    params = excluded.params,
                    icon = excluded.icon,
                    nodes = excluded.nodes",
                params![
                    group.id,
                    group.name,
                    group.combinator,
                    group.conditions,
                    group.enabled as i32,
                    group.position,
                    group.kind,
                    group.params,
                    group.icon,
                    group.nodes,
                ],
            )
            .map_err(|error| format!("保存出口分组失败：{error}"))?;
        Ok(())
    }

    /// Removes an exit group and its members.
    pub fn delete_group(&self, id: &str) -> Result<(), String> {
        let mut connection = self.connect()?;
        let transaction = connection
            .transaction()
            .map_err(|error| format!("删除出口分组失败：{error}"))?;
        transaction
            .execute(
                "DELETE FROM node_group_members WHERE group_id = ?1",
                params![id],
            )
            .map_err(|error| format!("删除出口分组失败：{error}"))?;
        transaction
            .execute("DELETE FROM node_groups WHERE id = ?1", params![id])
            .map_err(|error| format!("删除出口分组失败：{error}"))?;
        transaction
            .commit()
            .map_err(|error| format!("删除出口分组失败：{error}"))?;
        Ok(())
    }

    /// The ids of the nodes of one group, sorted.
    pub fn group_member_ids(&self, group_id: &str) -> Result<Vec<String>, String> {
        let connection = self.connect()?;
        let mut statement = connection
            .prepare("SELECT node_id FROM node_group_members WHERE group_id = ?1 ORDER BY node_id")
            .map_err(|error| error.to_string())?;
        let rows = statement
            .query_map(params![group_id], |row| row.get::<_, String>(0))
            .map_err(|error| error.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|error| error.to_string())
    }

    /// Replaces the nodes of one group.
    pub fn sync_group_members(&self, group_id: &str, node_ids: &[String]) -> Result<(), String> {
        let mut connection = self.connect()?;
        let transaction = connection
            .transaction()
            .map_err(|error| format!("更新分组节点失败：{error}"))?;
        transaction
            .execute(
                "DELETE FROM node_group_members WHERE group_id = ?1",
                params![group_id],
            )
            .map_err(|error| format!("更新分组节点失败：{error}"))?;
        {
            let mut insert = transaction
                .prepare(
                    "INSERT OR IGNORE INTO node_group_members (group_id, node_id) VALUES (?1, ?2)",
                )
                .map_err(|error| format!("更新分组节点失败：{error}"))?;
            for node_id in node_ids {
                insert
                    .execute(params![group_id, node_id])
                    .map_err(|error| format!("更新分组节点失败：{error}"))?;
            }
        }
        transaction
            .commit()
            .map_err(|error| format!("更新分组节点失败：{error}"))?;
        Ok(())
    }

    /// Creates or upgrades the schema. Each step runs only when `user_version`
    /// is behind it, so the same code opens new and existing databases.
    fn initialize(&self) -> Result<(), String> {
        let connection = self.connect()?;
        let version: i64 = connection
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .map_err(|error| format!("读取订阅数据库版本失败：{error}"))?;
        if version < 1 {
            connection
                .execute_batch(
                    "CREATE TABLE IF NOT EXISTS subscriptions (
                        id TEXT PRIMARY KEY,
                        name TEXT NOT NULL,
                        url TEXT NOT NULL,
                        user_agent TEXT NOT NULL,
                        enabled INTEGER NOT NULL,
                        file_name TEXT NOT NULL UNIQUE,
                        upload INTEGER NOT NULL DEFAULT 0,
                        download INTEGER NOT NULL DEFAULT 0,
                        total INTEGER NOT NULL DEFAULT 0,
                        expire INTEGER,
                        updated_at INTEGER NOT NULL,
                        last_error TEXT
                    );
                    PRAGMA user_version = 1;",
                )
                .map_err(|error| format!("初始化订阅数据库失败：{error}"))?;
        }
        if version < 2 {
            // The add time was never stored. Existing rows fall back to `updated_at`,
            // the closest recorded time, so their order is approximate until re-added.
            connection
                .execute_batch(
                    "ALTER TABLE subscriptions ADD COLUMN created_at INTEGER NOT NULL DEFAULT 0;
                     UPDATE subscriptions SET created_at = updated_at WHERE created_at = 0;
                     PRAGMA user_version = 2;",
                )
                .map_err(|error| format!("升级订阅数据库失败：{error}"))?;
        }
        if version < 3 {
            connection
                .execute_batch(
                    "ALTER TABLE subscriptions ADD COLUMN name_prefix TEXT NOT NULL DEFAULT '';
                     PRAGMA user_version = 3;",
                )
                .map_err(|error| format!("升级订阅数据库失败：{error}"))?;
        }
        if version < 4 {
            // The nodes of the subscriptions and the exit groups. The groups
            // replace the `node-groups.yaml` file, which is read once and
            // imported when it is still there.
            connection
                .execute_batch(
                    "CREATE TABLE IF NOT EXISTS nodes (
                        id TEXT PRIMARY KEY,
                        subscription_id TEXT NOT NULL,
                        name TEXT NOT NULL,
                        kind TEXT NOT NULL DEFAULT '',
                        server TEXT NOT NULL DEFAULT '',
                        port INTEGER,
                        position INTEGER NOT NULL DEFAULT 0,
                        config TEXT NOT NULL DEFAULT '{}'
                    );
                    CREATE INDEX IF NOT EXISTS nodes_by_subscription ON nodes(subscription_id);
                    CREATE TABLE IF NOT EXISTS node_groups (
                        id TEXT PRIMARY KEY,
                        name TEXT NOT NULL,
                        combinator TEXT NOT NULL DEFAULT 'all',
                        conditions TEXT NOT NULL DEFAULT '[]',
                        enabled INTEGER NOT NULL DEFAULT 1,
                        position INTEGER NOT NULL DEFAULT 0
                    );
                    CREATE TABLE IF NOT EXISTS node_group_members (
                        group_id TEXT NOT NULL,
                        node_id TEXT NOT NULL,
                        PRIMARY KEY (group_id, node_id)
                    );
                    PRAGMA user_version = 4;",
                )
                .map_err(|error| format!("升级订阅数据库失败：{error}"))?;
        }
        if version < 5 {
            // The strategy of the proxy group and its parameters.
            connection
                .execute_batch(
                    "ALTER TABLE node_groups ADD COLUMN kind TEXT NOT NULL DEFAULT 'select';
                     ALTER TABLE node_groups ADD COLUMN params TEXT NOT NULL DEFAULT '{}';
                     PRAGMA user_version = 5;",
                )
                .map_err(|error| format!("升级订阅数据库失败：{error}"))?;
        }
        if version < 6 {
            // The last measured delay of every node, so the pages can show the
            // last result without measuring again.
            connection
                .execute_batch(
                    "CREATE TABLE IF NOT EXISTS node_delays (
                        node_id TEXT PRIMARY KEY,
                        delay INTEGER,
                        via TEXT NOT NULL DEFAULT '',
                        tested_at INTEGER NOT NULL DEFAULT 0
                    );
                    PRAGMA user_version = 6;",
                )
                .map_err(|error| format!("升级订阅数据库失败：{error}"))?;
        }
        if version < 7 {
            // The policy groups: the proxy groups the core routes through.
            connection
                .execute_batch(
                    "CREATE TABLE IF NOT EXISTS policy_groups (
                        id TEXT PRIMARY KEY,
                        name TEXT NOT NULL,
                        kind TEXT NOT NULL DEFAULT 'select',
                        params TEXT NOT NULL DEFAULT '{}',
                        enabled INTEGER NOT NULL DEFAULT 1,
                        position INTEGER NOT NULL DEFAULT 0
                    );
                    CREATE TABLE IF NOT EXISTS policy_group_members (
                        group_id TEXT NOT NULL,
                        position INTEGER NOT NULL DEFAULT 0,
                        source TEXT NOT NULL,
                        reference TEXT NOT NULL,
                        PRIMARY KEY (group_id, position)
                    );
                    PRAGMA user_version = 7;",
                )
                .map_err(|error| format!("升级订阅数据库失败：{error}"))?;
        }
        if version < 8 {
            // The routing rules: which traffic goes through which policy group.
            connection
                .execute_batch(
                    "CREATE TABLE IF NOT EXISTS routing_rules (
                        id TEXT PRIMARY KEY,
                        kind TEXT NOT NULL,
                        value TEXT NOT NULL DEFAULT '',
                        target TEXT NOT NULL,
                        enabled INTEGER NOT NULL DEFAULT 1,
                        position INTEGER NOT NULL DEFAULT 0
                    );
                    PRAGMA user_version = 8;",
                )
                .map_err(|error| format!("升级订阅数据库失败：{error}"))?;
        }
        if version < 9 {
            // The icon of a proxy group: the address of its image.
            connection
                .execute_batch(
                    "ALTER TABLE node_groups ADD COLUMN icon TEXT NOT NULL DEFAULT '';
                     ALTER TABLE policy_groups ADD COLUMN icon TEXT NOT NULL DEFAULT '';
                     PRAGMA user_version = 9;",
                )
                .map_err(|error| format!("升级订阅数据库失败：{error}"))?;
        }
        if version < 10 {
            // Whether a subscription takes part in the automatic update. The
            // existing subscriptions join in, as they did before.
            connection
                .execute_batch(
                    "ALTER TABLE subscriptions ADD COLUMN auto_update INTEGER NOT NULL DEFAULT 1;
                     PRAGMA user_version = 10;",
                )
                .map_err(|error| format!("升级订阅数据库失败：{error}"))?;
        }
        if version < 11 {
            // When the automatic update last ran. The update is one round for
            // all the subscriptions that take part, so the time of the round
            // is kept on its own rather than on each subscription.
            connection
                .execute_batch(
                    "CREATE TABLE IF NOT EXISTS auto_update_rounds (
                        id INTEGER PRIMARY KEY,
                        ran_at INTEGER NOT NULL
                    );
                     PRAGMA user_version = 11;",
                )
                .map_err(|error| format!("升级订阅数据库失败：{error}"))?;
        }
        if version < 12 {
            // The nodes the user picked by hand for an exit group. The group
            // holds them and not the nodes its conditions pick.
            connection
                .execute_batch(
                    "ALTER TABLE node_groups ADD COLUMN nodes TEXT NOT NULL DEFAULT '[]';
                     PRAGMA user_version = 12;",
                )
                .map_err(|error| format!("升级订阅数据库失败：{error}"))?;
        }
        if version < 13 {
            // Whether a rule does not resolve the domain before it matches. The
            // rules that are already there do not resolve the domain.
            connection
                .execute_batch(
                    "ALTER TABLE routing_rules ADD COLUMN no_resolve INTEGER NOT NULL DEFAULT 0;
                     PRAGMA user_version = 13;",
                )
                .map_err(|error| format!("升级订阅数据库失败：{error}"))?;
        }
        if version < 14 {
            // Whether a rule matches the source address, and the settings of
            // the rule set it points at.
            connection
                .execute_batch(
                    "ALTER TABLE routing_rules ADD COLUMN src INTEGER NOT NULL DEFAULT 0;
                     ALTER TABLE routing_rules ADD COLUMN rule_set TEXT NOT NULL DEFAULT '';
                     PRAGMA user_version = 14;",
                )
                .map_err(|error| format!("升级订阅数据库失败：{error}"))?;
        }
        if version < 15 {
            // The proxy a policy group points at when the core starts. The
            // groups that are already there do not say, and then the core
            // picks the first proxy of the group.
            connection
                .execute_batch(
                    "ALTER TABLE policy_groups ADD COLUMN default_selected TEXT NOT NULL DEFAULT '';
                     PRAGMA user_version = 15;",
                )
                .map_err(|error| format!("升级订阅数据库失败：{error}"))?;
        }
        Ok(())
    }

    fn connect(&self) -> Result<Connection, String> {
        let connection = Connection::open(&self.database_path)
            .map_err(|error| format!("打开订阅数据库失败：{error}"))?;
        // The node and group tables refer to each other; the cascades only run
        // when SQLite is told to enforce them.
        connection
            .execute_batch("PRAGMA foreign_keys = ON;")
            .map_err(|error| format!("打开订阅数据库失败：{error}"))?;
        Ok(connection)
    }
}

fn subscription_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Subscription> {
    let enabled: i32 = row.get(4)?;
    let expire: Option<i64> = row.get(9)?;
    let auto_update: i32 = row.get(14)?;
    Ok(Subscription {
        id: row.get(0)?,
        name: row.get(1)?,
        url: row.get(2)?,
        user_agent: row.get(3)?,
        enabled: enabled != 0,
        file_name: row.get(5)?,
        usage: super::model::SubscriptionUsage {
            upload: row.get::<_, i64>(6)? as u64,
            download: row.get::<_, i64>(7)? as u64,
            total: row.get::<_, i64>(8)? as u64,
            expire: expire.map(|value| value as u64),
        },
        updated_at: row.get::<_, i64>(10)? as u64,
        last_error: row.get(11)?,
        created_at: row.get::<_, i64>(12)? as u64,
        name_prefix: row.get(13)?,
        auto_update: auto_update != 0,
        node_count: row.get::<_, i64>(15)? as u64,
    })
}

fn node_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<NodeRecord> {
    let port: Option<i64> = row.get(5)?;
    Ok(NodeRecord {
        id: row.get(0)?,
        subscription_id: row.get(1)?,
        name: row.get(2)?,
        kind: row.get(3)?,
        server: row.get(4)?,
        port: port.and_then(|value| u16::try_from(value).ok()),
        position: row.get(6)?,
        config: row.get(7)?,
    })
}

fn group_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<GroupRow> {
    let enabled: i32 = row.get(4)?;
    Ok(GroupRow {
        id: row.get(0)?,
        name: row.get(1)?,
        combinator: row.get(2)?,
        conditions: row.get(3)?,
        enabled: enabled != 0,
        position: row.get(5)?,
        kind: row.get(6)?,
        params: row.get(7)?,
        icon: row.get(8)?,
        nodes: row.get(9)?,
    })
}

fn policy_group_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<PolicyGroupRow> {
    let enabled: i32 = row.get(4)?;
    Ok(PolicyGroupRow {
        id: row.get(0)?,
        name: row.get(1)?,
        kind: row.get(2)?,
        params: row.get(3)?,
        enabled: enabled != 0,
        position: row.get(5)?,
        icon: row.get(6)?,
        default_selected: row.get(7)?,
    })
}

fn routing_rule_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<RoutingRuleRow> {
    let no_resolve: i32 = row.get(4)?;
    let src: i32 = row.get(5)?;
    let enabled: i32 = row.get(7)?;
    Ok(RoutingRuleRow {
        id: row.get(0)?,
        kind: row.get(1)?,
        value: row.get(2)?,
        target: row.get(3)?,
        no_resolve: no_resolve != 0,
        src: src != 0,
        rule_set: row.get(6)?,
        enabled: enabled != 0,
        position: row.get(8)?,
    })
}

fn generate_id() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    let counter = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    format!("{:x}-{:x}", nanos, counter)
}

fn now_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::subscription_manager::model::SubscriptionPayload;
    use crate::features::subscription_manager::nodes::{node_id, nodes_from_profile};

    fn temporary_store() -> (SubscriptionStore, PathBuf) {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!(
            "clashhub-subscription-test-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let store =
            SubscriptionStore::new(root.join("subscriptions.sqlite3"), root.join("subscribes"))
                .unwrap();
        (store, root)
    }

    fn payload(name: Option<&str>, profile: &str) -> SubscriptionPayload {
        SubscriptionPayload {
            name: name.map(str::to_string),
            usage: crate::features::subscription_manager::model::SubscriptionUsage {
                upload: 10,
                download: 20,
                total: 100,
                expire: Some(1_893_456_000),
            },
            profile_text: profile.to_string(),
            skipped: 0,
        }
    }

    /// Writes a database in the schema version 1 layout that existing users have,
    /// with one row, and returns its path.
    fn legacy_v1_database(name: &str) -> (PathBuf, PathBuf) {
        let root = std::env::temp_dir().join(format!(
            "clashhub-subscription-legacy-{}-{name}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("subscribes")).unwrap();
        let database = root.join("subscriptions.sqlite3");
        let connection = Connection::open(&database).unwrap();
        connection
            .execute_batch(
                "CREATE TABLE subscriptions (
                    id TEXT PRIMARY KEY,
                    name TEXT NOT NULL,
                    url TEXT NOT NULL,
                    user_agent TEXT NOT NULL,
                    enabled INTEGER NOT NULL,
                    file_name TEXT NOT NULL UNIQUE,
                    upload INTEGER NOT NULL DEFAULT 0,
                    download INTEGER NOT NULL DEFAULT 0,
                    total INTEGER NOT NULL DEFAULT 0,
                    expire INTEGER,
                    updated_at INTEGER NOT NULL,
                    last_error TEXT
                );
                INSERT INTO subscriptions
                 (id, name, url, user_agent, enabled, file_name, updated_at)
                 VALUES ('old', 'legacy', 'https://x', 'ua', 1, 'old.yaml', 1234);
                PRAGMA user_version = 1;",
            )
            .unwrap();
        (root, database)
    }

    #[test]
    fn legacy_database_upgrades_and_keeps_its_rows() {
        let (root, database) = legacy_v1_database("upgrade");
        let store = SubscriptionStore::new(&database, root.join("subscribes")).unwrap();
        let rows = store.list().unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].name, "legacy");
        assert_eq!(rows[0].created_at, 1234, "backfilled from updated_at");
        // The subscriptions that were there before take part in the automatic
        // update, as they did before.
        assert!(rows[0].auto_update);
        let version: i64 = Connection::open(&database)
            .unwrap()
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        assert_eq!(version, 15);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn the_time_of_the_last_round_is_kept() {
        let (store, root) = temporary_store();
        // No round has run yet.
        assert_eq!(store.last_auto_update_round().unwrap(), None);
        store.record_auto_update_round(1234).unwrap();
        assert_eq!(store.last_auto_update_round().unwrap(), Some(1234));
        // The next round replaces the time of the last one.
        store.record_auto_update_round(5678).unwrap();
        assert_eq!(store.last_auto_update_round().unwrap(), Some(5678));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn the_time_of_the_last_round_survives_a_restart() {
        let (store, root) = temporary_store();
        store.record_auto_update_round(4321).unwrap();
        // The store is opened again, as it is when the program starts.
        let store =
            SubscriptionStore::new(root.join("subscriptions.sqlite3"), root.join("subscribes"))
                .unwrap();
        assert_eq!(store.last_auto_update_round().unwrap(), Some(4321));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn list_is_newest_first_by_added_time_not_by_update() {
        let (store, root) = temporary_store();
        let first = store
            .add(
                "https://a",
                "ua",
                &payload(Some("first"), "proxies:\n  - name: n\n"),
            )
            .unwrap();
        let second = store
            .add(
                "https://b",
                "ua",
                &payload(Some("second"), "proxies:\n  - name: n\n"),
            )
            .unwrap();
        // Force distinct, known add times so ordering is deterministic.
        {
            let connection = store.connect().unwrap();
            connection
                .execute(
                    "UPDATE subscriptions SET created_at = 100 WHERE id = ?1",
                    [&first.id],
                )
                .unwrap();
            connection
                .execute(
                    "UPDATE subscriptions SET created_at = 200 WHERE id = ?1",
                    [&second.id],
                )
                .unwrap();
        }
        // Updating the older subscription must not move it above the newer one.
        store
            .update_settings(
                &first.id,
                SubscriptionSettingsPatch {
                    name: Some("renamed".to_string()),
                    ..SubscriptionSettingsPatch::default()
                },
            )
            .unwrap();
        let names: Vec<String> = store.list().unwrap().into_iter().map(|s| s.name).collect();
        assert_eq!(names, ["second", "renamed"]);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn adds_lists_updates_and_removes_subscriptions() {
        let (store, root) = temporary_store();
        let added = store
            .add(
                "https://example.com/nodes.yaml",
                "test-agent",
                &payload(Some("节点"), "proxies:\n  - name: node\n"),
            )
            .unwrap();
        assert_eq!(added.name, "节点");
        assert!(added.enabled);
        // A new subscription takes part in the automatic update until it says
        // otherwise.
        assert!(added.auto_update);
        assert!(store.files_dir.join(&added.file_name).exists());

        let listed = store.list().unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].usage.total, 100);
        assert!(listed[0].auto_update);

        let updated = store
            .update_settings(
                &added.id,
                SubscriptionSettingsPatch {
                    name: Some("新名称".to_string()),
                    url: None,
                    user_agent: None,
                    enabled: Some(false),
                    auto_update: Some(false),
                    name_prefix: Some("HK ".to_string()),
                },
            )
            .unwrap();
        assert_eq!(updated.name, "新名称");
        assert!(!updated.enabled);
        assert!(!updated.auto_update);
        assert_eq!(updated.name_prefix, "HK ");
        assert_eq!(updated.user_agent, "test-agent");

        // The choice of the subscription is kept.
        assert!(!store.get(&added.id).unwrap().auto_update);

        let refreshed = store
            .mark_updated(
                &added.id,
                &payload(Some("ignored"), "proxies:\n  - name: node\n"),
            )
            .unwrap();
        assert_eq!(refreshed.usage.download, 20);
        assert!(refreshed.last_error.is_none());

        store.set_error(&added.id, "更新失败").unwrap();
        assert_eq!(
            store.get(&added.id).unwrap().last_error.as_deref(),
            Some("更新失败")
        );

        // The error of the last update is taken off when a new update starts,
        // so the card does not keep saying what happened last time.
        store.clear_error(&added.id).unwrap();
        assert!(store.get(&added.id).unwrap().last_error.is_none());

        let file_path = store.files_dir.join(&added.file_name);
        store.remove(&added.id).unwrap();
        assert!(store.list().unwrap().is_empty());
        assert!(!file_path.exists());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn the_nodes_of_a_subscription_are_stored_when_it_is_added() {
        let (store, root) = temporary_store();
        let added = store
            .add(
                "https://example.com/nodes.yaml",
                "ua",
                &payload(
                    Some("节点"),
                    "proxies:\n  - name: 01\n    type: vless\n    server: a.example.com\n",
                ),
            )
            .unwrap();
        let listed = store.list().unwrap();
        assert_eq!(listed[0].node_count, 1);
        let nodes = store.list_nodes(std::slice::from_ref(&added.id)).unwrap();
        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0].name, "01");
        assert_eq!(nodes[0].kind, "vless");
        assert_eq!(nodes[0].server, "a.example.com");
        assert_eq!(nodes[0].id, node_id(&added.id, "01"));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn an_update_refreshes_the_nodes_and_removes_the_ones_that_are_gone() {
        let (store, root) = temporary_store();
        let added = store
            .add(
                "https://example.com/nodes.yaml",
                "ua",
                &payload(
                    Some("节点"),
                    "proxies:\n  - name: 01\n    type: vless\n    server: a.example.com\n  - name: 02\n    type: ss\n",
                ),
            )
            .unwrap();
        store
            .mark_updated(
                &added.id,
                &payload(
                    Some("节点"),
                    "proxies:\n  - name: 01\n    type: vless\n    server: b.example.com\n  - name: 03\n    type: trojan\n",
                ),
            )
            .unwrap();
        let nodes = store.list_nodes(std::slice::from_ref(&added.id)).unwrap();
        assert_eq!(nodes.len(), 2);
        let kept = nodes.iter().find(|node| node.name == "01").unwrap();
        assert_eq!(
            kept.server, "b.example.com",
            "the connection information of a node that is still there is updated"
        );
        assert!(
            nodes.iter().all(|node| node.name != "02"),
            "the node the subscription no longer has is deleted"
        );
        assert!(nodes.iter().any(|node| node.name == "03"));
        assert_eq!(store.list().unwrap()[0].node_count, 2);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn the_nodes_of_a_removed_subscription_go_with_it() {
        let (store, root) = temporary_store();
        let added = store
            .add(
                "https://example.com/nodes.yaml",
                "ua",
                &payload(Some("节点"), "proxies:\n  - name: 01\n    type: ss\n"),
            )
            .unwrap();
        store.remove(&added.id).unwrap();
        assert!(store.list_nodes(&[added.id]).unwrap().is_empty());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn groups_are_stored_with_their_nodes() {
        let (store, root) = temporary_store();
        let group = GroupRow {
            icon: String::new(),
            id: "g1".to_string(),
            name: "香港".to_string(),
            combinator: "any".to_string(),
            conditions: "[]".to_string(),
            // The nodes the user picked by hand are kept ✓.
            nodes: "[\"香港 01\"]".to_string(),
            enabled: true,
            position: 3,
            kind: "url-test".to_string(),
            params: "{}".to_string(),
        };
        store.save_group(&group).unwrap();
        let groups = store.list_groups().unwrap();
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].name, "香港");
        assert_eq!(groups[0].combinator, "any");
        assert_eq!(groups[0].position, 3);
        assert!(groups[0].enabled);
        assert_eq!(groups[0].kind, "url-test");
        assert_eq!(groups[0].nodes, "[\"香港 01\"]");

        store
            .sync_group_members("g1", &["sub/01".to_string(), "sub/02".to_string()])
            .unwrap();
        store
            .sync_group_members("g1", &["sub/01".to_string()])
            .unwrap();
        let members: Vec<String> = store
            .connect()
            .unwrap()
            .prepare("SELECT node_id FROM node_group_members WHERE group_id = 'g1'")
            .unwrap()
            .query_map([], |row| row.get::<_, String>(0))
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        assert_eq!(members, ["sub/01"]);

        store.delete_group("g1").unwrap();
        assert!(store.list_groups().unwrap().is_empty());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn the_nodes_of_several_subscriptions_are_read_at_once() {
        let (store, root) = temporary_store();
        let first = store
            .add(
                "https://example.com/a.yaml",
                "ua",
                &payload(Some("a"), "proxies:\n  - name: 01\n    type: ss\n"),
            )
            .unwrap();
        let second = store
            .add(
                "https://example.com/b.yaml",
                "ua",
                &payload(Some("b"), "proxies:\n  - name: 02\n    type: ss\n"),
            )
            .unwrap();
        let nodes = store
            .list_nodes(&[first.id.clone(), second.id.clone()])
            .unwrap();
        assert_eq!(nodes.len(), 2);
        assert_eq!(nodes[0].name, "01");
        assert_eq!(nodes[1].name, "02");
        let only_first = store.list_nodes(std::slice::from_ref(&first.id)).unwrap();
        assert_eq!(only_first.len(), 1);
        assert_eq!(only_first[0].name, "01");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn a_policy_group_and_its_members_survive_the_round_trip() {
        use crate::features::policy_groups::{PolicyGroup, PolicyMember};

        let (store, root) = temporary_store();
        let group = PolicyGroup {
            icon: None,
            default_selected: None,
            id: "p1".to_string(),
            name: "我的策略".to_string(),
            kind: crate::features::node_groups::GroupKind::UrlTest,
            params: crate::features::node_groups::GroupParams::default(),
            members: vec![
                PolicyMember::Group {
                    id: "g1".to_string(),
                },
                PolicyMember::Node {
                    id: "sub/01".to_string(),
                },
            ],
            enabled: true,
            position: 2,
        };
        crate::features::policy_groups::store::save(&store, &group).unwrap();

        let groups = crate::features::policy_groups::store::load(&store).unwrap();
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0], group, "the group and its members survive");

        // The members keep the order the user arranged them in.
        assert_eq!(
            groups[0].members,
            vec![
                PolicyMember::Group {
                    id: "g1".to_string()
                },
                PolicyMember::Node {
                    id: "sub/01".to_string()
                },
            ]
        );

        // A removed group takes its members with it.
        crate::features::policy_groups::store::delete(&store, "p1").unwrap();
        assert!(crate::features::policy_groups::store::load(&store)
            .unwrap()
            .is_empty());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn a_routing_rule_survives_the_round_trip() {
        use crate::features::routing_rules::{RoutingRule, RuleKind};

        let (store, root) = temporary_store();
        let rule = RoutingRule {
            no_resolve: false,
            src: false,
            rule_set: None,
            id: "r1".to_string(),
            kind: RuleKind::DomainSuffix,
            value: "google.com".to_string(),
            target: "p1".to_string(),
            enabled: false,
            position: 3,
        };
        crate::features::routing_rules::store::save(&store, &rule).unwrap();

        let rules = crate::features::routing_rules::store::load(&store).unwrap();
        assert_eq!(rules.len(), 1);
        assert_eq!(rules[0], rule, "the rule survives");
        assert_eq!(rules[0].position, 3);
        assert!(!rules[0].enabled);

        // The rules keep the order they are tried in.
        let second = RoutingRule {
            no_resolve: false,
            src: false,
            rule_set: None,
            id: "r2".to_string(),
            kind: RuleKind::Match,
            value: String::new(),
            target: "DIRECT".to_string(),
            enabled: true,
            position: 0,
        };
        crate::features::routing_rules::store::save(&store, &second).unwrap();
        let rules = crate::features::routing_rules::store::load(&store).unwrap();
        assert_eq!(
            rules
                .iter()
                .map(|rule| rule.id.as_str())
                .collect::<Vec<_>>(),
            ["r2", "r1"]
        );

        crate::features::routing_rules::store::delete(&store, "r1").unwrap();
        assert_eq!(
            crate::features::routing_rules::store::load(&store)
                .unwrap()
                .len(),
            1
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn the_measured_delays_are_stored_and_read_back() {
        let (store, root) = temporary_store();
        store
            .save_node_delays(&[
                NodeDelay {
                    node_id: "sub/01".to_string(),
                    delay: Some(120),
                    via: "经 mihomo 测速".to_string(),
                    tested_at: 100,
                },
                NodeDelay {
                    node_id: "sub/02".to_string(),
                    delay: None,
                    via: "节点不可达".to_string(),
                    tested_at: 101,
                },
            ])
            .unwrap();
        let delays = store.list_node_delays().unwrap();
        assert_eq!(delays.len(), 2);
        let first = delays.iter().find(|d| d.node_id == "sub/01").unwrap();
        assert_eq!(first.delay, Some(120));
        assert_eq!(first.via, "经 mihomo 测速");
        assert_eq!(first.tested_at, 100);
        let second = delays.iter().find(|d| d.node_id == "sub/02").unwrap();
        assert_eq!(
            second.delay, None,
            "a node that could not be reached has no delay"
        );

        // A new measurement replaces the old one.
        store
            .save_node_delays(&[NodeDelay {
                node_id: "sub/01".to_string(),
                delay: Some(80),
                via: "经 mihomo 测速".to_string(),
                tested_at: 200,
            }])
            .unwrap();
        let delays = store.list_node_delays().unwrap();
        assert_eq!(delays.len(), 2);
        let first = delays.iter().find(|d| d.node_id == "sub/01").unwrap();
        assert_eq!(first.delay, Some(80));
        assert_eq!(first.tested_at, 200);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn a_profile_is_turned_into_stored_nodes() {
        let yaml =
            "proxies:\n  - name: 01\n    type: vless\n    server: a.example.com\n    port: 443\n";
        let nodes = nodes_from_profile("sub", yaml);
        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0].subscription_id, "sub");
        assert_eq!(nodes[0].port, Some(443));
    }
}
