//! Exit groups: named sets of nodes chosen by conditions.
//!
//! The groups are the exit layer of the traffic: a routing rule picks a policy
//! group, and the policy group picks an exit group (or the built-in fallback).
//! An exit group has a name and a list of conditions. Each condition looks at
//! one node property (the name shown on the node page, the protocol, or the
//! subscription) and compares it with a value. The conditions combine either
//! with AND (every condition must hold) or with OR (at least one must hold).
//!
//! The groups are the application's own data: they live in the database
//! together with the nodes and never reach the mihomo configuration on their
//! own. They become proxy groups of the core, so the core can route through
//! them.

pub mod preset;
pub mod store;

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

use serde::{Deserialize, Serialize};

use crate::features::subscription_manager::nodes::NodeEntry;

static NEXT_ID: AtomicU64 = AtomicU64::new(0);

/// The identifier of the built-in exit group that catches every node.
///
/// The group is not stored: it is built when the runtime configuration is
/// written. The identifier is stable, so a routing rule or a policy group that
/// points at it keeps working.
pub const FALLBACK_EXIT_ID: &str = "builtin-fallback";

/// The name of the built-in exit group that catches every node.
pub const FALLBACK_EXIT_NAME: &str = "漏网之鱼";

/// The icon of the built-in group: a fish, for the group that catches the
/// traffic nothing else caught.
pub const FALLBACK_EXIT_ICON: &str =
    "https://raw.githubusercontent.com/lige47/QuanX-icon-rule/main/icon/05icon/yu(1).png";

/// The longest group name the page accepts.
pub const MAX_NAME_LENGTH: usize = 64;

/// How the conditions of a group combine.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Combinator {
    /// Every condition must hold (AND).
    #[default]
    All,
    /// At least one condition must hold (OR).
    Any,
}

impl Combinator {
    /// The label shown in the page.
    pub const fn label(self) -> &'static str {
        match self {
            Self::All => "全部满足",
            Self::Any => "任一满足",
        }
    }

    /// The short label used between two conditions.
    pub const fn short(self) -> &'static str {
        match self {
            Self::All => "且",
            Self::Any => "或",
        }
    }
}

/// The node property a condition looks at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConditionField {
    /// The name shown on the node page, including the subscription prefix.
    #[default]
    Name,
    /// The protocol, as the core reports it, e.g. `Vless`.
    Kind,
    /// The subscription the node belongs to.
    Subscription,
}

impl ConditionField {
    /// Every field, in the order the page offers them.
    pub const ALL: [Self; 3] = [Self::Name, Self::Kind, Self::Subscription];

    /// The label shown in the page.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Name => "节点名称",
            Self::Kind => "协议",
            Self::Subscription => "订阅",
        }
    }

    /// The operators that make sense for this field.
    ///
    /// A name can be searched by text, while a protocol or a subscription is an
    /// exact value the user picks.
    pub const fn operators(self) -> &'static [ConditionOperator] {
        match self {
            Self::Name => &[
                ConditionOperator::Contains,
                ConditionOperator::NotContains,
                ConditionOperator::Equals,
                ConditionOperator::NotEquals,
                ConditionOperator::StartsWith,
                ConditionOperator::EndsWith,
                ConditionOperator::Matches,
            ],
            Self::Kind | Self::Subscription => &[
                ConditionOperator::Equals,
                ConditionOperator::NotEquals,
                ConditionOperator::OneOf,
            ],
        }
    }

    /// Whether `operator` can be used with this field.
    pub fn supports(self, operator: ConditionOperator) -> bool {
        let operators = self.operators();
        let mut index = 0;
        while index < operators.len() {
            if operators[index] == operator {
                return true;
            }
            index += 1;
        }
        false
    }
}

/// How the value is compared with the node property.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConditionOperator {
    /// The property contains the value.
    #[default]
    Contains,
    /// The property does not contain the value.
    NotContains,
    /// The property equals the value.
    Equals,
    /// The property does not equal the value.
    NotEquals,
    /// The property starts with the value.
    StartsWith,
    /// The property ends with the value.
    EndsWith,
    /// The property equals one of the values, separated by commas.
    OneOf,
    /// The property matches the regular expression in the value.
    ///
    /// The expression is used as it is written ✓: the case is the
    /// expression's business ✓ (a `(?i)` at the front makes it indifferent
    /// ✓).
    Matches,
}

