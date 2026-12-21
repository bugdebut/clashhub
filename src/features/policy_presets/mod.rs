//! Saved configurations of the routing policy.
//!
//! A configuration is one file: the exit groups, the policy groups, the
//! routing rules and the geo settings they were written with. It is plain
//! YAML, so it can be read, edited and shared as text.
//!
//! Importing a configuration does not change anything: the file is kept in the
//! policy management list, and applying one is what replaces what is in the
//! database.

pub mod diff;
pub mod store;

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};

use crate::features::node_groups::{GroupKind, GroupParams, NodeGroup};
use crate::features::policy_groups::{PolicyGroup, PolicyMember};
use crate::features::routing_rules::{RoutingRule, RuleSet};
use crate::features::subscription_manager::nodes::NodeEntry;

/// The version of the file format this build writes.
///
/// It is written to every exported file. Whether a file can be imported is
/// decided by its structure (see `PolicyConfig::from_yaml`): a file whose
/// version differs is still read as long as every section has the shape this
/// build knows, and a file whose structure has changed is refused whatever
/// its version says. The version of an imported file is then kept as the
/// current one.
pub const FILE_VERSION: u32 = 1;

/// The geo settings a configuration depends on.
///
/// The rules can name geo sets (`GEOSITE`, `GEOIP`, `IP-ASN`), and how those
/// are read depends on the Mihomo configuration: where the geo files are
/// downloaded from, and whether the core reads them as databases or as text.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeoSettings {
    /// Whether the core reads the geo files as databases or as text.
    #[serde(rename = "geodata-mode", default)]
    pub geodata_mode: bool,
    /// The loader the core reads the geo files with.
    #[serde(rename = "geodata-loader", default)]
    pub geodata_loader: String,
    /// The matcher the core reads the `GEOSITE` rules with; empty is its own.
    #[serde(rename = "geosite-matcher", default)]
    pub geosite_matcher: String,
    /// Whether the core updates the geo files by itself.
    #[serde(rename = "geo-auto-update", default)]
    pub geo_auto_update: bool,
    /// How often the core updates the geo files, in hours.
    #[serde(rename = "geo-update-interval", default)]
    pub geo_update_interval: u64,
    /// Where the geo files are downloaded from, by the name of the file.
    #[serde(rename = "geox-url", default)]
    pub geox_url: BTreeMap<String, String>,
}

impl GeoSettings {
    /// How these settings differ from the current ones.
    ///
    /// The differences are the sentences the confirmation shows: a rule that
    /// names a geo set may not mean the same thing on another machine.
    pub fn differences(&self, current: &GeoSettings) -> Vec<GeoDifference> {
        let mut differences = Vec::new();
        if self.geodata_mode != current.geodata_mode {
            differences.push(GeoDifference {
                path: "geodata-mode".to_string(),
                label: "GEOIP 用 dat".to_string(),
                current: current.geodata_mode.to_string(),
                incoming: self.geodata_mode.to_string(),
            });
        }
        if self.geodata_loader != current.geodata_loader {
            differences.push(GeoDifference {
                path: "geodata-loader".to_string(),
                label: "GEO 文件加载模式".to_string(),
                current: text_of(&current.geodata_loader),
                incoming: text_of(&self.geodata_loader),
            });
        }
        if self.geosite_matcher != current.geosite_matcher {
            differences.push(GeoDifference {
                path: "geosite-matcher".to_string(),
                label: "geosite 匹配器".to_string(),
                current: text_of(&current.geosite_matcher),
                incoming: text_of(&self.geosite_matcher),
            });
        }
        if self.geo_auto_update != current.geo_auto_update {
            differences.push(GeoDifference {
                path: "geo-auto-update".to_string(),
                label: "自动更新 GEO".to_string(),
                current: current.geo_auto_update.to_string(),
                incoming: self.geo_auto_update.to_string(),
            });
        }
        if self.geo_update_interval != current.geo_update_interval {
            differences.push(GeoDifference {
                path: "geo-update-interval".to_string(),
                label: "GEO 更新间隔".to_string(),
                current: current.geo_update_interval.to_string(),
                incoming: self.geo_update_interval.to_string(),
            });
        }
        let mut names: Vec<&String> = self
            .geox_url
            .keys()
            .chain(current.geox_url.keys())
            .collect();
        names.sort();
        names.dedup();
        for name in names {
            let mine = self.geox_url.get(name);
            let theirs = current.geox_url.get(name);
            if mine == theirs {
                continue;
            }
            differences.push(GeoDifference {
                path: format!("geox-url.{name}"),
                label: format!("{name} 下载地址"),
                current: theirs.cloned().unwrap_or_else(|| "没有".to_string()),
                incoming: mine.cloned().unwrap_or_else(|| "没有".to_string()),
            });
        }
        differences
    }
}

/// The nameservers the program writes from the nodes.
///
/// The core asks these two while it looks up the address of a node's server ✓,
/// and the program fills them from the nodes that are here ✓: the names and the
/// addresses of the nodes are the user's own ✓, so they are never written to a
/// file ✓.
pub const NODE_NAMESERVERS: [&str; 2] =
    ["proxy-server-nameserver", "proxy-server-nameserver-policy"];

/// The DNS settings a configuration depends on.
///
/// The routing finds the address of a domain with DNS ✓, and the DNS of the
/// program is where the geo sets are read as names ✓: `nameserver-policy` names
/// `geosite:` sets ✓, `fallback-filter` names `geosite:` and `geoip:` ones ✓,
/// and `fake-ip-filter` names `geosite:` ones ✓. A file that carries the rules
/// but not the DNS that answers them routes differently on the machine it
/// arrives at ✓, so the whole `dns` section travels ✓ — except the two the
/// program writes from the nodes ✓.
///
/// The section is kept as it is, option for option ✓: the options the core
/// reads change with its version ✓, so a list of the ones this build knows
/// would leave out whatever the next version adds ✓.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DnsSettings {
    /// The options of the `dns` section of the mihomo configuration.
    values: serde_yaml::Mapping,
}

impl DnsSettings {
    /// The section with the nameservers of the nodes taken out.
    ///
    /// The two are the user's own ✓, so neither a file that is written out ✓
    /// nor a file that is read in ✓ carries them ✓.
    pub fn without_node_nameservers(&self) -> Self {
        let mut values = serde_yaml::Mapping::new();
        for (key, value) in &self.values {
            if key
                .as_str()
                .is_some_and(|key| NODE_NAMESERVERS.contains(&key))
            {
                continue;
            }
            values.insert(key.clone(), value.clone());
        }
        Self { values }
    }

    /// The section as it is kept in a file.
    pub fn capture(section: &serde_yaml::Mapping) -> Self {
        Self {
            values: section.clone(),
        }
        .without_node_nameservers()
    }

    /// Whether the section holds nothing.
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    /// The option of a name, when the section has it.
    pub fn get(&self, key: &str) -> Option<&serde_yaml::Value> {
        self.values.get(key)
    }

    /// The names of the options it holds, in the order of the file.
    pub fn names(&self) -> Vec<String> {
        self.values
            .keys()
            .filter_map(|key| key.as_str().map(str::to_string))
            .collect()
    }

    /// How its options differ from the current ones.
    ///
    /// One difference per option, by its name ✓: the user picks a side for the
    /// whole `nameserver-policy` ✓ and not for one of its entries ✓, because
    /// the entries mean each other ✓ — `fake-ip-filter` and its mode ✓ — and
    /// one without the other reads the opposite way ✓.
    pub fn differences(&self, current: &Self) -> Vec<DnsDifference> {
        // A configuration that says nothing about DNS has nothing to say ✓: an
        // old file ✓ and the built-in policy ✓ must not make every option of
        // the machine look different ✓.
        if self.is_empty() {
            return Vec::new();
        }
        let mut names = self.names();
        names.extend(current.names());
        names.sort();
        names.dedup();
        let mut differences = Vec::new();
        for name in names {
            // The option is written back by its path, which is `dns.<name>` ✓,
            // so a name that is empty or holds a dot has no path to write ✓.
            if name.is_empty() || name.contains('.') {
                continue;
            }
            // A file that does not have the option says nothing about it ✓:
            // a row that offers to take "the one of the file" would take the
            // option away ✓.
            let Some(mine) = self.get(&name) else {
                continue;
            };
            let theirs = current.get(&name);
            if theirs == Some(mine) {
                continue;
            }
            differences.push(DnsDifference {
                path: format!("dns.{name}"),
                label: dns_label(&name),
                current: option_text(theirs),
                incoming: option_text(Some(mine)),
                value: mine.clone(),
            });
        }
        differences
    }
}

