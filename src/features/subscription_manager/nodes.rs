//! The node catalog: the nodes of the subscriptions and how they are stored.
//!
//! Nodes live in the application's SQLite database. A subscription update
//! rewrites the nodes of that subscription: the connection information of the
//! nodes that are still there is updated, new nodes are inserted and the nodes
//! that disappeared are deleted.
//!
//! Rendering lives in `pages/nodes.rs` and `pages/policy_groups/exits.rs`.

use std::collections::HashMap;
use std::time::Duration;

use serde_yaml::Value;

use crate::features::node_latency::Latency;

/// A node as stored in the database.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NodeRecord {
    /// The node's identifier: the subscription and the node name.
    pub id: String,
    /// The subscription the node belongs to.
    pub subscription_id: String,
    /// The node name as written in the subscription.
    pub name: String,
    /// Protocol type, e.g. `vless`, `ss`.
    pub kind: String,
    /// Server host, when the node declares one.
    pub server: String,
    /// Server port, when the node declares one.
    pub port: Option<u16>,
    /// The order of the node inside its subscription.
    pub position: i64,
    /// The node's connection information: the proxy definition as JSON.
    pub config: String,
}

/// The identifier of a node: the subscription it belongs to and its name.
///
/// The name is the one in the subscription, so renaming a node in the
/// subscription replaces the node instead of adding a second one.
pub fn node_id(subscription_id: &str, name: &str) -> String {
    format!("{subscription_id}/{name}")
}

/// Parses the nodes of a subscription's YAML.
///
/// A malformed document or a node without a name is skipped, so one bad entry
/// does not hide the rest of the subscription.
pub fn nodes_from_profile(subscription_id: &str, yaml: &str) -> Vec<NodeRecord> {
    let Ok(document) = serde_yaml::from_str::<Value>(yaml) else {
        return Vec::new();
    };
    let Some(proxies) = document.get("proxies").and_then(Value::as_sequence) else {
        return Vec::new();
    };
    proxies
        .iter()
        .enumerate()
        .filter_map(|(position, proxy)| {
            let name = proxy.get("name")?.as_str()?.to_string();
            let config = serde_json::to_string(proxy).ok()?;
            Some(NodeRecord {
                id: node_id(subscription_id, &name),
                subscription_id: subscription_id.to_string(),
                name,
                kind: text(proxy, "type"),
                server: text(proxy, "server"),
                port: proxy
                    .get("port")
                    .and_then(|value| value.as_u64())
                    .and_then(|port| u16::try_from(port).ok()),
                position: position as i64,
                config,
            })
        })
        .collect()
}

/// The connection information of a stored node, as a YAML value.
pub fn config_value(config: &str) -> Option<Value> {
    serde_json::from_str::<Value>(config).ok()
}

/// The proxy definition of a stored node, with its name replaced.
///
/// The runtime configuration needs the node's own definition; the name is set
/// by the caller because the runtime name carries the subscription prefix.
pub fn proxy_value(config: &str, runtime_name: &str) -> Option<Value> {
    let mut value = config_value(config)?;
    if let Some(mapping) = value.as_mapping_mut() {
        mapping.insert(Value::from("name"), Value::from(runtime_name));
    }
    Some(value)
}

fn text(proxy: &Value, key: &str) -> String {
    proxy
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

/// One node shown in the node list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NodeEntry {
    /// The node's identifier in the database.
    pub id: String,
    /// Subscription name the node belongs to.
    pub subscription: String,
    /// Node name as written in the subscription.
    pub node: String,
    /// Name the node has in the running core: the subscription's prefix plus `node`.
    /// The speed test addresses the node by this name.
    pub runtime_name: String,
    /// Protocol type, e.g. `vless`, `ss`.
    pub kind: String,
    /// Server host, when the node declares one.
    pub server: String,
    /// Server port, when the node declares one.
    pub port: Option<u16>,
}