impl ConditionOperator {
    /// The label shown in the page.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Contains => "包含",
            Self::NotContains => "不包含",
            Self::Equals => "等于",
            Self::NotEquals => "不等于",
            Self::StartsWith => "开头是",
            Self::EndsWith => "结尾是",
            Self::OneOf => "属于其一",
            Self::Matches => "正则匹配",
        }
    }
}

/// One condition of a group.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Condition {
    #[serde(default)]
    pub field: ConditionField,
    #[serde(default)]
    pub operator: ConditionOperator,
    #[serde(default)]
    pub value: String,
}

impl Condition {
    /// A condition with the given field and an empty value.
    pub fn new(field: ConditionField) -> Self {
        Self {
            field,
            operator: field.operators()[0],
            value: String::new(),
        }
    }

    /// The values of a `属于其一` condition, trimmed and without empty entries.
    pub fn values(&self) -> Vec<String> {
        self.value
            .split(',')
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
            .collect()
    }
}

/// The strategy of a proxy group, as mihomo calls it.
///
/// See <https://wiki.metacubex.one/config/proxy-groups/>.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GroupKind {
    /// The user picks the node.
    #[default]
    Select,
    /// The group picks the node with the lowest delay.
    UrlTest,
    /// The group picks the first node that answers.
    Fallback,
    /// The group spreads the traffic over its nodes.
    LoadBalance,
}

impl GroupKind {
    /// Every strategy, in the order the page offers them.
    pub const ALL: [Self; 4] = [
        Self::Select,
        Self::UrlTest,
        Self::Fallback,
        Self::LoadBalance,
    ];

    /// The label shown in the page.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Select => "手动选择",
            Self::UrlTest => "自动选择",
            Self::Fallback => "自动回退",
            Self::LoadBalance => "负载均衡",
        }
    }

    /// The name mihomo knows the strategy by.
    pub const fn config_name(self) -> &'static str {
        match self {
            Self::Select => "select",
            Self::UrlTest => "url-test",
            Self::Fallback => "fallback",
            Self::LoadBalance => "load-balance",
        }
    }

    /// Whether the strategy needs a health check URL.
    pub const fn needs_url(self) -> bool {
        !matches!(self, Self::Select)
    }
}

/// How a load balancing group spreads the traffic.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LoadBalanceStrategy {
    /// The same target always goes to the same node.
    #[default]
    ConsistentHashing,
    /// The requests are spread over the nodes in turn.
    RoundRobin,
    /// The same source and target always go to the same node.
    StickySessions,
}

impl LoadBalanceStrategy {
    /// Every strategy, in the order the page offers them.
    pub const ALL: [Self; 3] = [
        Self::ConsistentHashing,
        Self::RoundRobin,
        Self::StickySessions,
    ];

    /// The label shown in the page.
    pub const fn label(self) -> &'static str {
        match self {
            Self::ConsistentHashing => "一致性哈希",
            Self::RoundRobin => "轮询",
            Self::StickySessions => "粘性会话",
        }
    }

    /// The name mihomo knows the strategy by.
    pub const fn config_name(self) -> &'static str {
        match self {
            Self::ConsistentHashing => "consistent-hashing",
            Self::RoundRobin => "round-robin",
            Self::StickySessions => "sticky-sessions",
        }
    }
}

/// The parameters of a proxy group.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroupParams {
    /// The URL the health check asks for.
    #[serde(default = "default_test_url")]
    pub url: String,
    /// The health check interval in seconds; `0` turns the periodic check off.
    #[serde(default = "default_interval")]
    pub interval: u64,
    /// The delay a node must beat before the group switches to another one.
    #[serde(default = "default_tolerance")]
    pub tolerance: u64,
    /// Whether the check waits until the group is used.
    #[serde(default = "default_true")]
    pub lazy: bool,
    /// How a load balancing group spreads the traffic.
    #[serde(default)]
    pub strategy: LoadBalanceStrategy,
}

fn default_test_url() -> String {
    "https://www.gstatic.com/generate_204".to_string()
}

fn default_interval() -> u64 {
    300
}

fn default_tolerance() -> u64 {
    50
}

fn default_true() -> bool {
    true
}

impl Default for GroupParams {
    fn default() -> Self {
        Self {
            url: default_test_url(),
            interval: default_interval(),
            tolerance: default_tolerance(),
            lazy: true,
            strategy: LoadBalanceStrategy::default(),
        }
    }
}

