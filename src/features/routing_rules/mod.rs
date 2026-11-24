//! Routing rules: which traffic goes through which policy group.
//!
//! A rule matches a request and sends it to a proxy group. The rule format is
//! the one mihomo knows; see <https://wiki.metacubex.one/config/rules/>.
//! A rule reads `TYPE,VALUE,TARGET`, where `TARGET` is the name of a proxy
//! group: one of the user's policy groups, or the core's own `DIRECT` and
//! `REJECT`.
//!
//! The rules are matched from the top down, so the order the user arranges
//! them in is the order they are tried in.
//!
//! A rule of the kind 规则集 ✓ points at a **rule set** ✓: a list of domains
//! or addresses the core keeps up to date ✓. The settings of the set ✓ (where
//! it comes from ✓, what is in it ✓, how often it is updated ✓) belong to the
//! rule ✓, so the program writes them into the runtime configuration ✓.
//!
//! A rule about the **target address** ✓ can carry the extra parameters of
//! the core ✓ (`no-resolve` ✓ and `src` ✓).

pub mod store;

use serde::{Deserialize, Serialize};

use crate::features::node_groups::generate_id;

/// The name the core knows the direct connection by.
pub const DIRECT: &str = "DIRECT";

/// The name the core knows the rejecting connection by.
pub const REJECT: &str = "REJECT";

/// Where a rule set comes from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RuleSetKind {
    /// The set is downloaded from an address.
    #[default]
    Http,
    /// The set is a file on this computer.
    File,
    /// The set is written in the rule itself.
    Inline,
}

impl RuleSetKind {
    /// Every kind, in the order the page offers them.
    pub const ALL: [Self; 3] = [Self::Http, Self::File, Self::Inline];

    /// The label shown in the page.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Http => "下载",
            Self::File => "本地文件",
            Self::Inline => "写在规则里",
        }
    }

    /// The name mihomo knows the kind by.
    pub const fn config_name(self) -> &'static str {
        match self {
            Self::Http => "http",
            Self::File => "file",
            Self::Inline => "inline",
        }
    }

    /// Whether the kind needs the address of the set.
    pub const fn needs_url(self) -> bool {
        matches!(self, Self::Http)
    }
}

/// What the entries of a rule set are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RuleSetBehavior {
    /// Domains and addresses, in the format of a rule.
    #[default]
    Classical,
    /// Domains only.
    Domain,
    /// Addresses only.
    IpCidr,
}

impl RuleSetBehavior {
    /// Every behavior, in the order the page offers them.
    pub const ALL: [Self; 3] = [Self::Classical, Self::Domain, Self::IpCidr];

    /// The label shown in the page.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Classical => "域名和地址",
            Self::Domain => "只有域名",
            Self::IpCidr => "只有地址",
        }
    }

    /// The name mihomo knows the behavior by.
    pub const fn config_name(self) -> &'static str {
        match self {
            Self::Classical => "classical",
            Self::Domain => "domain",
            Self::IpCidr => "ipcidr",
        }
    }
}

/// The format of the file of a rule set.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RuleSetFormat {
    /// A YAML file of rules.
    #[default]
    Yaml,
    /// A text file, one rule per line.
    Text,
    /// The binary form of the core.
    Mrs,
}

impl RuleSetFormat {
    /// Every format, in the order the page offers them.
    pub const ALL: [Self; 3] = [Self::Yaml, Self::Text, Self::Mrs];

    /// The label shown in the page.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Yaml => "YAML",
            Self::Text => "文本",
            Self::Mrs => "MRS",
        }
    }

    /// The name mihomo knows the format by.
    pub const fn config_name(self) -> &'static str {
        match self {
            Self::Yaml => "yaml",
            Self::Text => "text",
            Self::Mrs => "mrs",
        }
    }
}