impl NodeEntry {
    /// The page's view of a stored node.
    pub fn from_record(record: &NodeRecord, subscription: &str, prefix: &str) -> Self {
        Self {
            id: record.id.clone(),
            subscription: subscription.to_string(),
            node: record.name.clone(),
            runtime_name: format!("{prefix}{}", record.name),
            kind: record.kind.clone(),
            server: record.server.clone(),
            port: record.port,
        }
    }
}

/// What the core says a node can carry besides the traffic itself.
///
/// These are facts about the running core, so they are empty when the core is
/// not running.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NodeCaps {
    /// The node can carry UDP traffic.
    pub udp: bool,
    /// The node can carry UDP over TCP traffic.
    pub uot: bool,
    /// The node can carry XUDP traffic.
    pub xudp: bool,
    /// The node can use TCP Fast Open.
    pub tfo: bool,
    /// The node can carry MPTCP traffic.
    pub mptcp: bool,
    /// The node can carry SMUX traffic.
    pub smux: bool,
    /// The core considers the node alive.
    pub alive: bool,
}

/// The protocol name as the core writes it.
///
/// The subscription writes the type in lower case (`vless`), the core reports
/// it as `Vless`. Both are shown the same way. A type the app does not know is
/// shown as the core wrote it.
pub fn protocol_label(kind: &str) -> String {
    match kind.trim().to_lowercase().as_str() {
        "ss" | "shadowsocks" => "Shadowsocks".to_string(),
        "ssr" | "shadowsocksr" => "ShadowsocksR".to_string(),
        "vmess" => "Vmess".to_string(),
        "vless" => "Vless".to_string(),
        "trojan" => "Trojan".to_string(),
        "snell" => "Snell".to_string(),
        "socks5" => "Socks5".to_string(),
        "http" => "Http".to_string(),
        "hysteria" => "Hysteria".to_string(),
        "hysteria2" => "Hysteria2".to_string(),
        "tuic" => "Tuic".to_string(),
        "wireguard" => "WireGuard".to_string(),
        "anytls" => "AnyTLS".to_string(),
        "ssh" => "SSH".to_string(),
        "direct" => "Direct".to_string(),
        "reject" => "Reject".to_string(),
        other => other.to_string(),
    }
}

/// What every node the core knows can carry, by the name the core knows it by.
///
/// The core reports the capabilities of every proxy it knows in `/proxies` ✓,
/// so the table is built from that answer ✓.
pub fn caps_by_runtime_name(
    proxies: &[crate::features::mihomo_controller::CoreProxy],
) -> HashMap<String, NodeCaps> {
    proxies
        .iter()
        .map(|proxy| {
            (
                proxy.name.clone(),
                NodeCaps {
                    udp: proxy.udp,
                    uot: proxy.uot,
                    xudp: proxy.xudp,
                    tfo: proxy.tfo,
                    mptcp: proxy.mptcp,
                    smux: proxy.smux,
                    alive: proxy.alive,
                },
            )
        })
        .collect()
}

/// The nodes of the enabled subscriptions, read from the database.
///
/// `records` holds the stored nodes, `names` the name of the subscription each
/// one belongs to and `prefixes` the prefix of that subscription.
pub fn entries_from_records(
    records: &[NodeRecord],
    names: &HashMap<String, String>,
    prefixes: &HashMap<String, String>,
) -> Vec<NodeEntry> {
    records
        .iter()
        .filter_map(|record| {
            let subscription = names.get(&record.subscription_id)?;
            let prefix = prefixes
                .get(&record.subscription_id)
                .map(String::as_str)
                .unwrap_or("");
            Some(NodeEntry::from_record(record, subscription, prefix))
        })
        .collect()
}