/// A named group of nodes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeGroup {
    /// A stable identifier, so renaming a group does not break editing.
    #[serde(default)]
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub combinator: Combinator,
    #[serde(default)]
    pub conditions: Vec<Condition>,
    /// A disabled group keeps its conditions but is not used.
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    /// The order the user arranged the groups in.
    #[serde(default)]
    pub position: i64,
    /// The strategy of the proxy group the core builds from this group.
    #[serde(default)]
    pub kind: GroupKind,
    /// The nodes the user picked by hand.
    ///
    /// When there are nodes here, the group holds them and not the nodes its
    /// conditions pick ✓, and the core gets a group of the kind `select` ✓.
    #[serde(default)]
    pub nodes: Vec<String>,
    /// The parameters of that proxy group.
    #[serde(default)]
    pub params: GroupParams,
    /// The address of the icon of the proxy group, if it has one.
    #[serde(default)]
    pub icon: Option<String>,
}

fn default_enabled() -> bool {
    true
}

impl NodeGroup {
    /// A new, empty group with a fresh identifier.
    pub fn new(name: String) -> Self {
        Self {
            icon: None,
            id: generate_id(),
            name,
            combinator: Combinator::default(),
            conditions: vec![Condition::new(ConditionField::Name)],
            enabled: true,
            position: 0,
            kind: GroupKind::default(),
            nodes: Vec::new(),
            params: GroupParams::default(),
        }
    }

    /// A one-line summary of the conditions, for the group card.
    pub fn summary(&self) -> String {
        if self.conditions.is_empty() {
            return "没有条件".to_string();
        }
        let parts: Vec<String> = self
            .conditions
            .iter()
            .map(|condition| {
                format!(
                    "{} {} {}",
                    condition.field.label(),
                    condition.operator.label(),
                    condition.value.trim()
                )
            })
            .collect();
        parts.join(&format!(" {} ", self.combinator.short()))
    }

    /// The row this group is stored as.
    pub fn to_row(&self) -> crate::features::subscription_manager::store::GroupRow {
        crate::features::subscription_manager::store::GroupRow {
            id: self.id.clone(),
            name: self.name.clone(),
            combinator: match self.combinator {
                Combinator::All => "all".to_string(),
                Combinator::Any => "any".to_string(),
            },
            conditions: serde_json::to_string(&self.conditions)
                .unwrap_or_else(|_| "[]".to_string()),
            enabled: self.enabled,
            position: self.position,
            kind: self.kind.config_name().to_string(),
            params: serde_json::to_string(&self.params).unwrap_or_else(|_| "{}".to_string()),
            icon: self.icon.clone().unwrap_or_default(),
            nodes: serde_json::to_string(&self.nodes).unwrap_or_else(|_| "[]".to_string()),
        }
    }

    /// The group a stored row describes.
    pub fn from_row(row: &crate::features::subscription_manager::store::GroupRow) -> Self {
        Self {
            id: row.id.clone(),
            name: row.name.clone(),
            combinator: match row.combinator.as_str() {
                "any" => Combinator::Any,
                _ => Combinator::All,
            },
            conditions: serde_json::from_str(&row.conditions).unwrap_or_default(),
            enabled: row.enabled,
            position: row.position,
            nodes: serde_json::from_str(&row.nodes).unwrap_or_default(),
            kind: GroupKind::ALL
                .into_iter()
                .find(|kind| kind.config_name() == row.kind)
                .unwrap_or_default(),
            params: serde_json::from_str(&row.params).unwrap_or_default(),
            icon: Some(row.icon.clone()).filter(|icon| !icon.is_empty()),
        }
    }
}

/// The node properties a condition can look at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NodeFacts<'a> {
    /// The name shown on the node page.
    pub name: &'a str,
    /// The protocol, as the core reports it.
    pub kind: &'a str,
    /// The subscription the node belongs to.
    pub subscription: &'a str,
}

impl<'a> From<&'a NodeEntry> for NodeFacts<'a> {
    fn from(node: &'a NodeEntry) -> Self {
        Self {
            name: node.runtime_name.as_str(),
            kind: node.kind.as_str(),
            subscription: node.subscription.as_str(),
        }
    }
}