/// One option of the DNS section that differs between two configurations.
#[derive(Clone, Debug, PartialEq)]
pub struct DnsDifference {
    /// The path of the option in the mihomo configuration.
    pub path: String,
    /// The name shown to the user.
    pub label: String,
    /// What the machine has now, as one line.
    pub current: String,
    /// What the file has, as one line.
    pub incoming: String,
    /// What the file has, as it is written back.
    pub value: serde_yaml::Value,
}

/// The name of an option of the DNS section, as the page shows it.
///
/// An option this build does not know is shown by its key ✓, so a newer file
/// still says what it would change ✓.
fn dns_label(name: &str) -> String {
    let label = match name {
        "enable" => "启用 DNS",
        "respect-rules" => "DNS 遵循分流规则",
        "enhanced-mode" => "DNS 模式（fake-ip 或 redir-host）",
        "fake-ip-range" => "fake-ip 网段",
        "fake-ip-range6" => "fake-ip 的 IPv6 网段",
        "fake-ip-filter-mode" => "fake-ip 名单是白名单还是黑名单",
        "fake-ip-filter" => "fake-ip 名单",
        "fake-ip-ttl" => "fake-ip 的 TTL",
        "nameserver" => "默认用的 DNS 服务器",
        "fallback" => "国外用的 DNS 服务器",
        "default-nameserver" => "解析 DNS 服务器地址用的 DNS",
        "direct-nameserver" => "直连查询用的 DNS 服务器",
        "direct-nameserver-follow-policy" => "直连查询也按分流规则走",
        "nameserver-policy" => "按域名或集合指定 DNS",
        "fallback-filter" => "哪些答案改用 fallback",
        "fallback-lazy-query" => "fallback 先问再补",
        "proxy-server-nameserver" => "解析节点地址用的 DNS",
        "proxy-server-nameserver-policy" => "按节点指定解析用的 DNS",
        "listen" => "DNS 监听地址",
        "listen-routing-mark" => "DNS 监听端口的路由标记",
        "ipv6" => "DNS 返回 IPv6",
        "ipv6-timeout" => "等 IPv6 答案的时间",
        "use-hosts" => "DNS 用 hosts",
        "use-system-hosts" => "DNS 用系统 hosts",
        "prefer-h3" => "优先用 H3",
        "cache-algorithm" => "缓存算法",
        "cache-max-size" => "缓存条数",
        _ => return name.to_string(),
    };
    label.to_string()
}

/// The text of one option of the DNS section, as one line.
fn option_text(value: Option<&serde_yaml::Value>) -> String {
    match value {
        None | Some(serde_yaml::Value::Null) => "没有".to_string(),
        Some(serde_yaml::Value::String(text)) => text.clone(),
        Some(serde_yaml::Value::Bool(flag)) => flag.to_string(),
        Some(serde_yaml::Value::Number(number)) => number.to_string(),
        Some(serde_yaml::Value::Sequence(items)) => {
            let first: Vec<&str> = items
                .iter()
                .take(2)
                .filter_map(serde_yaml::Value::as_str)
                .collect();
            if first.is_empty() {
                format!("{} 项", items.len())
            } else {
                format!("{} 项：{}", items.len(), first.join("、"))
            }
        }
        Some(serde_yaml::Value::Mapping(entries)) => format!("{} 项", entries.len()),
        Some(_) => "见文件".to_string(),
    }
}

/// The settings of a configuration as the text the diff shows.
///
/// The geo settings and the DNS section are put in one mapping ✓, so one diff
/// says what the file would change ✓.
pub fn settings_yaml(geo: &GeoSettings, dns: &DnsSettings) -> String {
    let mut root = serde_yaml::Mapping::new();
    if let Ok(geo) = serde_yaml::to_value(geo) {
        root.insert(serde_yaml::Value::from("geo"), geo);
    }
    root.insert(
        serde_yaml::Value::from("dns"),
        serde_yaml::Value::Mapping(dns.values.clone()),
    );
    serde_yaml::to_string(&serde_yaml::Value::Mapping(root)).unwrap_or_default()
}

/// The rule sets the rules point at, by their name.
///
/// The name of a rule set is the content of the rule that points at it ✓, so
/// two rules with the same content point at the same set ✓.
pub fn rule_providers_of(rules: &[RoutingRule]) -> BTreeMap<String, RuleSet> {
    let mut providers = BTreeMap::new();
    for rule in rules {
        let Some(set) = rule.rule_set.as_ref() else {
            continue;
        };
        providers.insert(rule.value.trim().to_string(), set.clone());
    }
    providers
}

/// The text of a setting that is a text ✓.
fn text_of(value: &str) -> String {
    if value.trim().is_empty() {
        "没有".to_string()
    } else {
        value.to_string()
    }
}

/// One setting that differs between two configurations.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GeoDifference {
    /// The path of the setting in the Mihomo configuration.
    pub path: String,
    /// The name shown to the user.
    pub label: String,
    /// The value the machine has now.
    pub current: String,
    /// The value the file has.
    pub incoming: String,
}

/// Which side of a difference the user keeps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MergeChoice {
    /// Keep what the machine has now.
    #[default]
    Current,
    /// Take the value of the imported file.
    Incoming,
}

impl MergeChoice {
    /// The label of the choice.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Current => "当前",
            Self::Incoming => "配置里的",
        }
    }
}

/// A member of a policy group, as it is written to a file.
///
/// A node member carries the name the core knows the node by as well: the id
/// of a node holds the id of its subscription, which is different on another
/// machine, so the name is what finds the node there.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MemberFile {
    /// `group` for an exit group, `node` for a single node.
    pub source: String,
    /// The id the member points at.
    pub reference: String,
    /// The name the core knows a node by.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

/// A policy group, as it is written to a file.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PolicyGroupFile {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub kind: GroupKind,
    #[serde(default)]
    pub params: GroupParams,
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    #[serde(default)]
    pub position: i64,
    #[serde(default)]
    pub members: Vec<MemberFile>,
    /// The address of the icon of the proxy group, if it has one.
    #[serde(default)]
    pub icon: Option<String>,
    /// The proxy the group points at when the core starts; none when the
    /// group does not say.
    #[serde(default)]
    pub default_selected: Option<String>,
}

fn default_enabled() -> bool {
    true
}

/// A whole configuration of the routing policy.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PolicyConfig {
    /// The version of the file format the file was written with.
    ///
    /// It must be present and a positive whole number, but it is not compared
    /// with `FILE_VERSION` to decide whether a file can be imported: the
    /// structure of the file is checked instead (see `PolicyConfig::from_yaml`).
    pub version: u32,
    /// The name the configuration goes by.
    #[serde(default)]
    pub name: String,
    /// The geo settings it was written with.
    #[serde(default)]
    pub geo: GeoSettings,
    /// The DNS settings it was written with.
    ///
    /// The routing looks the address of a domain up with these ✓, so a file
    /// that leaves them out is copied to a machine that resolves differently ✓.
    /// The nameservers the program writes from the nodes are never part of it ✓.
    #[serde(default, skip_serializing_if = "DnsSettings::is_empty")]
    pub dns: DnsSettings,
    /// The exit groups.
    #[serde(rename = "exit-groups", default)]
    pub exit_groups: Vec<NodeGroup>,
    /// The policy groups.
    #[serde(rename = "policy-groups", default)]
    pub policy_groups: Vec<PolicyGroupFile>,
    /// The rule sets the rules point at, by their name.
    ///
    /// The name of a rule set is the content of the rule that points at it ✓,
    /// so the rules and this section say the same thing ✓.
    #[serde(rename = "rule-providers", default)]
    pub rule_providers: BTreeMap<String, RuleSet>,
    /// The routing rules.
    #[serde(default)]
    pub rules: Vec<RoutingRule>,
}

/// The fields the file of a configuration knows at the root.
const CONFIG_KEYS: &[&str] = &[
    "version",
    "name",
    "geo",
    "dns",
    "exit-groups",
    "policy-groups",
    "rule-providers",
    "rules",
];

/// The fields the `geo` section knows.
const GEO_KEYS: &[&str] = &[
    "geodata-mode",
    "geodata-loader",
    "geosite-matcher",
    "geo-auto-update",
    "geo-update-interval",
    "geox-url",
];