/// The state of the node page's list.
///
/// Nodes come from the database. The core answers which of them it knows and
/// how fast they are.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum NodeSource {
    /// Not requested yet.
    #[default]
    Idle,
    /// A request to the core is in progress.
    Loading,
    /// The core is not running. The nodes and their last measured delays are
    /// still shown, they just are not live.
    NotRunning { nodes: Vec<NodeEntry> },
    /// The core could not be asked; the message says why.
    Failed(String),
    /// The core answered. `missing` counts nodes the core does not have.
    Ready {
        nodes: Vec<NodeEntry>,
        missing: usize,
    },
}

impl NodeSource {
    /// The nodes to show, or none when the list is not ready.
    pub fn nodes(&self) -> &[NodeEntry] {
        match self {
            Self::Ready { nodes, .. } | Self::NotRunning { nodes } => nodes,
            _ => &[],
        }
    }

    /// Whether the core is not running, so the delays are the last measured ones.
    pub fn core_is_down(&self) -> bool {
        matches!(self, Self::NotRunning { .. })
    }
}

/// A node as shown on the node page: the core's live entry, matched to the
/// subscription it came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoreNode {
    /// The node as the database knows it.
    pub entry: NodeEntry,
    /// Protocol type reported by the core, e.g. `Vless`.
    pub kind: String,
    /// Latest delay the core has recorded for this node, if any.
    pub last_delay: Option<u64>,
}

/// The nodes that the running core also knows, in subscription order.
///
/// Only nodes the core holds are kept, so groups, built-in entries (`DIRECT`,
/// `REJECT`, `GLOBAL`) and the user's own proxies never appear. The second
/// value counts nodes the core does not have, which means the runtime config
/// is out of date.
pub fn match_core_nodes(
    subscription_nodes: &[NodeEntry],
    providers: &[crate::features::mihomo_controller::CoreProvider],
) -> (Vec<CoreNode>, usize) {
    let groups: HashMap<&str, &crate::features::mihomo_controller::CoreProvider> = providers
        .iter()
        .map(|provider| (provider.name.as_str(), provider))
        .collect();
    let mut matched = Vec::new();
    let mut missing = 0;
    for node in subscription_nodes {
        let Some(provider) = groups.get(node.subscription.as_str()) else {
            missing += 1;
            continue;
        };
        let Some(proxy) = provider
            .proxies
            .iter()
            .find(|proxy| proxy.name == node.runtime_name)
        else {
            missing += 1;
            continue;
        };
        matched.push(CoreNode {
            entry: node.clone(),
            kind: proxy.kind.clone(),
            last_delay: proxy.delay,
        });
    }
    (matched, missing)
}

/// The subscriptions whose proxy provider the running core does not have.
///
/// A provider is missing when the runtime config changed and the core was not
/// restarted, so the nodes of that subscription cannot be listed or tested.
pub fn missing_providers(
    subscription_nodes: &[NodeEntry],
    providers: &[crate::features::mihomo_controller::CoreProvider],
) -> Vec<String> {
    let known: std::collections::HashSet<&str> = providers
        .iter()
        .map(|provider| provider.name.as_str())
        .collect();
    let mut missing = Vec::new();
    for node in subscription_nodes {
        if known.contains(node.subscription.as_str()) {
            continue;
        }
        if !missing.contains(&node.subscription) {
            missing.push(node.subscription.clone());
        }
    }
    missing
}

/// The measured delays of the nodes, keyed by the name the pages show.
///
/// The database knows the nodes by their own id; the pages show them by the
/// runtime name, which carries the subscription prefix.
pub fn delays_by_runtime_name(
    delays: &[super::store::NodeDelay],
    entries: &[NodeEntry],
) -> HashMap<String, Latency> {
    let names: HashMap<&str, &str> = entries
        .iter()
        .map(|entry| (entry.id.as_str(), entry.runtime_name.as_str()))
        .collect();
    let mut measured = HashMap::new();
    for delay in delays {
        let Some(runtime_name) = names.get(delay.node_id.as_str()) else {
            continue;
        };
        let latency = match delay.delay {
            Some(value) => Latency::Measured {
                rtt: Duration::from_millis(value),
                via: delay.via.clone(),
            },
            None => Latency::Failed(delay.via.clone()),
        };
        measured.insert(runtime_name.to_string(), latency);
    }
    measured
}