/// The settings of a rule set.
///
/// The name of the set is the content of the rule that points at it ✓, so it
/// is not part of these settings ✓.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleSet {
    /// Where the set comes from.
    #[serde(default)]
    pub kind: RuleSetKind,
    /// The address the set is downloaded from.
    #[serde(default)]
    pub url: String,
    /// What the entries of the set are.
    #[serde(default)]
    pub behavior: RuleSetBehavior,
    /// The format of the file of the set.
    #[serde(default)]
    pub format: RuleSetFormat,
    /// How often the set is updated, in seconds; `0` turns the update off.
    #[serde(default)]
    pub interval: u64,
    /// Where the file of the set is kept; empty lets the core decide.
    #[serde(default)]
    pub path: String,
    /// The content of the set, one rule per line (only for a set that is
    /// written in the rule itself).
    #[serde(default)]
    pub payload: String,
}

impl RuleSet {
    /// Checks the settings of a set before a rule is saved.
    pub fn validate(&self) -> Result<(), String> {
        if self.kind.needs_url() && self.url.trim().is_empty() {
            return Err("规则集的下载地址不能为空".to_string());
        }
        if self.kind == RuleSetKind::Inline && self.payload.trim().is_empty() {
            return Err("规则集的内容不能为空".to_string());
        }
        if !self.path_inside_the_data_directory() {
            return Err("规则集的路径要在内核的数据目录里（用相对路径）".to_string());
        }
        Ok(())
    }

    /// Whether the file of the set is inside the data directory of the core.
    ///
    /// The core only reads the file of a set from its own directory ✓ (the one
    /// the `-d` ✓ gives it), so the path has to be a relative one ✓ that does
    /// not climb out ✓. An empty path ✓ is fine ✓: the core names the file
    /// after the address ✓ and puts it there ✓.
    pub fn path_inside_the_data_directory(&self) -> bool {
        let path = self.path.trim();
        if path.is_empty() {
            return true;
        }
        if path.starts_with('/') || path.starts_with('~') {
            return false;
        }
        !path.split('/').any(|part| part == "..")
    }
}

/// What a rule matches.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RuleKind {
    /// The whole domain.
    #[default]
    Domain,
    /// The end of a domain, e.g. `google.com`.
    DomainSuffix,
    /// A part of the domain.
    DomainKeyword,
    /// The domain as a wildcard, e.g. `*.google.com`.
    DomainWildcard,
    /// The domain as a regular expression.
    DomainRegex,
    /// A set of domains from the GeoSite data.
    Geosite,
    /// A range of IP addresses.
    IpCidr,
    /// A range of IP addresses by their end, e.g. `8.8.8.0/24`.
    IpSuffix,
    /// The autonomous system an IP address belongs to.
    IpAsn,
    /// The country an IP address belongs to.
    Geoip,
    /// A range of source IP addresses.
    SrcIpCidr,
    /// A range of source IP addresses by their end.
    SrcIpSuffix,
    /// The autonomous system a source IP address belongs to.
    SrcIpAsn,
    /// The country a source IP address belongs to.
    SrcGeoip,
    /// The port the request goes to.
    DstPort,
    /// The port the request comes from.
    SrcPort,
    /// The port the request comes in on.
    InPort,
    /// The type of the listener the request comes in on.
    InType,
    /// The name of the listener the request comes in on.
    InName,
    /// The user of the listener the request comes in on.
    InUser,
    /// The name a `rematch` outbound gave the connection.
    RematchName,
    /// The name of the process that made the request.
    ProcessName,
    /// The name of the process as a wildcard.
    ProcessNameWildcard,
    /// The name of the process as a regular expression.
    ProcessNameRegex,
    /// The whole path of the process that made the request.
    ProcessPath,
    /// The path of the process as a wildcard.
    ProcessPathWildcard,
    /// The path of the process as a regular expression.
    ProcessPathRegex,
    /// The user id of the process that made the request.
    Uid,
    /// The network the request uses: `tcp` or `udp`.
    Network,
    /// The DSCP mark of the request.
    Dscp,
    /// A set of domains or addresses from a rule set.
    ///
    /// The rule set itself is written in the configuration of the core, under
    /// `rule-providers`, and the core fetches it.
    RuleSet,
    /// Every request. It has no content.
    Match,
}