/// The fields an exit group knows.
const EXIT_GROUP_KEYS: &[&str] = &[
    "id",
    "name",
    "combinator",
    "conditions",
    "enabled",
    "position",
    "kind",
    "nodes",
    "params",
    "icon",
];

/// The fields a condition knows.
const CONDITION_KEYS: &[&str] = &["field", "operator", "value"];

/// The fields the parameters of a group know.
const GROUP_PARAMS_KEYS: &[&str] = &["url", "interval", "tolerance", "lazy", "strategy"];

/// The fields a policy group knows.
const POLICY_GROUP_KEYS: &[&str] = &[
    "id",
    "name",
    "kind",
    "params",
    "enabled",
    "position",
    "members",
    "icon",
    "default_selected",
];

/// The fields a member of a policy group knows.
const MEMBER_KEYS: &[&str] = &["source", "reference", "name"];

/// The fields a rule set knows.
const RULE_SET_KEYS: &[&str] = &[
    "kind", "url", "behavior", "format", "interval", "path", "payload",
];

/// The fields a routing rule knows.
const RULE_KEYS: &[&str] = &[
    "id",
    "kind",
    "value",
    "target",
    "enabled",
    "no_resolve",
    "src",
    "rule_set",
    "position",
];

/// The reason a file cannot be imported because its structure is not the one
/// this build reads.
fn incompatible(reason: impl AsRef<str>) -> String {
    format!("配置文件结构不兼容（{}），不能导入", reason.as_ref())
}

/// The mapping at `path`, or the reason it is not one.
fn mapping_at<'a>(
    path: &str,
    value: &'a serde_yaml::Value,
) -> Result<&'a serde_yaml::Mapping, String> {
    value
        .as_mapping()
        .ok_or_else(|| incompatible(format!("{path} 应为映射")))
}

/// The list at `path`, or the reason it is not one.
fn sequence_at<'a>(
    path: &str,
    value: &'a serde_yaml::Value,
) -> Result<&'a Vec<serde_yaml::Value>, String> {
    value
        .as_sequence()
        .ok_or_else(|| incompatible(format!("{path} 应为列表")))
}

/// Checks that every field of `mapping` is one this build knows.
///
/// A field that is not known means the file was written by a build whose
/// structure differs (a newer version, or an older one before a breaking
/// change), so the file must not be read as if it had the current structure.
fn check_known_keys(
    path: &str,
    mapping: &serde_yaml::Mapping,
    allowed: &[&str],
) -> Result<(), String> {
    for key in mapping.keys() {
        let Some(name) = key.as_str() else {
            return Err(incompatible(format!("{path} 含有非文本字段")));
        };
        if !allowed.contains(&name) {
            return Err(incompatible(format!(
                "{path} 含未知字段 `{name}`，配置可能来自更新版本或已发生破坏性更新"
            )));
        }
    }
    Ok(())
}

/// Checks the parameters of a group.
fn check_params(path: &str, value: &serde_yaml::Value) -> Result<(), String> {
    let mapping = mapping_at(path, value)?;
    check_known_keys(path, mapping, GROUP_PARAMS_KEYS)
}

/// Checks the settings of a rule set.
fn check_rule_set(path: &str, value: &serde_yaml::Value) -> Result<(), String> {
    let mapping = mapping_at(path, value)?;
    check_known_keys(path, mapping, RULE_SET_KEYS)
}

/// Checks the `geo` section.
fn check_geo(value: &serde_yaml::Value) -> Result<(), String> {
    let mapping = mapping_at("geo", value)?;
    check_known_keys("geo", mapping, GEO_KEYS)?;
    if let Some(urls) = mapping.get("geox-url") {
        let urls = mapping_at("geo.geox-url", urls)?;
        for (name, url) in urls {
            let Some(name) = name.as_str() else {
                return Err(incompatible("geo.geox-url 含有非文本字段"));
            };
            if !url.is_string() {
                return Err(incompatible(format!("geo.geox-url.{name} 应为文本")));
            }
        }
    }
    Ok(())
}

/// Checks an exit group.
fn check_exit_group(path: &str, value: &serde_yaml::Value) -> Result<(), String> {
    let mapping = mapping_at(path, value)?;
    check_known_keys(path, mapping, EXIT_GROUP_KEYS)?;
    if let Some(conditions) = mapping.get("conditions") {
        let path = format!("{path}.conditions");
        for (index, condition) in sequence_at(&path, conditions)?.iter().enumerate() {
            let path = format!("{path}[{index}]");
            let condition = mapping_at(&path, condition)?;
            check_known_keys(&path, condition, CONDITION_KEYS)?;
        }
    }
    if let Some(nodes) = mapping.get("nodes") {
        sequence_at(&format!("{path}.nodes"), nodes)?;
    }
    if let Some(params) = mapping.get("params") {
        check_params(&format!("{path}.params"), params)?;
    }
    Ok(())
}

/// Checks a policy group.
fn check_policy_group(path: &str, value: &serde_yaml::Value) -> Result<(), String> {
    let mapping = mapping_at(path, value)?;
    check_known_keys(path, mapping, POLICY_GROUP_KEYS)?;
    if let Some(members) = mapping.get("members") {
        let path = format!("{path}.members");
        for (index, member) in sequence_at(&path, members)?.iter().enumerate() {
            let path = format!("{path}[{index}]");
            let member = mapping_at(&path, member)?;
            check_known_keys(&path, member, MEMBER_KEYS)?;
        }
    }
    if let Some(params) = mapping.get("params") {
        check_params(&format!("{path}.params"), params)?;
    }
    Ok(())
}

/// Checks the `rule-providers` section.
fn check_rule_providers(value: &serde_yaml::Value) -> Result<(), String> {
    let providers = mapping_at("rule-providers", value)?;
    for (name, set) in providers {
        let Some(name) = name.as_str() else {
            return Err(incompatible("rule-providers 含有非文本字段"));
        };
        check_rule_set(&format!("rule-providers.{name}"), set)?;
    }
    Ok(())
}

/// Checks the version a file says it was written with.
///
/// The version is kept as metadata: it has to be there and be a positive whole
/// number, but a different version does not refuse the file on its own — the
/// structure of the file decides whether this build can read it.
fn check_file_version(root: &serde_yaml::Mapping) -> Result<(), String> {
    let Some(value) = root.get("version") else {
        return Err("配置文件缺少版本号，无法确认文件结构完整，不能导入".to_string());
    };
    if value.is_null() {
        return Err("配置文件缺少版本号，无法确认文件结构完整，不能导入".to_string());
    }
    let Some(version) = value.as_u64() else {
        return Err("配置文件版本号无法读取，应为正整数，不能导入".to_string());
    };
    if version == 0 {
        return Err("配置文件版本号无效（0），不能导入".to_string());
    }
    if u32::try_from(version).is_err() {
        return Err("配置文件版本号超出范围，不能导入".to_string());
    }
    Ok(())
}

/// Checks the structure of a whole configuration file.
///
/// The file must be a mapping whose every section holds only the fields this
/// build knows, and whose lists and maps have the shapes this build expects.
/// The values themselves (types, enum variants, required fields) are checked
/// by deserializing into `PolicyConfig` afterwards; both checks refuse a file
/// whose structure differs instead of reading it with the wrong meaning.
fn check_structure(raw: &serde_yaml::Value) -> Result<(), String> {
    let root = mapping_at("配置", raw)?;
    check_known_keys("配置", root, CONFIG_KEYS)?;
    check_file_version(root)?;
    if let Some(geo) = root.get("geo") {
        check_geo(geo)?;
    }
    if let Some(dns) = root.get("dns") {
        mapping_at("dns", dns)?;
    }
    if let Some(groups) = root.get("exit-groups") {
        for (index, group) in sequence_at("exit-groups", groups)?.iter().enumerate() {
            check_exit_group(&format!("exit-groups[{index}]"), group)?;
        }
    }
    if let Some(groups) = root.get("policy-groups") {
        for (index, group) in sequence_at("policy-groups", groups)?.iter().enumerate() {
            check_policy_group(&format!("policy-groups[{index}]"), group)?;
        }
    }
    if let Some(providers) = root.get("rule-providers") {
        check_rule_providers(providers)?;
    }
    if let Some(rules) = root.get("rules") {
        for (index, rule) in sequence_at("rules", rules)?.iter().enumerate() {
            let path = format!("rules[{index}]");
            let rule = mapping_at(&path, rule)?;
            check_known_keys(&path, rule, RULE_KEYS)?;
            if let Some(set) = rule.get("rule_set") {
                if !set.is_null() {
                    check_rule_set(&format!("{path}.rule_set"), set)?;
                }
            }
        }
    }
    Ok(())
}