/// Whether one condition holds for a node.
///
/// The comparison ignores case, so a group can be written with the protocol
/// name the user knows, e.g. `vless` for the core's `Vless`.
pub fn matches_condition(condition: &Condition, node: &NodeFacts) -> bool {
    let property = match condition.field {
        ConditionField::Name => node.name,
        ConditionField::Kind => node.kind,
        ConditionField::Subscription => node.subscription,
    };
    // The regular expression is used as it is written ✓: the case is the
    // expression's business ✓, so the text is not turned into lower case ✓.
    if condition.operator == ConditionOperator::Matches {
        return regex_matches(&condition.value, property);
    }
    let property = property.to_lowercase();
    let value = condition.value.trim().to_lowercase();
    match condition.operator {
        ConditionOperator::Contains => property.contains(&value),
        ConditionOperator::NotContains => !property.contains(&value),
        ConditionOperator::Equals => property == value,
        ConditionOperator::NotEquals => property != value,
        ConditionOperator::StartsWith => property.starts_with(&value),
        ConditionOperator::EndsWith => property.ends_with(&value),
        ConditionOperator::OneOf => condition
            .values()
            .iter()
            .any(|candidate| candidate.to_lowercase() == property),
        ConditionOperator::Matches => false,
    }
}

/// Whether the text matches the regular expression.
///
/// An expression that cannot be compiled ✓ matches nothing ✓, so a broken
/// expression never picks a node by accident ✓.
pub fn regex_matches(pattern: &str, text: &str) -> bool {
    let pattern = pattern.trim();
    if pattern.is_empty() {
        return false;
    }
    match compiled_regex(pattern) {
        Some(regex) => regex.is_match(text).unwrap_or(false),
        None => false,
    }
}

/// The compiled expression ✓, if it can be compiled ✓.
///
/// The expressions are compiled once ✓ and kept ✓, because every node is
/// compared with every condition ✓ (there are thousands of those ✓).
fn compiled_regex(pattern: &str) -> Option<fancy_regex::Regex> {
    let cache = regex_cache();
    let mut cache = cache.lock().ok()?;
    if let Some(regex) = cache.get(pattern) {
        return regex.clone();
    }
    let regex = fancy_regex::Regex::new(pattern).ok();
    // The cache is a help, not a memory: when it grows too much ✓ it is
    // emptied ✓ and the expressions are compiled again ✓.
    if cache.len() >= MAX_CACHED_REGEX {
        cache.clear();
    }
    cache.insert(pattern.to_string(), regex.clone());
    regex
}

/// The cache of the compiled expressions ✓.
fn regex_cache() -> &'static Mutex<HashMap<String, Option<fancy_regex::Regex>>> {
    static CACHE: OnceLock<Mutex<HashMap<String, Option<fancy_regex::Regex>>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// How many expressions the cache keeps ✓ before it is emptied ✓.
const MAX_CACHED_REGEX: usize = 256;

/// Whether the expression can be compiled ✓.
///
/// The reason it cannot ✓ is what the page says ✓, so the user knows what to
/// change ✓.
pub fn regex_problem(pattern: &str) -> Option<String> {
    let pattern = pattern.trim();
    if pattern.is_empty() {
        return Some("正则不能为空".to_string());
    }
    match fancy_regex::Regex::new(pattern) {
        Ok(_) => None,
        Err(error) => Some(format!("正则写错了：{error}")),
    }
}

/// Whether a node belongs to the group.
///
/// A group without conditions matches nothing, so an unfinished group never
/// swallows every node.
pub fn matches_group(group: &NodeGroup, node: &NodeFacts) -> bool {
    if group.conditions.is_empty() {
        return false;
    }
    match group.combinator {
        Combinator::All => group
            .conditions
            .iter()
            .all(|condition| matches_condition(condition, node)),
        Combinator::Any => group
            .conditions
            .iter()
            .any(|condition| matches_condition(condition, node)),
    }
}

/// The nodes of `nodes` that belong to the group.
pub fn matching_nodes<'a>(group: &NodeGroup, nodes: &'a [NodeEntry]) -> Vec<&'a NodeEntry> {
    // The nodes the user picked by hand are the members of the group ✓; the
    // conditions only pick the nodes when there are none ✓.
    if !group.nodes.is_empty() {
        return nodes
            .iter()
            .filter(|node| group.nodes.iter().any(|name| name == &node.runtime_name))
            .collect();
    }
    nodes
        .iter()
        .filter(|node| matches_group(group, &NodeFacts::from(*node)))
        .collect()
}