/// The group of traffic a rule kind matches.
///
/// The kinds are shown in groups, so the list stays readable once there are
/// more than a handful of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleGroup {
    /// What the request is going to.
    Domain,
    /// Where the request is going.
    Ip,
    /// Where the request comes from.
    SourceIp,
    /// Which port is used.
    Port,
    /// Which listener the request comes in on.
    Inbound,
    /// Which process made the request.
    Process,
    /// Everything else.
    Other,
}

impl RuleGroup {
    /// Every group, in the order the page shows them.
    pub const ALL: [Self; 7] = [
        Self::Domain,
        Self::Ip,
        Self::SourceIp,
        Self::Port,
        Self::Inbound,
        Self::Process,
        Self::Other,
    ];

    /// The title of the group.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Domain => "域名",
            Self::Ip => "IP",
            Self::SourceIp => "来源 IP",
            Self::Port => "端口",
            Self::Inbound => "入站",
            Self::Process => "进程",
            Self::Other => "其它",
        }
    }
}

impl RuleKind {
    /// Every kind, in the order the page offers them.
    ///
    /// The kinds of one group are next to each other, so the page can show a
    /// title whenever the group changes.
    pub const ALL: [Self; 32] = [
        // 域名
        Self::Domain,
        Self::DomainSuffix,
        Self::DomainKeyword,
        Self::DomainWildcard,
        Self::DomainRegex,
        Self::Geosite,
        // IP
        Self::IpCidr,
        Self::IpSuffix,
        Self::IpAsn,
        Self::Geoip,
        // 来源 IP
        Self::SrcIpCidr,
        Self::SrcIpSuffix,
        Self::SrcIpAsn,
        Self::SrcGeoip,
        // 端口
        Self::DstPort,
        Self::SrcPort,
        Self::InPort,
        // 入站
        Self::InType,
        Self::InName,
        Self::InUser,
        Self::RematchName,
        // 进程
        Self::ProcessName,
        Self::ProcessNameWildcard,
        Self::ProcessNameRegex,
        Self::ProcessPath,
        Self::ProcessPathWildcard,
        Self::ProcessPathRegex,
        // 其它
        Self::Uid,
        Self::Network,
        Self::Dscp,
        Self::RuleSet,
        Self::Match,
    ];

    /// The group the kind belongs to.
    pub const fn group(self) -> RuleGroup {
        match self {
            Self::Domain
            | Self::DomainSuffix
            | Self::DomainKeyword
            | Self::DomainWildcard
            | Self::DomainRegex
            | Self::Geosite => RuleGroup::Domain,
            Self::IpCidr | Self::IpSuffix | Self::IpAsn | Self::Geoip => RuleGroup::Ip,
            Self::SrcIpCidr | Self::SrcIpSuffix | Self::SrcIpAsn | Self::SrcGeoip => {
                RuleGroup::SourceIp
            }
            Self::DstPort | Self::SrcPort | Self::InPort => RuleGroup::Port,
            Self::InType | Self::InName | Self::InUser | Self::RematchName => RuleGroup::Inbound,
            Self::ProcessName
            | Self::ProcessNameWildcard
            | Self::ProcessNameRegex
            | Self::ProcessPath
            | Self::ProcessPathWildcard
            | Self::ProcessPathRegex => RuleGroup::Process,
            Self::Uid | Self::Network | Self::Dscp | Self::RuleSet | Self::Match => {
                RuleGroup::Other
            }
        }
    }