/// The configuration with the node members pointing at this machine's nodes.
pub struct Resolved {
    /// The exit groups.
    pub exit_groups: Vec<NodeGroup>,
    /// The policy groups.
    pub policy_groups: Vec<PolicyGroup>,
    /// The routing rules.
    pub rules: Vec<RoutingRule>,
    /// The node members that are not on this machine.
    pub missing_nodes: usize,
}

impl PolicyConfig {
    /// Takes down what is saved now.
    ///
    /// `node_names` maps the id of a node to the name the core knows it by, so
    /// the file carries the name too.
    pub fn capture(
        name: &str,
        geo: GeoSettings,
        dns: DnsSettings,
        exit_groups: &[NodeGroup],
        policy_groups: &[PolicyGroup],
        rules: &[RoutingRule],
        node_names: &HashMap<String, String>,
    ) -> Self {
        Self {
            version: FILE_VERSION,
            name: name.to_string(),
            geo,
            dns,
            exit_groups: exit_groups.to_vec(),
            policy_groups: policy_groups
                .iter()
                .map(|group| PolicyGroupFile::capture(group, node_names))
                .collect(),
            rule_providers: rule_providers_of(rules),
            rules: rules.to_vec(),
        }
    }

    /// The configuration as it may be given to someone else: the routing
    /// policy without anything that belongs to this machine's nodes ✓.
    ///
    /// A file that carries a node carries the name the airport gave it ✓ and
    /// the id of the subscription it came from ✓, and both are the user's own ✓,
    /// so a configuration written out for sharing leaves them out ✓: the nodes
    /// picked by hand in an exit group ✓, and the single nodes a policy group
    /// holds ✓. What is left still says how the traffic is routed ✓ — the
    /// rules ✓, the groups with the conditions that pick their nodes ✓, the DNS
    /// section that answers the names those rules match ✓, and the geo settings
    /// ✓ — so the file works with the nodes of whoever takes it ✓.
    ///
    /// A node member is what a preset of this machine keeps ✓: it is stored in
    /// the data directory as it is ✓ and is meant to come back to this machine ✓.
    pub fn sharable(&self) -> Self {
        let exit_groups: Vec<NodeGroup> = self
            .exit_groups
            .iter()
            .map(|group| NodeGroup {
                nodes: Vec::new(),
                ..group.clone()
            })
            .collect();
        let policy_groups = self
            .policy_groups
            .iter()
            .map(|group| {
                let mut group = group.clone();
                group.members.retain(|member| member.source != "node");
                // The member a group starts with is a name ✓: when it named a
                // node, that member is gone ✓, so the name points at nothing ✓.
                group.default_selected = group
                    .default_selected
                    .filter(|name| exit_groups.iter().any(|exit| &exit.name == name));
                group
            })
            .collect();
        Self {
            exit_groups,
            policy_groups,
            dns: self.dns.without_node_nameservers(),
            ..self.clone()
        }
    }

    /// The configuration as it is written to a file.
    ///
    /// The rule sets go into the section of their own ✓, so the rules point
    /// at them by their name ✓ and the settings of a set are written once ✓.
    pub fn to_yaml(&self) -> Result<String, String> {
        let mut file = self.clone();
        // The rule sets of the rules ✓ are the ones of the section ✓, so the
        // settings of a set are written once ✓.
        for (name, set) in rule_providers_of(&self.rules) {
            file.rule_providers.insert(name, set);
        }
        file.rules = self
            .rules
            .iter()
            .map(|rule| {
                let mut rule = rule.clone();
                rule.rule_set = None;
                rule
            })
            .collect();
        serde_yaml::to_string(&file).map_err(|error| error.to_string())
    }

    /// Reads a configuration from a file.
    ///
    /// Whether the file can be imported is decided by its structure rather
    /// than by comparing its version: the sections and fields must be the ones
    /// this build knows, with the shapes it expects, so a file that has been
    /// through a breaking update — or comes from a newer build — is refused
    /// with the reason instead of being read with the wrong meaning. A file
    /// whose structure is compatible is read even when its version differs,
    /// and is then kept as the current version.
    ///
    /// A file that keeps the rule sets in the section of their own ✓ gives
    /// the rules their settings from there ✓. A file that keeps them in the
    /// rules ✓ is read as it is ✓.
    pub fn from_yaml(text: &str) -> Result<Self, String> {
        let raw: serde_yaml::Value = serde_yaml::from_str(text)
            .map_err(|error| format!("配置文件无法解析为 YAML：{error}"))?;
        check_structure(&raw)?;
        let mut config: Self = serde_yaml::from_value(raw).map_err(|error| {
            incompatible(format!("配置可能来自更新版本或已发生破坏性更新：{error}"))
        })?;
        config.version = FILE_VERSION;
        // The nameservers the program writes from the nodes are the user's own
        // ✓: a file that carries them is not taken ✓, the way the node members
        // of a file from another machine are not ✓.
        config.dns = config.dns.without_node_nameservers();
        for rule in &mut config.rules {
            if rule.rule_set.is_none() {
                rule.rule_set = config.rule_providers.get(rule.value.trim()).cloned();
            }
        }
        Ok(config)
    }

    /// The configuration with the node members pointing at this machine's nodes.
    ///
    /// A node member is looked up by its id first; a node from another machine
    /// has an id nobody knows here, so the name finds it instead. A node that
    /// is neither here nor there is kept as it is: it is left out of the
    /// runtime configuration, like any other reference that is gone.
    pub fn resolve(&self, nodes: &[NodeEntry]) -> Resolved {
        let by_name: HashMap<&str, &NodeEntry> = nodes
            .iter()
            .map(|node| (node.runtime_name.as_str(), node))
            .collect();
        let mut missing_nodes = 0usize;
        let policy_groups = self
            .policy_groups
            .iter()
            .map(|group| {
                let members = group
                    .members
                    .iter()
                    .map(|member| {
                        if member.source != "node" {
                            return PolicyMember::Group {
                                id: member.reference.clone(),
                            };
                        }
                        let found = nodes
                            .iter()
                            .find(|node| node.id == member.reference)
                            .or_else(|| {
                                member
                                    .name
                                    .as_deref()
                                    .and_then(|name| by_name.get(name).copied())
                            });
                        match found {
                            Some(node) => PolicyMember::Node {
                                id: node.id.clone(),
                            },
                            None => {
                                missing_nodes += 1;
                                PolicyMember::Node {
                                    id: member.reference.clone(),
                                }
                            }
                        }
                    })
                    .collect();
                PolicyGroup {
                    id: group.id.clone(),
                    name: group.name.clone(),
                    kind: group.kind,
                    params: group.params.clone(),
                    members,
                    enabled: group.enabled,
                    position: group.position,
                    icon: group.icon.clone(),
                    default_selected: group.default_selected.clone(),
                }
            })
            .collect();
        Resolved {
            exit_groups: self.exit_groups.clone(),
            policy_groups,
            rules: self.rules.clone(),
            missing_nodes,
        }
    }

    /// How many rules, policy groups and exit groups the configuration holds.
    pub fn counts(&self) -> (usize, usize, usize) {
        (
            self.rules.len(),
            self.policy_groups.len(),
            self.exit_groups.len(),
        )
    }
}

/// The name an imported configuration gets when the user did not give one.
///
/// The name of the file it was read from, with the time it was imported, so
/// two imports of the same file do not have the same name.
pub fn import_name(path: &str) -> String {
    let stem = std::path::Path::new(path)
        .file_stem()
        .map(|stem| stem.to_string_lossy().to_string())
        .unwrap_or_default();
    let stamp = timestamp();
    if stem.is_empty() {
        stamp
    } else {
        format!("{stem}-{stamp}")
    }
}

/// The time of the day, as the name of an imported configuration carries it.
///
/// The application has no calendar library, so the day of the month is worked
/// out from the days since the epoch. The time is UTC.
fn timestamp() -> String {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|since| since.as_secs())
        .unwrap_or(0);
    let days = (seconds / 86_400) as i64;
    let rest = seconds % 86_400;
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}{month:02}{day:02}-{:02}{:02}{:02}",
        rest / 3600,
        (rest % 3600) / 60,
        rest % 60
    )
}