/// Checks a group before it is saved.
///
/// The messages are the ones the page shows; the first problem stops the
/// check, so the page can point at one thing at a time.
pub fn validate(group: &NodeGroup) -> Result<(), String> {
    let name = group.name.trim();
    if name.is_empty() {
        return Err("分组名称不能为空".to_string());
    }
    if name == FALLBACK_EXIT_NAME {
        return Err(format!(
            "「{FALLBACK_EXIT_NAME}」是内置分组，不能使用这个名字"
        ));
    }
    if name.chars().count() > MAX_NAME_LENGTH {
        return Err(format!("分组名称不能超过 {MAX_NAME_LENGTH} 个字符"));
    }
    if group.conditions.is_empty() {
        return Err("至少需要一个条件".to_string());
    }
    for (index, condition) in group.conditions.iter().enumerate() {
        let position = index + 1;
        if !condition.field.supports(condition.operator) {
            return Err(format!(
                "第 {position} 个条件的「{}」不支持「{}」",
                condition.field.label(),
                condition.operator.label()
            ));
        }
        if condition.value.trim().is_empty() {
            return Err(format!("第 {position} 个条件的值不能为空"));
        }
        if condition.operator == ConditionOperator::OneOf && condition.values().is_empty() {
            return Err(format!("第 {position} 个条件至少需要一个值"));
        }
        if condition.operator == ConditionOperator::Matches {
            if let Some(problem) = regex_problem(&condition.value) {
                return Err(format!("第 {position} 个条件的{problem}"));
            }
        }
    }
    Ok(())
}

/// A fresh identifier for a group.
pub fn generate_id() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos())
        .unwrap_or_default();
    let counter = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    format!("{:x}-{:x}", nanos, counter)
}

/// The page's state for the groups.
#[derive(Clone, Debug, Default)]
pub struct NodeGroupsState {
    /// The saved groups.
    pub groups: Vec<NodeGroup>,
    /// Why the groups could not be read, written or validated.
    pub error: Option<String>,
    /// What the last action did ✓.
    pub notice: Option<String>,
    /// The groups whose nodes are shown.
    pub expanded: Vec<String>,
    /// The group whose nodes are being tested, if any.
    pub testing: Option<String>,
    /// The node names of every group, by group id.
    pub members: HashMap<String, Vec<String>>,
    /// Where the dragged group would be dropped.
    pub drag_target: Option<usize>,
    /// Which group is being dragged ✓.
    ///
    /// The line that shows where it goes ✓ is drawn between the cards ✓, so
    /// the place of the dragged card matters ✓.
    pub drag_index: Option<usize>,
    /// The groups that are ticked for the batch action ✓ (adding them to
    /// policy groups ✓).
    pub selected: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(name: &str, kind: &str, subscription: &str) -> NodeEntry {
        NodeEntry {
            id: format!("{subscription}/{name}"),
            subscription: subscription.to_string(),
            node: name.to_string(),
            runtime_name: name.to_string(),
            kind: kind.to_string(),
            server: String::new(),
            port: None,
        }
    }

    fn condition(field: ConditionField, operator: ConditionOperator, value: &str) -> Condition {
        Condition {
            field,
            operator,
            value: value.to_string(),
        }
    }

    fn group(combinator: Combinator, conditions: Vec<Condition>) -> NodeGroup {
        NodeGroup {
            icon: None,
            id: "g".to_string(),
            name: "组".to_string(),
            combinator,
            conditions,
            enabled: true,
            position: 0,
            kind: GroupKind::default(),
            nodes: Vec::new(),
            params: GroupParams::default(),
        }
    }

    #[test]
    fn a_name_condition_finds_nodes_by_text() {
        let node = node("白月光 - 香港 01", "Vless", "白月光");
        let contains = condition(ConditionField::Name, ConditionOperator::Contains, "香港");
        assert!(matches_condition(&contains, &NodeFacts::from(&node)));
        let equals = condition(
            ConditionField::Name,
            ConditionOperator::Equals,
            "白月光 - 香港 01",
        );
        assert!(matches_condition(&equals, &NodeFacts::from(&node)));
        let starts = condition(
            ConditionField::Name,
            ConditionOperator::StartsWith,
            "白月光",
        );
        assert!(matches_condition(&starts, &NodeFacts::from(&node)));
        let ends = condition(ConditionField::Name, ConditionOperator::EndsWith, "01");
        assert!(matches_condition(&ends, &NodeFacts::from(&node)));
        let missing = condition(ConditionField::Name, ConditionOperator::Contains, "日本");
        assert!(!matches_condition(&missing, &NodeFacts::from(&node)));
    }