    /// The name mihomo knows the kind by.
    pub const fn config_name(self) -> &'static str {
        match self {
            Self::Domain => "DOMAIN",
            Self::DomainSuffix => "DOMAIN-SUFFIX",
            Self::DomainKeyword => "DOMAIN-KEYWORD",
            Self::DomainWildcard => "DOMAIN-WILDCARD",
            Self::DomainRegex => "DOMAIN-REGEX",
            Self::Geosite => "GEOSITE",
            Self::IpCidr => "IP-CIDR",
            Self::IpSuffix => "IP-SUFFIX",
            Self::IpAsn => "IP-ASN",
            Self::Geoip => "GEOIP",
            Self::SrcIpCidr => "SRC-IP-CIDR",
            Self::SrcIpSuffix => "SRC-IP-SUFFIX",
            Self::SrcIpAsn => "SRC-IP-ASN",
            Self::SrcGeoip => "SRC-GEOIP",
            Self::DstPort => "DST-PORT",
            Self::SrcPort => "SRC-PORT",
            Self::InPort => "IN-PORT",
            Self::InType => "IN-TYPE",
            Self::InName => "IN-NAME",
            Self::InUser => "IN-USER",
            Self::RematchName => "REMATCH-NAME",
            Self::ProcessName => "PROCESS-NAME",
            Self::ProcessNameWildcard => "PROCESS-NAME-WILDCARD",
            Self::ProcessNameRegex => "PROCESS-NAME-REGEX",
            Self::ProcessPath => "PROCESS-PATH",
            Self::ProcessPathWildcard => "PROCESS-PATH-WILDCARD",
            Self::ProcessPathRegex => "PROCESS-PATH-REGEX",
            Self::Uid => "UID",
            Self::Network => "NETWORK",
            Self::Dscp => "DSCP",
            Self::RuleSet => "RULE-SET",
            Self::Match => "MATCH",
        }
    }

    /// The label shown in the page.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Domain => "完整域名",
            Self::DomainSuffix => "域名后缀",
            Self::DomainKeyword => "域名关键字",
            Self::DomainWildcard => "域名通配符",
            Self::DomainRegex => "域名正则",
            Self::Geosite => "GeoSite 集合",
            Self::IpCidr => "IP 网段",
            Self::IpSuffix => "IP 后缀",
            Self::IpAsn => "IP 所属 ASN",
            Self::Geoip => "国家代码",
            Self::SrcIpCidr => "来源 IP 网段",
            Self::SrcIpSuffix => "来源 IP 后缀",
            Self::SrcIpAsn => "来源 IP 所属 ASN",
            Self::SrcGeoip => "来源国家代码",
            Self::DstPort => "目标端口",
            Self::SrcPort => "来源端口",
            Self::InPort => "入站端口",
            Self::InType => "入站类型",
            Self::InName => "入站名称",
            Self::InUser => "入站用户名",
            Self::RematchName => "重匹配名称",
            Self::ProcessName => "进程名",
            Self::ProcessNameWildcard => "进程名通配符",
            Self::ProcessNameRegex => "进程名正则",
            Self::ProcessPath => "进程路径",
            Self::ProcessPathWildcard => "进程路径通配符",
            Self::ProcessPathRegex => "进程路径正则",
            Self::Uid => "用户 ID",
            Self::Network => "网络协议",
            Self::Dscp => "DSCP 标记",
            Self::RuleSet => "规则集",
            Self::Match => "匹配所有",
        }
    }

    /// A hint of what the content of this kind looks like.
    pub const fn value_hint(self) -> &'static str {
        match self {
            Self::Domain => "例如 www.example.com",
            Self::DomainSuffix => "例如 example.com",
            Self::DomainKeyword => "例如 example",
            Self::DomainWildcard => "例如 *.example.com",
            Self::DomainRegex => "例如 ^abc.*\\.com$",
            Self::Geosite => "例如 youtube",
            Self::IpCidr => "例如 192.168.0.0/16",
            Self::IpSuffix => "例如 8.8.8.0/24",
            Self::IpAsn => "例如 13335",
            Self::Geoip => "例如 CN",
            Self::SrcIpCidr => "例如 192.168.1.0/24",
            Self::SrcIpSuffix => "例如 192.168.1.0/8",
            Self::SrcIpAsn => "例如 9808",
            Self::SrcGeoip => "例如 CN",
            Self::DstPort => "例如 443 或 80,443",
            Self::SrcPort => "例如 7890",
            Self::InPort => "例如 7890",
            Self::InType => "例如 socks 或 http",
            Self::InName => "例如 ss",
            Self::InUser => "例如 mihomo",
            Self::RematchName => "例如 rematch1",
            Self::ProcessName => "例如 curl",
            Self::ProcessNameWildcard => "例如 *telegram*",
            Self::ProcessNameRegex => "例如 ^curl$",
            Self::ProcessPath => "例如 /usr/bin/curl",
            Self::ProcessPathWildcard => "例如 /usr/*/curl",
            Self::ProcessPathRegex => "例如 .*bin/curl",
            Self::Uid => "例如 1001",
            Self::Network => "例如 tcp",
            Self::Dscp => "例如 4",
            Self::RuleSet => "例如 hk-media（规则集的名字）",
            Self::Match => "",
        }
    }

    /// Whether the rule has content to fill in.
    ///
    /// `MATCH` matches every request, so it needs nothing.
    pub const fn needs_value(self) -> bool {
        !matches!(self, Self::Match)
    }

    /// Whether the rule is about the target address.
    ///
    /// Only the rules about the target address carry the extra parameters of
    /// the core (`no-resolve` and `src`); the rules about the source address
    /// are about it already.
    pub const fn is_target_address(self) -> bool {
        matches!(
            self,
            Self::IpCidr | Self::IpSuffix | Self::IpAsn | Self::Geoip | Self::RuleSet
        )
    }

    /// The texts a search for this kind matches.
    ///
    /// The Chinese label, the name the core knows the kind by (`IP-ASN`) and
    /// the group the kind is in. The core's name matters: it is the name the
    /// rule format uses, so it is what someone reading the documentation
    /// would type.
    pub fn search_texts(self) -> [&'static str; 3] {
        [self.label(), self.config_name(), self.group().label()]
    }
}