/// Order of nodes within a tab.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NodeSort {
    /// Names A to Z, digits compared by value.
    #[default]
    NameAscending,
    /// Names Z to A, digits compared by value.
    NameDescending,
    /// Fastest measured round trip first; untested and failed nodes last.
    LatencyAscending,
    /// Slowest measured round trip first; untested and failed nodes last.
    LatencyDescending,
}

impl NodeSort {
    /// The key the sort is stored under in the program configuration.
    pub fn key(&self) -> &'static str {
        match self {
            NodeSort::NameAscending => "name-ascending",
            NodeSort::NameDescending => "name-descending",
            NodeSort::LatencyAscending => "latency-ascending",
            NodeSort::LatencyDescending => "latency-descending",
        }
    }

    /// The sort of the given key.
    ///
    /// A key that is not known gives the default sort: the program
    /// configuration can be edited by hand, and an unknown word in it must not
    /// keep the program from starting.
    pub fn from_key(key: &str) -> Self {
        match key {
            "name-descending" => NodeSort::NameDescending,
            "latency-ascending" => NodeSort::LatencyAscending,
            "latency-descending" => NodeSort::LatencyDescending,
            _ => NodeSort::NameAscending,
        }
    }
}

/// Compares two names with numbers read as values, so `香港 2` < `香港 10`.
///
/// Each name is split into runs of digits and runs of other characters. Two digit
/// runs compare by numeric value, so leading zeros do not change the order. Other
/// runs compare by character. Names that are equal in value fall back to plain
/// string order, so the result is always a total, repeatable order.
pub fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let mut left = runs(a);
    let mut right = runs(b);
    loop {
        match (left.next(), right.next()) {
            (None, None) => return a.cmp(b),
            (None, Some(_)) => return std::cmp::Ordering::Less,
            (Some(_), None) => return std::cmp::Ordering::Greater,
            (Some(x), Some(y)) => {
                let order = compare_run(x, y);
                if order != std::cmp::Ordering::Equal {
                    return order;
                }
            }
        }
    }
}

fn runs(text: &str) -> impl Iterator<Item = &str> {
    let mut rest = text;
    std::iter::from_fn(move || {
        let first = rest.chars().next()?;
        let digit = first.is_ascii_digit();
        let end = rest
            .char_indices()
            .find(|(_, c)| c.is_ascii_digit() != digit)
            .map_or(rest.len(), |(index, _)| index);
        let (run, tail) = rest.split_at(end);
        rest = tail;
        Some(run)
    })
}

fn compare_run(a: &str, b: &str) -> std::cmp::Ordering {
    let a_digits = a.starts_with(|c: char| c.is_ascii_digit());
    let b_digits = b.starts_with(|c: char| c.is_ascii_digit());
    if a_digits && b_digits {
        let a_trimmed = a.trim_start_matches('0');
        let b_trimmed = b.trim_start_matches('0');
        return a_trimmed
            .len()
            .cmp(&b_trimmed.len())
            .then_with(|| a_trimmed.cmp(b_trimmed));
    }
    a.cmp(b)
}

/// Returns the subscriptions that have at least one node, in first-seen order,
/// so the tabs follow the same order as the nodes.
pub fn source_subscriptions(nodes: &[NodeEntry]) -> Vec<String> {
    let mut sources = Vec::new();
    for node in nodes {
        if !sources.contains(&node.subscription) {
            sources.push(node.subscription.clone());
        }
    }
    sources
}