    #[test]
    fn the_protocol_is_compared_ignoring_case() {
        let node = node("节点", "Vless", "订阅");
        let equals = condition(ConditionField::Kind, ConditionOperator::Equals, "vless");
        assert!(matches_condition(&equals, &NodeFacts::from(&node)));
        let one_of = condition(
            ConditionField::Kind,
            ConditionOperator::OneOf,
            "ss, vless , trojan",
        );
        assert!(matches_condition(&one_of, &NodeFacts::from(&node)));
        let not_equals = condition(ConditionField::Kind, ConditionOperator::NotEquals, "vless");
        assert!(!matches_condition(&not_equals, &NodeFacts::from(&node)));
    }

    #[test]
    fn and_needs_every_condition_to_hold() {
        let node = node("白月光 - 香港 01", "Vless", "白月光");
        let matching = group(
            Combinator::All,
            vec![
                condition(ConditionField::Name, ConditionOperator::Contains, "香港"),
                condition(ConditionField::Kind, ConditionOperator::Equals, "vless"),
            ],
        );
        assert!(matches_group(&matching, &NodeFacts::from(&node)));
        let failing = group(
            Combinator::All,
            vec![
                condition(ConditionField::Name, ConditionOperator::Contains, "香港"),
                condition(ConditionField::Kind, ConditionOperator::Equals, "ss"),
            ],
        );
        assert!(!matches_group(&failing, &NodeFacts::from(&node)));
    }

    #[test]
    fn or_needs_one_condition_to_hold() {
        let node = node("白月光 - 香港 01", "Vless", "白月光");
        let matching = group(
            Combinator::Any,
            vec![
                condition(ConditionField::Name, ConditionOperator::Contains, "日本"),
                condition(ConditionField::Kind, ConditionOperator::Equals, "vless"),
            ],
        );
        assert!(matches_group(&matching, &NodeFacts::from(&node)));
    }

    #[test]
    fn a_group_without_conditions_matches_nothing() {
        let node = node("节点", "Vless", "订阅");
        assert!(!matches_group(
            &group(Combinator::All, vec![]),
            &NodeFacts::from(&node)
        ));
        assert!(!matches_group(
            &group(Combinator::Any, vec![]),
            &NodeFacts::from(&node)
        ));
    }

    #[test]
    fn matching_nodes_keeps_the_order_of_the_node_list() {
        let nodes = vec![
            node("香港 01", "Vless", "白月光"),
            node("日本 01", "Vless", "白月光"),
            node("香港 02", "Trojan", "白月光"),
        ];
        let group = group(
            Combinator::All,
            vec![condition(
                ConditionField::Name,
                ConditionOperator::Contains,
                "香港",
            )],
        );
        let matched = matching_nodes(&group, &nodes);
        let names: Vec<&str> = matched
            .iter()
            .map(|node| node.runtime_name.as_str())
            .collect();
        assert_eq!(names, ["香港 01", "香港 02"]);
    }

    #[test]
    fn validation_refuses_empty_names_and_values() {
        let mut group = group(
            Combinator::All,
            vec![condition(
                ConditionField::Name,
                ConditionOperator::Contains,
                "香港",
            )],
        );
        group.name = "  ".to_string();
        assert!(validate(&group).unwrap_err().contains("名称"));
        group.name = "组".to_string();
        group.conditions[0].value = "  ".to_string();
        assert!(validate(&group).unwrap_err().contains("值"));
        group.conditions[0].value = "香港".to_string();
        assert!(validate(&group).is_ok());
    }

    #[test]
    fn validation_needs_at_least_one_condition() {
        let group = group(Combinator::All, vec![]);
        assert!(validate(&group).unwrap_err().contains("条件"));
    }

    #[test]
    fn validation_refuses_an_operator_the_field_does_not_support() {
        let group = group(
            Combinator::All,
            vec![condition(
                ConditionField::Kind,
                ConditionOperator::Contains,
                "vless",
            )],
        );
        assert!(validate(&group).unwrap_err().contains("不支持"));
    }

    #[test]
    fn validation_refuses_a_long_name() {
        let mut group = group(
            Combinator::All,
            vec![condition(
                ConditionField::Name,
                ConditionOperator::Contains,
                "香港",
            )],
        );
        group.name = "组".repeat(MAX_NAME_LENGTH + 1);
        assert!(validate(&group).is_err());
    }