/// A rule that sends the traffic it matches to a proxy group.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoutingRule {
    /// A stable identifier, so editing a rule does not break it.
    #[serde(default)]
    pub id: String,
    /// What the rule matches.
    #[serde(default)]
    pub kind: RuleKind,
    /// What the rule matches, e.g. a domain. Empty for `MATCH`.
    #[serde(default)]
    pub value: String,
    /// The proxy group the matched traffic goes to: the id of a policy group,
    /// or `DIRECT` or `REJECT`.
    #[serde(default)]
    pub target: String,
    /// A disabled rule stays in the list but is not written to the runtime
    /// configuration.
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    /// The rule does not resolve the domain to an address before it matches.
    ///
    /// The core writes `no-resolve` after the target of such a rule, so the
    /// traffic that has no address of its own is not looked up.
    #[serde(default)]
    pub no_resolve: bool,
    /// The rule matches the source address instead of the target address.
    ///
    /// The core writes `src` after the target of such a rule.
    #[serde(default)]
    pub src: bool,
    /// The settings of the rule set the rule points at.
    ///
    /// Only the rules of the kind 规则集 have one.
    ///
    /// The setting is left out when there is none ✓, so a file of a
    /// configuration ✓ does not carry an empty field for every rule ✓.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule_set: Option<RuleSet>,
    /// The order the user arranged the rules in. The top rule is tried first.
    #[serde(default)]
    pub position: i64,
}

fn default_enabled() -> bool {
    true
}

impl RoutingRule {
    /// A new rule with a fresh identifier.
    pub fn new(kind: RuleKind, target: String) -> Self {
        Self {
            id: generate_id(),
            kind,
            value: String::new(),
            target,
            enabled: true,
            no_resolve: false,
            src: false,
            rule_set: None,
            position: 0,
        }
    }

    /// Whether the rule sends everything to one target.
    ///
    /// Such a rule matches every request, so it makes the rules below it
    /// unreachable.
    pub fn is_catch_all(&self) -> bool {
        self.kind == RuleKind::Match
    }
}