/// The nodes shown for one tab. `None` selects every node.
///
/// `latency` gives the measured round trip of each node by display name. Nodes
/// without a measurement sort after measured ones, in name order.
pub fn nodes_for_tab(
    nodes: &[NodeEntry],
    source: Option<&str>,
    sort: NodeSort,
    latency: &HashMap<String, Latency>,
) -> Vec<NodeEntry> {
    let mut selected: Vec<NodeEntry> = nodes
        .iter()
        .filter(|node| source.is_none_or(|source| node.subscription == source))
        .cloned()
        .collect();
    selected.sort_by(|a, b| match sort {
        NodeSort::NameAscending => natural_cmp(&a.node, &b.node),
        NodeSort::NameDescending => natural_cmp(&a.node, &b.node).reverse(),
        NodeSort::LatencyAscending | NodeSort::LatencyDescending => {
            let rtt = |node: &NodeEntry| match latency.get(&node.runtime_name) {
                Some(Latency::Measured { rtt, .. }) => Some(*rtt),
                _ => None,
            };
            let order = match (rtt(a), rtt(b)) {
                (Some(x), Some(y)) => x.cmp(&y).then_with(|| natural_cmp(&a.node, &b.node)),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => natural_cmp(&a.node, &b.node),
            };
            if sort == NodeSort::LatencyDescending {
                order.reverse()
            } else {
                order
            }
        }
    });
    selected
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn entry(subscription: &str, node: &str) -> NodeEntry {
        NodeEntry {
            id: format!("{subscription}/{node}"),
            subscription: subscription.to_string(),
            node: node.to_string(),
            runtime_name: node.to_string(),
            kind: "ss".to_string(),
            server: String::new(),
            port: None,
        }
    }

    fn record(subscription_id: &str, name: &str) -> NodeRecord {
        NodeRecord {
            id: node_id(subscription_id, name),
            subscription_id: subscription_id.to_string(),
            name: name.to_string(),
            kind: "vless".to_string(),
            server: "node.example.com".to_string(),
            port: Some(443),
            position: 0,
            config: "{}".to_string(),
        }
    }

    #[test]
    fn tabs_follow_first_seen_subscription_order() {
        let nodes = [entry("B", "x"), entry("A", "y"), entry("B", "z")];
        assert_eq!(source_subscriptions(&nodes), ["B", "A"]);
    }

    #[test]
    fn every_sort_has_a_key_it_comes_back_from() {
        for sort in [
            NodeSort::NameAscending,
            NodeSort::NameDescending,
            NodeSort::LatencyAscending,
        ] {
            assert_eq!(NodeSort::from_key(sort.key()), sort);
        }
    }

    #[test]
    fn a_key_that_is_not_known_gives_the_default_sort() {
        assert_eq!(
            NodeSort::from_key("whatever-the-user-wrote"),
            NodeSort::NameAscending
        );
        assert_eq!(NodeSort::from_key(""), NodeSort::NameAscending);
    }

    fn names(nodes: &[NodeEntry], source: Option<&str>, sort: NodeSort) -> Vec<String> {
        nodes_for_tab(nodes, source, sort, &HashMap::new())
            .into_iter()
            .map(|n| n.node)
            .collect()
    }

    #[test]
    fn a_tab_shows_only_its_subscription() {
        let nodes = [entry("A", "1"), entry("B", "2"), entry("A", "3")];
        assert_eq!(names(&nodes, Some("A"), NodeSort::default()), ["1", "3"]);
    }

    #[test]
    fn all_tab_shows_every_node() {
        let nodes = [entry("A", "1"), entry("B", "2")];
        assert_eq!(names(&nodes, None, NodeSort::default()).len(), 2);
    }

    #[test]
    fn sorts_by_name_in_both_directions() {
        let nodes = [entry("A", "b"), entry("A", "a"), entry("A", "c")];
        assert_eq!(
            names(&nodes, Some("A"), NodeSort::NameAscending),
            ["a", "b", "c"]
        );
        assert_eq!(
            names(&nodes, Some("A"), NodeSort::NameDescending),
            ["c", "b", "a"]
        );
    }

    #[test]
    fn natural_sort_reads_numbers_by_value() {
        let nodes = [
            entry("A", "香港 10"),
            entry("A", "香港 2"),
            entry("A", "香港 1"),
        ];
        assert_eq!(
            names(&nodes, Some("A"), NodeSort::NameAscending),
            ["香港 1", "香港 2", "香港 10"]
        );
        assert_eq!(
            names(&nodes, Some("A"), NodeSort::NameDescending),
            ["香港 10", "香港 2", "香港 1"]
        );
    }

    #[test]
    fn natural_order_ignores_leading_zeros_and_keeps_a_total_order() {
        use std::cmp::Ordering;
        assert_eq!(natural_cmp("节点 2", "节点 10"), Ordering::Less);
        assert_eq!(natural_cmp("a9b", "a10b"), Ordering::Less);
        assert_eq!(
            natural_cmp("x 007", "x 7"),
            Ordering::Less,
            "equal value falls back to text"
        );
        assert_eq!(natural_cmp("x 7", "x 007"), Ordering::Greater);
        assert_eq!(natural_cmp("同名", "同名"), Ordering::Equal);
        assert_eq!(
            natural_cmp("香港", "香港 1"),
            Ordering::Less,
            "a prefix sorts first"
        );
        assert_eq!(
            natural_cmp("香港 1", "台湾 1"),
            Ordering::Greater,
            "text runs compare by character"
        );
    }

    #[test]
    fn the_measured_delays_are_mapped_to_the_names_the_pages_show() {
        let entries = vec![NodeEntry {
            id: "sub/01".to_string(),
            subscription: "白月光".to_string(),
            node: "01".to_string(),
            runtime_name: "HK 01".to_string(),
            kind: "vless".to_string(),
            server: String::new(),
            port: None,
        }];
        let delays = vec![
            super::super::store::NodeDelay {
                node_id: "sub/01".to_string(),
                delay: Some(120),
                via: "经 mihomo 测速".to_string(),
                tested_at: 10,
            },
            super::super::store::NodeDelay {
                node_id: "sub/gone".to_string(),
                delay: Some(80),
                via: "经 mihomo 测速".to_string(),
                tested_at: 10,
            },
        ];
        let measured = delays_by_runtime_name(&delays, &entries);
        assert_eq!(measured.len(), 1);
        match measured.get("HK 01") {
            Some(Latency::Measured { rtt, via }) => {
                assert_eq!(rtt.as_millis(), 120);
                assert_eq!(via, "经 mihomo 测速");
            }
            other => panic!("expected a measurement, got {other:?}"),
        }
    }

    #[test]
    fn latency_sort_puts_fastest_first_and_unmeasured_last() {
        let nodes = [
            entry("A", "slow"),
            entry("A", "none"),
            entry("A", "fast"),
            entry("A", "failed"),
        ];
        let mut latency = HashMap::new();
        latency.insert(
            "slow".to_string(),
            Latency::Measured {
                rtt: Duration::from_millis(400),
                via: String::new(),
            },
        );
        latency.insert(
            "fast".to_string(),
            Latency::Measured {
                rtt: Duration::from_millis(30),
                via: String::new(),
            },
        );
        latency.insert("failed".to_string(), Latency::Failed("超时".to_string()));
        let order: Vec<String> =
            nodes_for_tab(&nodes, Some("A"), NodeSort::LatencyAscending, &latency)
                .into_iter()
                .map(|n| n.node)
                .collect();
        assert_eq!(order, ["fast", "slow", "failed", "none"]);
    }

    fn provider(
        name: &str,
        proxies: &[(&str, &str, Option<u64>)],
    ) -> crate::features::mihomo_controller::CoreProvider {
        crate::features::mihomo_controller::CoreProvider {
            name: name.to_string(),
            proxies: proxies
                .iter()
                .map(
                    |(name, kind, delay)| crate::features::mihomo_controller::ProviderProxy {
                        name: name.to_string(),
                        kind: kind.to_string(),
                        delay: *delay,
                        alive: delay.is_some(),
                        udp: false,
                        xudp: false,
                    },
                )
                .collect(),
        }
    }

    #[test]
    fn a_protocol_is_shown_the_way_the_core_writes_it() {
        assert_eq!(protocol_label("vless"), "Vless");
        assert_eq!(protocol_label("Vless"), "Vless");
        assert_eq!(protocol_label("ss"), "Shadowsocks");
        assert_eq!(protocol_label("Shadowsocks"), "Shadowsocks");
        assert_eq!(protocol_label("hysteria2"), "Hysteria2");
    }

    #[test]
    fn an_unknown_protocol_is_shown_as_it_is_written() {
        assert_eq!(protocol_label("SomethingNew"), "somethingnew");
        assert_eq!(protocol_label("  "), "");
    }

    /// A proxy of the core, as the parser of `/proxies` builds it.
    fn core_proxy(name: &str) -> crate::features::mihomo_controller::CoreProxy {
        crate::features::mihomo_controller::CoreProxy {
            name: name.to_string(),
            kind: "Vless".to_string(),
            alive: true,
            ..Default::default()
        }
    }

    #[test]
    fn the_capabilities_of_every_node_are_read_by_name() {
        let mut first = core_proxy("a");
        first.udp = true;
        first.tfo = true;
        let mut second = core_proxy("b");
        second.xudp = true;
        second.alive = false;
        let caps = caps_by_runtime_name(&[first, second]);
        assert_eq!(
            caps.get("a"),
            Some(&NodeCaps {
                udp: true,
                uot: false,
                xudp: false,
                tfo: true,
                mptcp: false,
                smux: false,
                alive: true,
            })
        );
        assert_eq!(
            caps.get("b"),
            Some(&NodeCaps {
                udp: false,
                uot: false,
                xudp: true,
                tfo: false,
                mptcp: false,
                smux: false,
                alive: false,
            })
        );
    }

    #[test]
    fn core_nodes_are_matched_by_provider_and_keep_their_subscription() {
        let nodes = vec![NodeEntry {
            id: "sub/01".to_string(),
            subscription: "白月光".to_string(),
            node: "01".to_string(),
            runtime_name: "HK 01".to_string(),
            kind: "vless".to_string(),
            server: String::new(),
            port: None,
        }];
        let providers = [provider("白月光", &[("HK 01", "Vless", Some(90))])];
        let (matched, missing) = match_core_nodes(&nodes, &providers);
        assert_eq!(missing, 0);
        assert_eq!(matched.len(), 1);
        assert_eq!(matched[0].entry.subscription, "白月光");
        assert_eq!(matched[0].entry.node, "01");
        assert_eq!(matched[0].kind, "Vless");
        assert_eq!(matched[0].last_delay, Some(90));
    }

    #[test]
    fn groups_built_ins_and_own_proxies_never_appear() {
        let nodes = vec![entry("s", "a")];
        let providers = [
            provider("s", &[("a", "Shadowsocks", None)]),
            provider(
                "default",
                &[
                    ("Proxy", "Selector", None),
                    ("DIRECT", "Direct", None),
                    ("REJECT", "Reject", None),
                    ("GLOBAL", "Selector", None),
                    ("my own", "Vmess", None),
                ],
            ),
        ];
        let (matched, _) = match_core_nodes(&nodes, &providers);
        let names: Vec<&str> = matched
            .iter()
            .map(|node| node.entry.runtime_name.as_str())
            .collect();
        assert_eq!(names, ["a"]);
    }

    #[test]
    fn subscription_nodes_missing_from_the_core_are_counted() {
        let nodes = vec![entry("s", "a"), entry("s", "b")];
        let providers = [provider("s", &[("a", "Shadowsocks", None)])];
        let (matched, missing) = match_core_nodes(&nodes, &providers);
        assert_eq!(matched.len(), 1);
        assert_eq!(missing, 1, "b is in the subscription but not in the core");
    }

    #[test]
    fn nodes_of_a_provider_the_core_does_not_have_are_missing() {
        let nodes = vec![entry("s", "a")];
        let (matched, missing) = match_core_nodes(&nodes, &[provider("other", &[])]);
        assert!(matched.is_empty());
        assert_eq!(missing, 1);
        assert_eq!(missing_providers(&nodes, &[provider("other", &[])]), ["s"]);
    }

    #[test]
    fn a_prefix_change_without_regeneration_shows_as_missing() {
        // The subscription now says "HK 01" but the core still has the old "01".
        let nodes = vec![NodeEntry {
            id: "s/01".to_string(),
            subscription: "s".to_string(),
            node: "01".to_string(),
            runtime_name: "HK 01".to_string(),
            kind: "ss".to_string(),
            server: String::new(),
            port: None,
        }];
        let providers = [provider("s", &[("01", "Shadowsocks", None)])];
        let (matched, missing) = match_core_nodes(&nodes, &providers);
        assert!(matched.is_empty());
        assert_eq!(missing, 1);
    }

    #[test]
    fn a_profile_is_parsed_into_stored_nodes() {
        let yaml = "proxies:\n  - name: 香港 01\n    type: vless\n    server: a.example.com\n    port: 443\n    uuid: u\n";
        let records = nodes_from_profile("sub", yaml);
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].id, node_id("sub", "香港 01"));
        assert_eq!(records[0].subscription_id, "sub");
        assert_eq!(records[0].name, "香港 01");
        assert_eq!(records[0].kind, "vless");
        assert_eq!(records[0].server, "a.example.com");
        assert_eq!(records[0].port, Some(443));
        assert_eq!(records[0].position, 0);
        assert!(records[0].config.contains("uuid"));
    }

    #[test]
    fn a_node_without_a_name_is_skipped_and_the_rest_is_kept() {
        let yaml = "proxies:\n  - type: ss\n  - name: ok\n    type: ss\n";
        let records = nodes_from_profile("sub", yaml);
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].name, "ok");
        assert_eq!(records[0].position, 1);
    }

    #[test]
    fn an_empty_or_broken_profile_yields_no_nodes() {
        assert!(nodes_from_profile("sub", "proxies:\n").is_empty());
        assert!(nodes_from_profile("sub", "mode: rule\n").is_empty());
        assert!(nodes_from_profile("sub", "not: [valid").is_empty());
    }

    #[test]
    fn the_connection_information_survives_the_round_trip() {
        let yaml =
            "proxies:\n  - name: n\n    type: vless\n    server: a.example.com\n    tls: true\n";
        let records = nodes_from_profile("sub", yaml);
        let value = proxy_value(&records[0].config, "HK n").unwrap();
        assert_eq!(value["name"], Value::from("HK n"));
        assert_eq!(value["server"], Value::from("a.example.com"));
        assert_eq!(value["tls"], Value::from(true));
    }

    #[test]
    fn entries_use_the_subscription_prefix() {
        let names = HashMap::from([("sub".to_string(), "白月光".to_string())]);
        let prefixes = HashMap::from([("sub".to_string(), "HK ".to_string())]);
        let entries = entries_from_records(&[record("sub", "01")], &names, &prefixes);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].subscription, "白月光");
        assert_eq!(entries[0].node, "01");
        assert_eq!(entries[0].runtime_name, "HK 01");
        assert_eq!(entries[0].kind, "vless");
    }

    #[test]
    fn nodes_of_an_unknown_subscription_are_left_out() {
        let entries =
            entries_from_records(&[record("other", "01")], &HashMap::new(), &HashMap::new());
        assert!(entries.is_empty());
    }
}