/// The year, the month and the day of the days since the epoch.
///
/// The days are counted from 1970-01-01. The formula is the one of Howard
/// Hinnant, so the leap years come out right.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let days = days + 719_468;
    let era = days.div_euclid(146_097);
    let day_of_era = days.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * month_prime + 2) / 5 + 1) as u32;
    let month = if month_prime < 10 {
        month_prime + 3
    } else {
        month_prime - 9
    } as u32;
    let year = if month <= 2 { year + 1 } else { year };
    (year, month, day)
}

/// Writes a configuration into the database, replacing what is there.
///
/// The rules point at the policy groups and the policy groups at the exit
/// groups, so what points at something is removed first.
pub fn apply_to_store(
    store: &crate::features::subscription_manager::store::SubscriptionStore,
    exit_groups: &[NodeGroup],
    policy_groups: &[PolicyGroup],
    rules: &[RoutingRule],
) -> Result<(), String> {
    use crate::features::{node_groups, policy_groups as groups, routing_rules};

    for rule in routing_rules::store::load(store)? {
        routing_rules::store::delete(store, &rule.id)?;
    }
    for group in groups::store::load(store)? {
        // The two built-in groups are the program's own: they stay.
        if is_builtin_id(&group.id) {
            continue;
        }
        groups::store::delete(store, &group.id)?;
    }
    for group in node_groups::store::load(store)? {
        node_groups::store::delete(store, &group.id)?;
    }
    for group in exit_groups {
        // The built-in 漏网之鱼 is built by the program, not stored.
        if group.id == node_groups::FALLBACK_EXIT_ID {
            continue;
        }
        node_groups::store::save(store, group)?;
    }
    for group in policy_groups {
        // A group of the configuration never replaces a built-in one.
        if is_builtin_id(&group.id) {
            continue;
        }
        groups::store::save(store, group)?;
    }
    for rule in rules {
        routing_rules::store::save(store, rule)?;
    }
    Ok(())
}

/// Whether the id is one of the two built-in groups the program keeps itself.
///
/// 「默认节点」 holds the exit groups and 「漏网之鱼」 catches the traffic that
/// matches no rule. A configuration can carry groups with these ids, but they
/// never replace the ones of the program.
pub fn is_builtin_id(id: &str) -> bool {
    id == crate::features::policy_groups::DEFAULT_GROUP_ID
        || id == crate::features::node_groups::FALLBACK_EXIT_ID
}

/// The policy groups the database holds after the configuration is applied.
///
/// The two built-in groups are the program's own: the ones in the database
/// stay, and a group of the configuration that carries one of their ids is
/// left out. The second value is the built-in 漏网之鱼, which the runtime
/// configuration takes apart from the list.
pub fn after_apply(
    store: &crate::features::subscription_manager::store::SubscriptionStore,
    policy_groups: &[PolicyGroup],
) -> Result<(Vec<PolicyGroup>, Option<PolicyGroup>), String> {
    use crate::features::policy_groups as groups;

    let mut fallback = None;
    let mut default_group = None;
    for group in groups::store::load(store)? {
        if groups::is_fallback_group(&group) {
            fallback = Some(group);
        } else if groups::is_default_group(&group) {
            default_group = Some(group);
        }
    }
    // The built-in 默认节点 is the first one, as it always is.
    let mut policies: Vec<PolicyGroup> = default_group.into_iter().collect();
    policies.extend(
        policy_groups
            .iter()
            .filter(|group| !is_builtin_id(&group.id))
            .cloned(),
    );
    Ok((policies, fallback))
}