/// The page's state for the rules.
#[derive(Clone, Debug, Default)]
pub struct RoutingRulesState {
    /// The rules, in the order they are tried in.
    pub rules: Vec<RoutingRule>,
    /// Why the rules could not be read, written or validated.
    pub error: Option<String>,
    /// Where the dragged rule would be dropped.
    pub drag_target: Option<usize>,
    /// Which rule is being dragged ✓.
    ///
    /// The line that shows where it goes ✓ is drawn between the cards ✓, so
    /// the place of the dragged rule matters ✓.
    pub drag_index: Option<usize>,
}

/// Checks a rule before it is saved.
pub fn validate(rule: &RoutingRule) -> Result<(), String> {
    if rule.kind.needs_value() && rule.value.trim().is_empty() {
        return Err("匹配内容不能为空".to_string());
    }
    if rule.target.trim().is_empty() {
        return Err("请选择目标策略组".to_string());
    }
    if rule.kind == RuleKind::RuleSet {
        let Some(set) = rule.rule_set.as_ref() else {
            return Err("规则集要填它的设置".to_string());
        };
        set.validate()?;
    }
    Ok(())
}

/// The rule as the core reads it: `TYPE,VALUE,TARGET`.
///
/// `MATCH` has no content, so it reads `MATCH,TARGET`. A rule about the
/// target address reads `TYPE,VALUE,TARGET,no-resolve,src`.
pub fn config_line(rule: &RoutingRule) -> String {
    let mut line = if rule.kind.needs_value() {
        format!(
            "{},{},{}",
            rule.kind.config_name(),
            rule.value.trim(),
            rule.target.trim()
        )
    } else {
        format!("{},{}", rule.kind.config_name(), rule.target.trim())
    };
    if rule.no_resolve {
        line.push_str(",no-resolve");
    }
    if rule.src {
        line.push_str(",src");
    }
    line
}