    #[test]
    fn one_of_needs_one_value() {
        let group = group(
            Combinator::All,
            vec![condition(
                ConditionField::Kind,
                ConditionOperator::OneOf,
                " , ",
            )],
        );
        assert!(validate(&group).unwrap_err().contains("值"));
    }

    #[test]
    fn the_summary_reads_as_a_sentence() {
        let group = group(
            Combinator::All,
            vec![
                condition(ConditionField::Name, ConditionOperator::Contains, "香港"),
                condition(ConditionField::Kind, ConditionOperator::OneOf, "vless"),
            ],
        );
        assert_eq!(group.summary(), "节点名称 包含 香港 且 协议 属于其一 vless");
    }

    #[test]
    fn a_new_group_starts_with_one_empty_condition() {
        let group = NodeGroup::new("组".to_string());
        assert_eq!(group.conditions.len(), 1);
        assert_eq!(group.conditions[0].field, ConditionField::Name);
        assert!(group.conditions[0].value.is_empty());
        assert!(!group.id.is_empty());
    }

    #[test]
    fn switching_a_field_moves_to_an_operator_it_supports() {
        let mut condition = Condition::new(ConditionField::Name);
        assert_eq!(condition.operator, ConditionOperator::Contains);
        condition.field = ConditionField::Kind;
        assert!(!condition.field.supports(condition.operator));
    }

    /// A condition that matches the name with a regular expression.
    fn regex_condition(pattern: &str) -> Condition {
        Condition {
            field: ConditionField::Name,
            operator: ConditionOperator::Matches,
            value: pattern.to_string(),
        }
    }

    #[test]
    fn a_regular_expression_picks_the_nodes_it_names() {
        let condition = regex_condition("(?i)(🇭🇰|香港)");
        let facts = NodeFacts {
            name: "香港 01",
            kind: "Vless",
            subscription: "sub",
        };
        assert!(matches_condition(&condition, &facts));
        let other = NodeFacts {
            name: "台湾 01",
            kind: "Vless",
            subscription: "sub",
        };
        assert!(!matches_condition(&condition, &other));
    }

    #[test]
    fn the_regular_expression_says_what_the_case_matters() {
        // Without `(?i)` the case matters ✓.
        let condition = regex_condition("HK");
        let facts = NodeFacts {
            name: "hk 01",
            kind: "Vless",
            subscription: "sub",
        };
        assert!(!matches_condition(&condition, &facts));
        let indifferent = regex_condition("(?i)HK");
        assert!(matches_condition(&indifferent, &facts));
    }

    #[test]
    fn a_regular_expression_can_look_ahead() {
        // The expression of the preset group for the AI nodes ✓.
        let condition = regex_condition("(?i)^(?!.*(🇭🇰|HK|香港|过期)).*(🇺🇸|US|美国|AI|ChatGPT).*$");
        let wanted = NodeFacts {
            name: "美国 AI 01",
            kind: "Vless",
            subscription: "sub",
        };
        assert!(matches_condition(&condition, &wanted));
        let unwanted = NodeFacts {
            name: "香港 AI 01",
            kind: "Vless",
            subscription: "sub",
        };
        assert!(!matches_condition(&condition, &unwanted));
    }

    #[test]
    fn a_broken_regular_expression_picks_nothing() {
        let condition = regex_condition("([unclosed");
        let facts = NodeFacts {
            name: "anything",
            kind: "Vless",
            subscription: "sub",
        };
        assert!(!matches_condition(&condition, &facts));
        assert!(regex_problem("([unclosed").is_some());
        assert!(regex_problem("(?i)香港").is_none());
    }

    #[test]
    fn a_broken_regular_expression_is_refused_before_the_group_is_saved() {
        let group = group(Combinator::All, vec![regex_condition("([unclosed")]);
        let error = validate(&group).unwrap_err();
        assert!(error.contains("第 1 个条件"), "{error}");
        assert!(error.contains("正则"), "{error}");
    }

    #[test]
    fn the_regular_expression_is_only_on_the_name() {
        assert!(ConditionField::Name.supports(ConditionOperator::Matches));
        assert!(!ConditionField::Kind.supports(ConditionOperator::Matches));
        assert!(!ConditionField::Subscription.supports(ConditionOperator::Matches));
    }
}