impl PolicyGroupFile {
    fn capture(group: &PolicyGroup, node_names: &HashMap<String, String>) -> Self {
        let members = group
            .members
            .iter()
            .map(|member| {
                let (source, reference) = match member {
                    PolicyMember::Group { id } => ("group".to_string(), id.clone()),
                    PolicyMember::Node { id } => ("node".to_string(), id.clone()),
                };
                let name = match member {
                    PolicyMember::Node { id } => node_names.get(id).cloned(),
                    PolicyMember::Group { .. } => None,
                };
                MemberFile {
                    source,
                    reference,
                    name,
                }
            })
            .collect();
        Self {
            id: group.id.clone(),
            name: group.name.clone(),
            kind: group.kind,
            params: group.params.clone(),
            enabled: group.enabled,
            position: group.position,
            members,
            icon: group.icon.clone(),
            default_selected: group.default_selected.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn an_import_without_a_name_is_named_after_the_file_and_the_time() {
        let name = super::import_name("/tmp/我的策略.yaml");
        assert!(name.starts_with("我的策略-"), "{name}");
        // The time is the UTC time of the import: YYYYMMDD-HHMMSS.
        let stamp = name.rsplit('-').next().unwrap_or_default();
        assert_eq!(stamp.len(), 6, "{name}");
        assert!(
            stamp.chars().all(|character| character.is_ascii_digit()),
            "{name}"
        );
        let day = name
            .rsplit_once('-')
            .and_then(|(day, _)| day.rsplit_once('-'))
            .map(|(_, day)| day.to_string())
            .unwrap_or_default();
        assert_eq!(day.len(), 8, "{name}");
        assert!(
            day.chars().all(|character| character.is_ascii_digit()),
            "{name}"
        );
    }

    #[test]
    fn a_file_without_a_name_still_gets_a_time() {
        let name = super::import_name("/");
        assert_eq!(name.len(), 15, "{name}");
    }

    use super::*;
    use crate::features::node_groups::{Combinator, Condition, ConditionField, ConditionOperator};
    use crate::features::routing_rules::RuleKind;

    fn node(id: &str, name: &str) -> NodeEntry {
        NodeEntry {
            id: id.to_string(),
            subscription: "sub".to_string(),
            node: name.to_string(),
            runtime_name: name.to_string(),
            kind: "Vless".to_string(),
            server: String::new(),
            port: None,
        }
    }

    fn exit_group() -> NodeGroup {
        NodeGroup {
            icon: None,
            id: "g1".to_string(),
            name: "香港".to_string(),
            combinator: Combinator::All,
            nodes: Vec::new(),
            conditions: vec![Condition {
                field: ConditionField::Name,
                operator: ConditionOperator::Contains,
                value: "香港".to_string(),
            }],
            enabled: true,
            position: 0,
            kind: GroupKind::Select,
            params: GroupParams::default(),
        }
    }

    fn policy_group() -> PolicyGroup {
        PolicyGroup {
            icon: None,
            default_selected: None,
            id: "p1".to_string(),
            name: "我的策略".to_string(),
            kind: GroupKind::Select,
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
            position: 0,
        }
    }

    fn rule() -> RoutingRule {
        RoutingRule {
            no_resolve: false,
            src: false,
            rule_set: None,
            id: "r1".to_string(),
            kind: RuleKind::DomainSuffix,
            value: "google.com".to_string(),
            target: "p1".to_string(),
            enabled: true,
            position: 0,
        }
    }

    fn geo() -> GeoSettings {
        let mut geox_url = BTreeMap::new();
        geox_url.insert(
            "geosite".to_string(),
            "https://example.com/geosite.dat".to_string(),
        );
        GeoSettings {
            geodata_mode: false,
            geodata_loader: "memconservative".to_string(),
            geosite_matcher: String::new(),
            geo_auto_update: false,
            geo_update_interval: 24,
            geox_url,
        }
    }

    /// A DNS section the way the mihomo configuration keeps it ✓, with the two
    /// nameservers the program writes from the nodes ✓.
    fn dns() -> DnsSettings {
        let section: serde_yaml::Mapping = serde_yaml::from_str(
            "nameserver-policy:\n  \"geosite:private\": system\nfake-ip-filter:\n  - \"geosite:gfw\"\nproxy-server-nameserver:\n  - https://doh.pub/dns-query\nproxy-server-nameserver-policy:\n  node.example.com: 114.114.114.114\n",
        )
        .expect("the section is read");
        DnsSettings::capture(&section)
    }

    fn config() -> PolicyConfig {
        let mut node_names = HashMap::new();
        node_names.insert("sub/01".to_string(), "HK 01".to_string());
        PolicyConfig::capture(
            "我的配置",
            geo(),
            dns(),
            &[exit_group()],
            &[policy_group()],
            &[rule()],
            &node_names,
        )
    }

    #[test]
    fn a_configuration_survives_the_round_trip_through_a_file() {
        let original = config();
        let text = original.to_yaml().unwrap();
        let restored = PolicyConfig::from_yaml(&text).unwrap();
        assert_eq!(restored.version, original.version);
        assert_eq!(restored.name, original.name);
        assert_eq!(restored.geo, original.geo);
        assert_eq!(restored.dns, original.dns);
        assert_eq!(restored.exit_groups, original.exit_groups);
        assert_eq!(restored.rules, original.rules);
        assert_eq!(restored.policy_groups.len(), 1);
        assert_eq!(restored.policy_groups[0].members.len(), 2);
    }

    /// The nameservers the program writes from the nodes are the user's own ✓:
    /// neither the file that is written out ✓ nor the file that is read in ✓
    /// carries them ✓.
    #[test]
    fn the_dns_section_carries_no_nameserver_of_the_nodes() {
        let config = config();
        assert!(config.dns.get("nameserver-policy").is_some());
        assert!(config.dns.get("proxy-server-nameserver").is_none());
        assert!(config.dns.get("proxy-server-nameserver-policy").is_none());
        let text = config.sharable().to_yaml().unwrap();
        assert!(text.contains("nameserver-policy"), "{text}");
        assert!(!text.contains("proxy-server-nameserver"), "{text}");
        // A file that carries them is read without them ✓.
        let hand_written = "version: 1\nname: 手写的\ndns:\n  nameserver-policy:\n    \"geosite:private\": system\n  proxy-server-nameserver:\n    - https://doh.pub/dns-query\n";
        let read = PolicyConfig::from_yaml(hand_written).unwrap();
        assert!(read.dns.get("nameserver-policy").is_some());
        assert!(read.dns.get("proxy-server-nameserver").is_none());
    }

    /// A configuration that says nothing about DNS has no section ✓: the old
    /// files stay as they are ✓, and the default policy adds nothing ✓.
    #[test]
    fn a_configuration_without_dns_has_no_section() {
        let mut config = config();
        config.dns = DnsSettings::default();
        let text = config.to_yaml().unwrap();
        assert!(
            !text
                .lines()
                .any(|line| line.trim_start().starts_with("dns:")),
            "{text}"
        );
    }

    /// The DNS options are picked one by one ✓, so the user takes the DNS of
    /// the file or keeps the one of the machine ✓.
    #[test]
    fn the_dns_options_that_differ_are_listed_one_by_one() {
        let mine = dns();
        let section: serde_yaml::Mapping = serde_yaml::from_str(
            "fake-ip-filter:\n  - \"geosite:cn\"\nnameserver-policy:\n  \"geosite:private\": https://dns.example/dns-query\n",
        )
        .expect("the section is read");
        let other = DnsSettings::capture(&section);
        let differences = other.differences(&mine);
        let paths: Vec<&str> = differences
            .iter()
            .map(|difference| difference.path.as_str())
            .collect();
        assert!(paths.contains(&"dns.fake-ip-filter"), "{paths:?}");
        assert!(paths.contains(&"dns.nameserver-policy"), "{paths:?}");
        let policy = differences
            .iter()
            .find(|difference| difference.path == "dns.nameserver-policy")
            .expect("the nameserver policy differs");
        assert_eq!(policy.label, "按域名或集合指定 DNS");
        assert_eq!(policy.incoming, "1 项");
        let filter = differences
            .iter()
            .find(|difference| difference.path == "dns.fake-ip-filter")
            .expect("the filter differs");
        assert_eq!(filter.label, "fake-ip 名单");
        assert_eq!(filter.incoming, "1 项：geosite:cn");
        assert_eq!(filter.current, "1 项：geosite:gfw");
        assert_eq!(
            filter.value,
            serde_yaml::Value::Sequence(vec![serde_yaml::Value::from("geosite:cn")])
        );
        // The same section has no difference ✓, a configuration that says
        // nothing about DNS changes nothing ✓, and an option the file does not
        // have is not offered ✓.
        assert!(mine.differences(&mine).is_empty());
        assert!(DnsSettings::default().differences(&mine).is_empty());
        let sparse = DnsSettings::capture(&section);
        assert!(sparse
            .differences(&DnsSettings::default())
            .iter()
            .all(|difference| difference.path != "dns.enable"));
    }

    /// The option of the DNS section is written back by its path ✓, so a name
    /// that would make another path is not offered ✓.
    #[test]
    fn a_dns_option_whose_name_has_a_dot_is_not_written_back() {
        let section: serde_yaml::Mapping =
            serde_yaml::from_str("a.b: 1\n").expect("the section is read");
        let other = DnsSettings::capture(&section);
        assert!(other.differences(&DnsSettings::default()).is_empty());
    }

    /// The matcher of `GEOSITE` rules changes how they match ✓, so it travels
    /// with the geo settings ✓.
    #[test]
    fn the_geosite_matcher_is_part_of_the_geo_settings() {
        let current = geo();
        let mut other = current.clone();
        other.geosite_matcher = "mph".to_string();
        let differences = other.differences(&current);
        assert_eq!(differences.len(), 1);
        assert_eq!(differences[0].path, "geosite-matcher");
        assert_eq!(differences[0].label, "geosite 匹配器");
        assert_eq!(differences[0].incoming, "mph");
        let text = settings_yaml(&other, &DnsSettings::default());
        assert!(text.contains("geosite-matcher"), "{text}");
        assert!(text.contains("mph"), "{text}");
    }

    /// The two settings of a configuration are shown as one text ✓, so one
    /// diff says what the file would change ✓.
    #[test]
    fn the_settings_are_shown_as_one_text() {
        let text = settings_yaml(&geo(), &dns());
        assert!(text.contains("geo:"), "{text}");
        assert!(text.contains("dns:"), "{text}");
        assert!(text.contains("nameserver-policy"), "{text}");
    }

    /// A preset of this machine keeps the name of a node ✓: the file is meant
    /// to come back here ✓, and a node of another machine is found by its name ✓.
    #[test]
    fn a_preset_carries_the_name_of_a_node() {
        let text = config().to_yaml().unwrap();
        assert!(text.contains("HK 01"), "{text}");
        assert!(text.contains("exit-groups"), "{text}");
        assert!(text.contains("policy-groups"), "{text}");
    }

    /// What is handed to someone else carries no node of this machine ✓: the
    /// name of a node and the id of its subscription are the user's own ✓.
    #[test]
    fn a_shared_configuration_carries_no_node() {
        let text = config().sharable().to_yaml().unwrap();
        assert!(!text.contains("HK 01"), "{text}");
        assert!(!text.contains("sub/01"), "{text}");
        // The policy itself is all there ✓.
        assert!(text.contains("exit-groups"), "{text}");
        assert!(text.contains("policy-groups"), "{text}");
        assert!(
            text.contains("香港"),
            "the exit group is still there: {text}"
        );
        assert!(text.contains("我的策略"), "{text}");
        let restored = PolicyConfig::from_yaml(&text).unwrap();
        assert_eq!(
            restored.policy_groups[0].members.len(),
            1,
            "the exit group is left, the node is not"
        );
        assert_eq!(restored.policy_groups[0].members[0].source, "group");
    }

    /// A node picked by hand belongs to this machine ✓, and so does the member
    /// a group starts with when it names a node ✓.
    #[test]
    fn a_shared_configuration_carries_no_picked_node() {
        let mut config = config();
        config.exit_groups[0].nodes = vec!["sub/01".to_string()];
        config.policy_groups[0].default_selected = Some("HK 01".to_string());
        let text = config.sharable().to_yaml().unwrap();
        assert!(!text.contains("sub/01"), "{text}");
        assert!(!text.contains("HK 01"), "{text}");
        let restored = PolicyConfig::from_yaml(&text).unwrap();
        assert!(restored.exit_groups[0].nodes.is_empty(), "{text}");
        assert_eq!(restored.policy_groups[0].default_selected, None);
    }

    /// The member a group starts with is kept when it names an exit group ✓:
    /// that name travels with the file ✓.
    #[test]
    fn a_shared_configuration_keeps_the_exit_group_it_starts_with() {
        let mut config = config();
        config.policy_groups[0].default_selected = Some("香港".to_string());
        let text = config.sharable().to_yaml().unwrap();
        let restored = PolicyConfig::from_yaml(&text).unwrap();
        assert_eq!(
            restored.policy_groups[0].default_selected.as_deref(),
            Some("香港")
        );
    }

    #[test]
    fn a_node_of_another_machine_is_found_by_its_name() {
        let mut config = config();
        // The node member points at a subscription this machine does not have.
        config.policy_groups[0].members[1].reference = "other/01".to_string();
        let resolved = config.resolve(&[node("sub/01", "HK 01")]);
        assert_eq!(resolved.missing_nodes, 0);
        match &resolved.policy_groups[0].members[1] {
            PolicyMember::Node { id } => assert_eq!(id, "sub/01"),
            other => panic!("expected a node, got {other:?}"),
        }
    }

    #[test]
    fn a_node_that_is_nowhere_is_left_out_of_the_runtime() {
        let mut config = config();
        config.policy_groups[0].members[1].reference = "other/01".to_string();
        config.policy_groups[0].members[1].name = Some("别的机器的节点".to_string());
        let resolved = config.resolve(&[node("sub/01", "HK 01")]);
        assert_eq!(resolved.missing_nodes, 1);
    }

    #[test]
    fn the_geo_settings_say_how_they_differ() {
        let current = geo();
        let mut other = current.clone();
        other.geodata_mode = true;
        let differences = other.differences(&current);
        assert_eq!(differences.len(), 1);
        assert_eq!(differences[0].path, "geodata-mode");
        assert_eq!(differences[0].current, "false");
        assert_eq!(differences[0].incoming, "true");

        let mut other = current.clone();
        other.geox_url.insert(
            "geosite".to_string(),
            "https://other/geosite.dat".to_string(),
        );
        let differences = other.differences(&current);
        assert_eq!(differences.len(), 1);
        assert_eq!(differences[0].path, "geox-url.geosite");
        assert_eq!(differences[0].incoming, "https://other/geosite.dat");
        assert_eq!(
            differences[0].current, "https://example.com/geosite.dat",
            "the value of the machine is what the user keeps by default"
        );
    }

    #[test]
    fn every_geo_setting_says_how_it_differs() {
        let current = geo();
        let mut other = current.clone();
        other.geodata_loader = "standard".to_string();
        other.geo_auto_update = true;
        other.geo_update_interval = 48;
        let paths: Vec<String> = other
            .differences(&current)
            .into_iter()
            .map(|difference| difference.path)
            .collect();
        assert!(paths.contains(&"geodata-loader".to_string()), "{paths:?}");
        assert!(paths.contains(&"geo-auto-update".to_string()), "{paths:?}");
        assert!(
            paths.contains(&"geo-update-interval".to_string()),
            "{paths:?}"
        );
    }

    #[test]
    fn the_file_carries_the_rule_sets_in_a_section_of_their_own() {
        let mut config = config();
        config.rules[0].kind = RuleKind::RuleSet;
        config.rules[0].value = "hk-media".to_string();
        config.rules[0].rule_set = Some(crate::features::routing_rules::RuleSet {
            kind: crate::features::routing_rules::RuleSetKind::Http,
            url: "https://example.com/hk.txt".to_string(),
            behavior: crate::features::routing_rules::RuleSetBehavior::Classical,
            format: crate::features::routing_rules::RuleSetFormat::Text,
            interval: 86400,
            path: "./ruleset/hk.txt".to_string(),
            payload: String::new(),
        });
        let text = config.to_yaml().unwrap();
        // The section of the rule sets ✓.
        assert!(text.contains("rule-providers:"), "{text}");
        assert!(text.contains("hk-media:"), "{text}");
        assert!(text.contains("https://example.com/hk.txt"), "{text}");
        // The rule points at the set by its name ✓.
        assert!(text.contains("value: hk-media"), "{text}");
        // The settings are not written twice ✓.
        assert_eq!(
            text.matches("https://example.com/hk.txt").count(),
            1,
            "{text}"
        );
    }

    #[test]
    fn a_rule_takes_its_rule_set_from_the_section_of_the_file() {
        let mut config = config();
        config.rules[0].kind = RuleKind::RuleSet;
        config.rules[0].value = "hk-media".to_string();
        config.rules[0].rule_set = Some(crate::features::routing_rules::RuleSet {
            kind: crate::features::routing_rules::RuleSetKind::Http,
            url: "https://example.com/hk.txt".to_string(),
            behavior: crate::features::routing_rules::RuleSetBehavior::Classical,
            format: crate::features::routing_rules::RuleSetFormat::Text,
            interval: 86400,
            path: "./ruleset/hk.txt".to_string(),
            payload: String::new(),
        });
        let text = config.to_yaml().unwrap();
        let restored = PolicyConfig::from_yaml(&text).unwrap();
        let set = restored.rules[0]
            .rule_set
            .as_ref()
            .expect("the rule set is there");
        assert_eq!(set.url, "https://example.com/hk.txt");
        assert_eq!(set.interval, 86400);
        assert_eq!(restored.rules, config.rules);
    }

    #[test]
    fn a_file_that_keeps_the_rule_set_in_the_rule_is_read_as_it_is() {
        // A file of an older build ✓: the settings of the set are in the
        // rule ✓.
        let text = r#"
version: 1
name: 旧文件
rules:
- id: r1
  kind: rule-set
  value: hk-media
  target: p1
  rule_set:
    kind: http
    url: https://example.com/hk.txt
    behavior: classical
    format: text
    interval: 86400
    path: ./ruleset/hk.txt
"#;
        let config = PolicyConfig::from_yaml(text).unwrap();
        let set = config.rules[0]
            .rule_set
            .as_ref()
            .expect("the rule set is there");
        assert_eq!(set.url, "https://example.com/hk.txt");
    }

    #[test]
    fn the_same_geo_settings_have_no_differences() {
        assert!(geo().differences(&geo()).is_empty());
    }

    #[test]
    fn an_exported_file_records_the_current_version() {
        let config = config();
        let text = config.to_yaml().unwrap();
        assert!(text.contains(&format!("version: {FILE_VERSION}")), "{text}");
        let shared = config.sharable().to_yaml().unwrap();
        assert!(
            shared.contains(&format!("version: {FILE_VERSION}")),
            "{shared}"
        );
    }

    #[test]
    fn a_file_of_another_version_with_the_same_structure_is_imported() {
        let mut versions = vec![FILE_VERSION + 1, FILE_VERSION + 7];
        if FILE_VERSION > 1 {
            versions.push(FILE_VERSION - 1);
        }
        for version in versions {
            let mut original = config();
            original.version = version;
            let text = original.to_yaml().unwrap();
            let restored = PolicyConfig::from_yaml(&text)
                .unwrap_or_else(|error| panic!("version {version}: {error}"));
            assert_eq!(
                restored.version, FILE_VERSION,
                "an imported file is kept as the current version"
            );
            assert_eq!(restored.name, original.name);
            assert_eq!(restored.geo, original.geo);
            assert_eq!(restored.rules, original.rules);
        }
    }

    #[test]
    fn a_file_without_a_version_is_refused() {
        let text =
            config()
                .to_yaml()
                .unwrap()
                .replacen(&format!("version: {FILE_VERSION}\n"), "", 1);
        assert!(!text.contains("version:"), "{text}");
        let error = PolicyConfig::from_yaml(&text).unwrap_err();
        assert!(error.contains("缺少版本号"), "{error}");
        assert!(error.contains("不能导入"), "{error}");
    }

    #[test]
    fn a_file_of_an_invalid_version_is_refused() {
        let text = config()
            .to_yaml()
            .unwrap()
            .replace(&format!("version: {FILE_VERSION}"), "version: not-a-number");
        let error = PolicyConfig::from_yaml(&text).unwrap_err();
        assert!(error.contains("版本号"), "{error}");
    }

    #[test]
    fn a_file_of_a_zero_version_is_refused() {
        let text = config()
            .to_yaml()
            .unwrap()
            .replace(&format!("version: {FILE_VERSION}"), "version: 0");
        let error = PolicyConfig::from_yaml(&text).unwrap_err();
        assert!(error.contains("版本号"), "{error}");
        assert!(error.contains("不能导入"), "{error}");
    }

    #[test]
    fn a_file_with_an_unknown_section_is_refused() {
        let mut text = config().to_yaml().unwrap();
        text.push_str("future-section: true\n");
        let error = PolicyConfig::from_yaml(&text).unwrap_err();
        assert!(error.contains("结构不兼容"), "{error}");
        assert!(error.contains("未知字段"), "{error}");
        assert!(error.contains("future-section"), "{error}");
        assert!(error.contains("不能导入"), "{error}");
    }

    #[test]
    fn a_file_with_an_unknown_field_in_a_rule_is_refused() {
        let text = r#"
version: 1
rules:
- id: r1
  kind: domain-suffix
  value: example.com
  target: DIRECT
  future-option: true
"#;
        let error = PolicyConfig::from_yaml(text).unwrap_err();
        assert!(error.contains("结构不兼容"), "{error}");
        assert!(error.contains("未知字段"), "{error}");
        assert!(error.contains("future-option"), "{error}");
        assert!(error.contains("不能导入"), "{error}");
    }

    #[test]
    fn a_file_with_an_unknown_field_in_a_rule_set_is_refused() {
        let text = r#"
version: 1
rule-providers:
  hk-media:
    kind: http
    url: https://example.com/hk.txt
    behavior: classical
    format: text
    interval: 86400
    future-option: true
"#;
        let error = PolicyConfig::from_yaml(text).unwrap_err();
        assert!(error.contains("结构不兼容"), "{error}");
        assert!(error.contains("未知字段"), "{error}");
        assert!(error.contains("future-option"), "{error}");
    }

    #[test]
    fn a_file_missing_a_required_field_is_refused() {
        let text = r#"
version: 1
policy-groups:
- id: p1
  members:
  - source: group
    reference: g1
"#;
        let error = PolicyConfig::from_yaml(text).unwrap_err();
        assert!(error.contains("结构不兼容"), "{error}");
        assert!(error.contains("name"), "{error}");
        assert!(error.contains("不能导入"), "{error}");
    }

    #[test]
    fn a_file_with_an_unknown_kind_is_refused() {
        let text = r#"
version: 1
exit-groups:
- name: 香港
  kind: not-a-kind
"#;
        let error = PolicyConfig::from_yaml(text).unwrap_err();
        assert!(error.contains("结构不兼容"), "{error}");
        assert!(error.contains("不能导入"), "{error}");
    }

    #[test]
    fn a_file_whose_section_has_the_wrong_shape_is_refused() {
        let text = r#"
version: 1
rules: not-a-list
"#;
        let error = PolicyConfig::from_yaml(text).unwrap_err();
        assert!(error.contains("结构不兼容"), "{error}");
        assert!(error.contains("rules"), "{error}");
        assert!(error.contains("不能导入"), "{error}");
    }

    #[test]
    fn applying_a_configuration_replaces_what_is_in_the_database() {
        use crate::features::subscription_manager::store::SubscriptionStore;
        use std::sync::atomic::{AtomicU64, Ordering};

        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!(
            "clashhub-presets-test-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let store =
            SubscriptionStore::new(root.join("subscriptions.sqlite3"), root.join("subscribes"))
                .unwrap();

        // Something is in the database already.
        let mut old_group = exit_group();
        old_group.id = "old".to_string();
        old_group.name = "旧分组".to_string();
        crate::features::node_groups::store::save(&store, &old_group).unwrap();
        let mut old_policy = policy_group();
        old_policy.id = "old".to_string();
        old_policy.name = "旧策略".to_string();
        old_policy.members = vec![PolicyMember::Group {
            id: "old".to_string(),
        }];
        crate::features::policy_groups::store::save(&store, &old_policy).unwrap();
        let mut old_rule = rule();
        old_rule.id = "old".to_string();
        old_rule.target = "old".to_string();
        crate::features::routing_rules::store::save(&store, &old_rule).unwrap();

        // A configuration is applied over it.
        let config = config();
        let resolved = config.resolve(&[]);
        apply_to_store(
            &store,
            &resolved.exit_groups,
            &resolved.policy_groups,
            &resolved.rules,
        )
        .unwrap();

        let groups = crate::features::node_groups::store::load(&store).unwrap();
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].id, "g1");
        let policies = crate::features::policy_groups::store::load(&store).unwrap();
        assert_eq!(policies.len(), 1);
        assert_eq!(policies[0].id, "p1");
        let rules = crate::features::routing_rules::store::load(&store).unwrap();
        assert_eq!(rules.len(), 1);
        assert_eq!(rules[0].id, "r1");
        // The rule points at the policy group, and the policy group at the exit
        // group, so the references still hold.
        assert_eq!(rules[0].target, policies[0].id);
        assert_eq!(policies[0].members[0].reference(), groups[0].id);

        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn applying_a_configuration_keeps_the_built_in_groups() {
        use crate::features::subscription_manager::store::SubscriptionStore;
        use std::sync::atomic::{AtomicU64, Ordering};

        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!(
            "clashhub-presets-builtin-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let store =
            SubscriptionStore::new(root.join("subscriptions.sqlite3"), root.join("subscribes"))
                .unwrap();

        // The program keeps two groups of its own in the database.
        let mut default_group = policy_group();
        default_group.id = crate::features::policy_groups::DEFAULT_GROUP_ID.to_string();
        default_group.name = crate::features::policy_groups::DEFAULT_GROUP_NAME.to_string();
        default_group.members = vec![PolicyMember::Group {
            id: "old".to_string(),
        }];
        crate::features::policy_groups::store::save(&store, &default_group).unwrap();
        let mut fallback = policy_group();
        fallback.id = crate::features::node_groups::FALLBACK_EXIT_ID.to_string();
        fallback.name = crate::features::node_groups::FALLBACK_EXIT_NAME.to_string();
        fallback.members = vec![PolicyMember::Group {
            id: crate::features::policy_groups::DEFAULT_GROUP_ID.to_string(),
        }];
        crate::features::policy_groups::store::save(&store, &fallback).unwrap();
        // A group of the user, which the configuration replaces.
        let mut old_policy = policy_group();
        old_policy.id = "old".to_string();
        old_policy.name = "旧策略".to_string();
        crate::features::policy_groups::store::save(&store, &old_policy).unwrap();

        // The configuration carries its own versions of the two built-in
        // groups; they must not replace the ones of the program.
        let mut config = config();
        let mut impostor_default = policy_group();
        impostor_default.id = crate::features::policy_groups::DEFAULT_GROUP_ID.to_string();
        impostor_default.name = "冒牌的默认节点".to_string();
        let mut impostor_fallback = policy_group();
        impostor_fallback.id = crate::features::node_groups::FALLBACK_EXIT_ID.to_string();
        impostor_fallback.name = "冒牌的漏网之鱼".to_string();
        config
            .policy_groups
            .push(PolicyGroupFile::capture(&impostor_default, &HashMap::new()));
        config.policy_groups.push(PolicyGroupFile::capture(
            &impostor_fallback,
            &HashMap::new(),
        ));
        let resolved = config.resolve(&[]);

        // What the core is asked about is what is written.
        let (policies, fallback_after) = after_apply(&store, &resolved.policy_groups).unwrap();
        assert_eq!(policies.len(), 2, "{policies:?}");
        assert_eq!(
            policies[0].id,
            crate::features::policy_groups::DEFAULT_GROUP_ID
        );
        assert_eq!(
            policies[0].name,
            crate::features::policy_groups::DEFAULT_GROUP_NAME
        );
        assert_eq!(policies[1].id, "p1");
        assert_eq!(
            fallback_after.as_ref().map(|group| group.name.as_str()),
            Some(crate::features::node_groups::FALLBACK_EXIT_NAME)
        );

        apply_to_store(
            &store,
            &resolved.exit_groups,
            &resolved.policy_groups,
            &resolved.rules,
        )
        .unwrap();

        let policies = crate::features::policy_groups::store::load(&store).unwrap();
        // The built-in groups are still there, as the program made them, and
        // the group of the user is replaced by the one of the configuration.
        assert_eq!(policies.len(), 3, "{policies:?}");
        let default_after = policies
            .iter()
            .find(|group| group.id == crate::features::policy_groups::DEFAULT_GROUP_ID)
            .expect("默认节点还在");
        assert_eq!(
            default_after.name,
            crate::features::policy_groups::DEFAULT_GROUP_NAME
        );
        assert_eq!(default_after.members, default_group.members);
        let fallback_after = policies
            .iter()
            .find(|group| group.id == crate::features::node_groups::FALLBACK_EXIT_ID)
            .expect("漏网之鱼还在");
        assert_eq!(
            fallback_after.name,
            crate::features::node_groups::FALLBACK_EXIT_NAME
        );
        assert_eq!(fallback_after.members, fallback.members);
        assert!(policies.iter().any(|group| group.id == "p1"));
        assert!(!policies.iter().any(|group| group.id == "old"));

        let _ = std::fs::remove_dir_all(root);
    }
}