/// Moves a rule to another place in the order.
///
/// The rules are numbered from zero; the moved rule takes the place of the
/// rule that was there and the others move one step.
pub fn move_rule(rules: &mut Vec<RoutingRule>, id: &str, target: usize) -> Result<(), String> {
    let Some(index) = rules.iter().position(|rule| rule.id == id) else {
        return Err("未找到该规则".to_string());
    };
    let target = target.min(rules.len().saturating_sub(1));
    if index == target {
        return Ok(());
    }
    let rule = rules.remove(index);
    rules.insert(target, rule);
    for (position, rule) in rules.iter_mut().enumerate() {
        rule.position = position as i64;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(kind: RuleKind, value: &str, target: &str) -> RoutingRule {
        RoutingRule {
            no_resolve: false,
            src: false,
            rule_set: None,
            id: "r1".to_string(),
            kind,
            value: value.to_string(),
            target: target.to_string(),
            enabled: true,
            position: 0,
        }
    }

    #[test]
    fn a_rule_reads_as_the_core_expects() {
        let rule = rule(RuleKind::DomainSuffix, "google.com", "我的策略");
        assert_eq!(config_line(&rule), "DOMAIN-SUFFIX,google.com,我的策略");
    }

    #[test]
    fn a_match_rule_has_no_content() {
        let rule = rule(RuleKind::Match, "", "兜底");
        assert_eq!(config_line(&rule), "MATCH,兜底");
    }

    #[test]
    fn the_content_is_trimmed() {
        let rule = rule(RuleKind::Domain, "  example.com  ", "  我的策略  ");
        assert_eq!(config_line(&rule), "DOMAIN,example.com,我的策略");
    }

    #[test]
    fn a_rule_about_the_target_address_carries_the_extra_parameters() {
        let mut rule = rule(RuleKind::Geoip, "jp", "日本网站");
        assert_eq!(config_line(&rule), "GEOIP,jp,日本网站");
        rule.no_resolve = true;
        assert_eq!(config_line(&rule), "GEOIP,jp,日本网站,no-resolve");
        rule.src = true;
        assert_eq!(config_line(&rule), "GEOIP,jp,日本网站,no-resolve,src");
        // Only the rules about the target address have them.
        assert!(RuleKind::Geoip.is_target_address());
        assert!(RuleKind::IpCidr.is_target_address());
        assert!(RuleKind::IpSuffix.is_target_address());
        assert!(RuleKind::IpAsn.is_target_address());
        assert!(RuleKind::RuleSet.is_target_address());
        assert!(!RuleKind::Domain.is_target_address());
        assert!(!RuleKind::DstPort.is_target_address());
    }

    #[test]
    fn the_path_of_a_rule_set_has_to_be_inside_the_data_directory() {
        let mut set = RuleSet {
            kind: RuleSetKind::Http,
            url: "https://example.com/a.txt".to_string(),
            behavior: RuleSetBehavior::Classical,
            format: RuleSetFormat::Text,
            interval: 86400,
            path: String::new(),
            payload: String::new(),
        };
        assert!(set.validate().is_ok(), "an empty path is fine");
        set.path = "./ruleset/a.txt".to_string();
        assert!(set.validate().is_ok());
        set.path = "/tmp/a.txt".to_string();
        assert!(set.validate().unwrap_err().contains("数据目录"));
        set.path = "../a.txt".to_string();
        assert!(set.validate().is_err());
    }

    #[test]
    fn a_rule_of_a_rule_set_needs_the_settings_of_the_set() {
        let mut rule = rule(RuleKind::RuleSet, "hk-media", "华语媒体");
        assert!(validate(&rule).unwrap_err().contains("规则集"));
        rule.rule_set = Some(RuleSet {
            kind: RuleSetKind::Http,
            url: String::new(),
            behavior: RuleSetBehavior::Classical,
            format: RuleSetFormat::Text,
            interval: 86400,
            path: String::new(),
            payload: String::new(),
        });
        assert!(validate(&rule).unwrap_err().contains("下载地址"));
        rule.rule_set.as_mut().unwrap().url = "https://example.com/a.txt".to_string();
        assert!(validate(&rule).is_ok());
    }

    #[test]
    fn validation_needs_a_content_and_a_target() {
        let mut rule = rule(RuleKind::Domain, "example.com", "我的策略");
        assert!(validate(&rule).is_ok());
        rule.value = "  ".to_string();
        assert!(validate(&rule).unwrap_err().contains("内容"));
        rule.value = "example.com".to_string();
        rule.target = String::new();
        assert!(validate(&rule).unwrap_err().contains("目标"));
    }

    #[test]
    fn a_match_rule_needs_no_content() {
        let rule = rule(RuleKind::Match, "", "兜底");
        assert!(validate(&rule).is_ok());
    }

    #[test]
    fn every_kind_has_a_label_and_a_name() {
        for kind in RuleKind::ALL {
            assert!(!kind.label().is_empty());
            assert!(!kind.config_name().is_empty());
            assert_eq!(kind.config_name(), kind.config_name().to_uppercase());
        }
    }

    #[test]
    fn the_names_of_the_kinds_are_unique() {
        let mut names: Vec<&str> = RuleKind::ALL
            .iter()
            .map(|kind| kind.config_name())
            .collect();
        names.sort_unstable();
        let count = names.len();
        names.dedup();
        assert_eq!(names.len(), count, "two kinds share a name");
    }

    #[test]
    fn the_kinds_of_one_group_are_next_to_each_other() {
        // The page shows a title whenever the group changes, so the kinds of
        // one group have to be together.
        let kinds: Vec<RuleKind> = RuleKind::ALL.to_vec();
        // The number of blocks of equal groups.
        let mut blocks = 1;
        for pair in kinds.windows(2) {
            if pair[0].group() != pair[1].group() {
                blocks += 1;
            }
        }
        assert_eq!(
            blocks,
            RuleGroup::ALL.len(),
            "the kinds of a group are split up"
        );
        // Every group of the page has a kind.
        for group in RuleGroup::ALL {
            assert!(
                kinds.iter().any(|kind| kind.group() == group),
                "the group {} has no kind",
                group.label()
            );
        }
    }

    #[test]
    fn the_kinds_the_core_knows_are_all_there() {
        // The kinds mihomo reads in the simple `TYPE,VALUE,TARGET` form. A
        // kind that is missing here is a kind the page cannot offer.
        let expected = [
            "DOMAIN",
            "DOMAIN-SUFFIX",
            "DOMAIN-KEYWORD",
            "DOMAIN-WILDCARD",
            "DOMAIN-REGEX",
            "GEOSITE",
            "IP-CIDR",
            "IP-SUFFIX",
            "IP-ASN",
            "GEOIP",
            "SRC-IP-CIDR",
            "SRC-IP-SUFFIX",
            "SRC-IP-ASN",
            "SRC-GEOIP",
            "DST-PORT",
            "SRC-PORT",
            "IN-PORT",
            "IN-TYPE",
            "IN-NAME",
            "IN-USER",
            "REMATCH-NAME",
            "PROCESS-NAME",
            "PROCESS-NAME-WILDCARD",
            "PROCESS-NAME-REGEX",
            "PROCESS-PATH",
            "PROCESS-PATH-WILDCARD",
            "PROCESS-PATH-REGEX",
            "UID",
            "NETWORK",
            "DSCP",
            "MATCH",
        ];
        for name in expected {
            assert!(
                RuleKind::ALL.iter().any(|kind| kind.config_name() == name),
                "the kind {name} is missing"
            );
        }
    }

    #[test]
    fn a_kind_that_needs_content_says_what_it_looks_like() {
        for kind in RuleKind::ALL {
            if kind.needs_value() {
                assert!(
                    !kind.value_hint().is_empty(),
                    "{} has no hint",
                    kind.config_name()
                );
            }
        }
    }

    #[test]
    fn a_kind_is_found_by_its_name_the_core_knows() {
        // Someone reading the rule format would type the name the core uses.
        for kind in RuleKind::ALL {
            let texts = kind.search_texts();
            assert!(
                texts.contains(&kind.config_name()),
                "{} does not carry its own name",
                kind.config_name()
            );
        }
        let matched: Vec<RuleKind> = RuleKind::ALL
            .iter()
            .copied()
            .filter(|kind| {
                kind.search_texts()
                    .iter()
                    .any(|text| text.eq_ignore_ascii_case("IP-ASN"))
            })
            .collect();
        assert_eq!(matched, [RuleKind::IpAsn]);
    }

    #[test]
    fn a_kind_is_found_by_its_group() {
        let matched: Vec<RuleKind> = RuleKind::ALL
            .iter()
            .copied()
            .filter(|kind| {
                kind.search_texts()
                    .iter()
                    .any(|text| text.eq_ignore_ascii_case("进程"))
            })
            .collect();
        assert!(!matched.is_empty());
        for kind in matched {
            assert_eq!(kind.group(), RuleGroup::Process);
        }
    }

    #[test]
    fn moving_a_rule_renumbers_the_others() {
        let mut rules = vec![
            rule(RuleKind::Domain, "a", "t"),
            rule(RuleKind::Domain, "b", "t"),
            rule(RuleKind::Domain, "c", "t"),
        ];
        rules[0].id = "a".to_string();
        rules[1].id = "b".to_string();
        rules[2].id = "c".to_string();
        move_rule(&mut rules, "a", 2).unwrap();
        let values: Vec<&str> = rules.iter().map(|rule| rule.value.as_str()).collect();
        assert_eq!(values, ["b", "c", "a"]);
        let positions: Vec<i64> = rules.iter().map(|rule| rule.position).collect();
        assert_eq!(positions, [0, 1, 2]);
    }

    #[test]
    fn moving_an_unknown_rule_is_an_error() {
        let mut rules = vec![rule(RuleKind::Domain, "a", "t")];
        assert!(move_rule(&mut rules, "nope", 0).is_err());
    }
}
