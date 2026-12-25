//! The policy a new installation starts with.
//!
//! A new installation has no groups and no rules of its own, so it starts
//! with the ones of `src/config/default_policy.yaml`. The file is in the
//! mihomo format, so it can be read as it is:
//!
//! - The `proxy-groups` give the **settings** of the groups: the name, the
//!   strategy, the health check URL, the interval, the lazy mode and the
//!   icon. The members are **not** taken from the file: the members of a
//!   policy group are the exit groups and the nodes, and those are the
//!   application's own data.
//! - The `rules` give the routing rules. A rule points at a group by its
//!   name, so the name is worked out into the id the database knows the group
//!   by.
//!
//! The two built-in groups are the application's own: 默认节点 holds the exit
//! groups and 漏网之鱼 catches the traffic that matches no rule. They are
//! skipped here.

use serde_yaml::{Mapping, Value};

use crate::features::node_groups::{GroupKind, GroupParams, FALLBACK_EXIT_ID, FALLBACK_EXIT_NAME};
use crate::features::policy_groups::{
    PolicyGroup, PolicyMember, DEFAULT_GROUP_ID, DEFAULT_GROUP_NAME,
};
use crate::features::routing_rules::{
    RoutingRule, RuleKind, RuleSet, RuleSetBehavior, RuleSetFormat, RuleSetKind, DIRECT, REJECT,
};
use crate::features::subscription_manager::store::SubscriptionStore;

/// The file the default groups and rules come from.
pub const DEFAULT_POLICY_YAML: &str = include_str!("../../config/default_policy.yaml");

/// The name of the group the traffic that matches no rule goes through.
const FALLBACK_NAME: &str = FALLBACK_EXIT_NAME;

/// The default groups, in the order the file lists them.
///
/// The members are the application's own: every group holds the built-in group
/// with the exit groups first, so the exit groups do not have to be picked one
/// by one.
pub fn groups() -> Result<Vec<PolicyGroup>, String> {
    let document = document()?;
    let list = document
        .get("proxy-groups")
        .and_then(Value::as_sequence)
        .ok_or("默认策略文件里没有 proxy-groups")?;
    let mut groups = Vec::new();
    for (position, value) in list.iter().enumerate() {
        let Some(mapping) = value.as_mapping() else {
            continue;
        };
        let Some(name) = text(mapping, "name") else {
            continue;
        };
        // The two built-in groups are the application's own.
        if name == DEFAULT_GROUP_NAME || name == FALLBACK_NAME {
            continue;
        }
        let mut group = PolicyGroup::new(name);
        group.position = position as i64;
        group.kind = kind(text(mapping, "type").as_deref());
        group.params = params(mapping);
        group.icon = text(mapping, "icon");
        // The proxy the group points at when the core starts ✓; the file does
        // not say it for most groups ✓, and then the core picks the first one ✓.
        group.default_selected = text(mapping, "default-selected");
        group.members = vec![PolicyMember::Group {
            id: DEFAULT_GROUP_ID.to_string(),
        }];
        groups.push(group);
    }
    Ok(groups)
}

/// The icon of a built-in group, from the file.
///
/// The two built-in groups are the program's own ✓, so they are not in the
/// list the file seeds ✓; their icon is read from the file anyway ✓.
pub fn builtin_icon(name: &str) -> Option<String> {
    let document = document().ok()?;
    let list = document.get("proxy-groups")?.as_sequence()?;
    for value in list {
        let Some(mapping) = value.as_mapping() else {
            continue;
        };
        if text(mapping, "name").as_deref() == Some(name) {
            return text(mapping, "icon");
        }
    }
    None
}

/// The default rules, in the order the file lists them.
///
/// The groups are needed, because a rule points at a group by its name.
pub fn rules(groups: &[PolicyGroup]) -> Result<Vec<RoutingRule>, String> {
    let document = document()?;
    let list = document
        .get("rules")
        .and_then(Value::as_sequence)
        .ok_or("默认策略文件里没有 rules")?;
    // The rule sets the file names ✓: a rule of the kind 规则集 points at one
    // of them ✓, and its settings ✓ come from there ✓.
    let rule_sets = rule_sets(&document)?;
    let mut rules = Vec::new();
    for (position, value) in list.iter().enumerate() {
        let Some(line) = value.as_str() else {
            continue;
        };
        let fields: Vec<&str> = line.split(',').map(str::trim).collect();
        let Some(kind) = fields.first().and_then(|name| {
            RuleKind::ALL
                .iter()
                .copied()
                .find(|kind| kind.config_name() == *name)
        }) else {
            // A kind the application does not know is left out.
            continue;
        };
        // `MATCH` has no content, so the target is the second field.
        let (content, target, no_resolve, src) = if kind.needs_value() {
            (
                fields.get(1).copied().unwrap_or_default(),
                fields.get(2).copied().unwrap_or_default(),
                fields.get(3).copied() == Some("no-resolve"),
                fields.get(4).copied() == Some("src"),
            )
        } else {
            ("", fields.get(1).copied().unwrap_or_default(), false, false)
        };
        let Some(target) = target_of(target, groups) else {
            // A rule that points at a group that is not there cannot be
            // written: the core refuses to start with such a rule.
            continue;
        };
        let mut rule = RoutingRule::new(kind, target);
        rule.value = content.to_string();
        rule.no_resolve = no_resolve;
        rule.src = src;
        rule.rule_set = rule_sets.get(content.trim()).cloned();
        rule.position = position as i64;
        rules.push(rule);
    }
    Ok(rules)
}

/// The rule sets the file names, by their name.
///
/// The settings come from the `rule-providers` section of the file ✓, which
/// is in the format of the core ✓.
fn rule_sets(document: &Value) -> Result<std::collections::HashMap<String, RuleSet>, String> {
    let Some(providers) = document.get("rule-providers").and_then(Value::as_mapping) else {
        return Ok(std::collections::HashMap::new());
    };
    let mut sets = std::collections::HashMap::new();
    for (name, value) in providers {
        let Some(name) = name.as_str() else {
            continue;
        };
        let Some(mapping) = value.as_mapping() else {
            continue;
        };
        let set = RuleSet {
            kind: match mapping.get("type").and_then(Value::as_str) {
                Some("file") => RuleSetKind::File,
                Some("inline") => RuleSetKind::Inline,
                _ => RuleSetKind::Http,
            },
            url: mapping
                .get("url")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
            behavior: match mapping.get("behavior").and_then(Value::as_str) {
                Some("domain") => RuleSetBehavior::Domain,
                Some("ipcidr") => RuleSetBehavior::IpCidr,
                _ => RuleSetBehavior::Classical,
            },
            format: match mapping.get("format").and_then(Value::as_str) {
                Some("text") => RuleSetFormat::Text,
                Some("mrs") => RuleSetFormat::Mrs,
                _ => RuleSetFormat::Yaml,
            },
            interval: mapping
                .get("interval")
                .and_then(Value::as_u64)
                .unwrap_or_default(),
            path: mapping
                .get("path")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
            payload: String::new(),
        };
        sets.insert(name.to_string(), set);
    }
    Ok(sets)
}

/// The default policy as a configuration of the policy management.
///
/// The configuration is what the policy management can apply ✓: the policy
/// groups ✓, the routing rules ✓ and the rule sets the rules point at ✓.
///
/// The exit groups are part of it ✓: the ones the program ships with ✓,
/// so applying the built-in preset brings the whole default policy back ✓.
pub fn preset(
    geo: crate::features::policy_presets::GeoSettings,
) -> Result<crate::features::policy_presets::PolicyConfig, String> {
    use crate::features::policy_presets::PolicyConfig;

    let groups = groups()?;
    let rules = rules(&groups)?;
    // The exit groups the program ships with ✓: they are part of the default
    // policy ✓, so applying the built-in preset brings them back ✓.
    let exit_groups = crate::features::node_groups::preset::groups()?;
    // The built-in group 默认节点 is part of the default policy as well ✓: it
    // holds the exit groups ✓, so the configuration says what it holds ✓.
    let mut policy_groups = vec![file_of(&default_group(&exit_groups))];
    policy_groups.extend(groups.iter().map(file_of));
    Ok(PolicyConfig {
        version: crate::features::policy_presets::FILE_VERSION,
        name: crate::features::policy_presets::store::BUILTIN_NAME.to_string(),
        geo,
        // The default policy carries no DNS of its own ✓: the machine that
        // takes it has the DNS of the program already ✓.
        dns: crate::features::policy_presets::DnsSettings::default(),
        exit_groups,
        policy_groups,
        // The rule sets the rules point at ✓, in the section of their own ✓.
        rule_providers: crate::features::policy_presets::rule_providers_of(&rules),
        rules,
    })
}

/// The built-in group 默认节点, with the given exit groups as its members.
///
/// The group is the program's own ✓: it holds the exit groups ✓, so every
/// policy group reaches them through it ✓.
pub fn default_group(exit_groups: &[crate::features::node_groups::NodeGroup]) -> PolicyGroup {
    let mut group = PolicyGroup::new(DEFAULT_GROUP_NAME.to_string());
    group.id = DEFAULT_GROUP_ID.to_string();
    group.icon = builtin_icon(DEFAULT_GROUP_NAME);
    group.position = 0;
    group.members = exit_groups
        .iter()
        .map(|exit| PolicyMember::Group {
            id: exit.id.clone(),
        })
        .collect();
    group
}

/// A group of the default policy, as it is written to a file.
fn file_of(group: &PolicyGroup) -> crate::features::policy_presets::PolicyGroupFile {
    use crate::features::policy_presets::MemberFile;
    crate::features::policy_presets::PolicyGroupFile {
        id: group.id.clone(),
        name: group.name.clone(),
        kind: group.kind,
        params: group.params.clone(),
        enabled: group.enabled,
        position: group.position,
        members: group
            .members
            .iter()
            .map(|member| MemberFile {
                source: match member {
                    PolicyMember::Group { .. } => "group".to_string(),
                    PolicyMember::Node { .. } => "node".to_string(),
                },
                reference: member.reference().to_string(),
                name: None,
            })
            .collect(),
        icon: group.icon.clone(),
        default_selected: group.default_selected.clone(),
    }
}

/// Writes the default groups and rules into the database.
///
/// It only does so when the database holds nothing yet: a database with
/// groups or rules of its own is the user's, and it is left alone.
pub fn seed(store: &SubscriptionStore) -> Result<bool, String> {
    let empty = crate::features::node_groups::store::load(store)?.is_empty()
        && crate::features::policy_groups::store::load(store)?.is_empty()
        && crate::features::routing_rules::store::load(store)?.is_empty();
    if !empty {
        return Ok(false);
    }
    let groups = groups()?;
    for group in &groups {
        crate::features::policy_groups::store::save(store, group)?;
    }
    let rules = rules(&groups)?;
    for rule in &rules {
        crate::features::routing_rules::store::save(store, rule)?;
    }
    Ok(true)
}

/// The file, read as YAML.
fn document() -> Result<Value, String> {
    serde_yaml::from_str(DEFAULT_POLICY_YAML)
        .map_err(|error| format!("默认策略文件解析失败：{error}"))
}

/// The text of a field of the file.
fn text(mapping: &Mapping, key: &str) -> Option<String> {
    mapping
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

/// The strategy of a group.
fn kind(name: Option<&str>) -> GroupKind {
    name.and_then(GroupKind::from_config_name)
        .unwrap_or_default()
}

/// The parameters of a group.
fn params(mapping: &Mapping) -> GroupParams {
    let mut params = GroupParams::default();
    if let Some(url) = text(mapping, "url") {
        params.url = url;
    }
    if let Some(interval) = mapping.get("interval").and_then(Value::as_u64) {
        params.interval = interval;
    }
    if let Some(lazy) = mapping.get("lazy").and_then(Value::as_bool) {
        params.lazy = lazy;
    }
    params
}

/// The group a rule points at, by the name the file uses.
///
/// The name of a group the application knows is worked out into the id the
/// database knows the group by.
fn target_of(name: &str, groups: &[PolicyGroup]) -> Option<String> {
    match name {
        "DIRECT" | "直连" => Some(DIRECT.to_string()),
        "REJECT" | "拒绝" => Some(REJECT.to_string()),
        DEFAULT_GROUP_NAME => Some(DEFAULT_GROUP_ID.to_string()),
        FALLBACK_NAME => Some(FALLBACK_EXIT_ID.to_string()),
        other => groups
            .iter()
            .find(|group| group.name == other)
            .map(|group| group.id.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A database of its own, so the test does not touch the one of the user.
    fn temporary_store(name: &str) -> (SubscriptionStore, std::path::PathBuf) {
        let root = std::env::temp_dir().join(format!(
            "clashhub-default-policy-{}-{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("subscribes")).unwrap();
        let store =
            SubscriptionStore::new(root.join("subscriptions.sqlite3"), root.join("subscribes"))
                .unwrap();
        (store, root)
    }

    #[test]
    fn the_defaults_are_written_into_an_empty_database() {
        let (store, root) = temporary_store("seed");
        assert!(seed(&store).unwrap(), "the defaults are written");
        let groups = crate::features::policy_groups::store::load(&store).unwrap();
        assert_eq!(groups.len(), 10);
        let rules = crate::features::routing_rules::store::load(&store).unwrap();
        assert_eq!(rules.len(), 39);
        // A database that holds something already is the user's, and it is
        // left alone.
        assert!(!seed(&store).unwrap());
        assert_eq!(
            crate::features::policy_groups::store::load(&store)
                .unwrap()
                .len(),
            10
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn the_core_accepts_the_defaults() {
        let Ok(executable) = crate::features::core_manager::mihomo_path_on_this_machine() else {
            return;
        };
        let (store, root) = temporary_store("core");
        seed(&store).unwrap();
        let (inputs, problems) = crate::features::runtime_config::read_inputs(&store, 0);
        assert!(problems.is_empty(), "{problems:?}");
        // The two built-in groups are the application's own, so they are put
        // in place the way the program does it.
        let mut policies = inputs.policies.clone();
        let mut default_group = PolicyGroup::new(DEFAULT_GROUP_NAME.to_string());
        default_group.id = DEFAULT_GROUP_ID.to_string();
        policies.insert(0, default_group);
        let mut fallback = PolicyGroup::new(FALLBACK_NAME.to_string());
        fallback.id = FALLBACK_EXIT_ID.to_string();
        fallback.members = vec![PolicyMember::Group {
            id: DEFAULT_GROUP_ID.to_string(),
        }];
        let settings = crate::features::mihomo_config::MihomoSettings::from_yaml(
            crate::features::mihomo_config::DEFAULT_CONFIG_YAML,
        )
        .unwrap();
        let runtime = crate::features::runtime_config::build_runtime(
            &settings.runtime_value(),
            &inputs.profiles,
            &inputs.groups,
            &policies,
            &inputs.rules,
            Some(&fallback),
            &crate::features::runtime_config::ProviderHealthCheck::default(),
        )
        .unwrap();
        let data_dir = crate::features::core_manager::app_data_dir().unwrap();
        let result =
            crate::features::core_check::check_with_core(&executable, &data_dir, &runtime.value);
        assert!(result.is_ok(), "{:?}", result.err());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn the_default_policy_is_a_configuration_of_the_policy_management() {
        let config = preset(crate::features::policy_presets::GeoSettings::default()).unwrap();
        // The policy groups of the file ✓, plus the built-in group 默认节点 ✓.
        assert_eq!(config.policy_groups.len(), 11);
        assert!(config
            .policy_groups
            .iter()
            .any(|group| group.name == "国外AI"));
        // The rules of the file ✓, with the rule sets they point at ✓.
        assert_eq!(config.rules.len(), 39);
        let rule = config
            .rules
            .iter()
            .find(|rule| rule.kind == RuleKind::RuleSet)
            .expect("there is a rule set");
        let set = rule.rule_set.as_ref().expect("the rule set is there");
        assert_eq!(
            set.url,
            "https://ruleset.skk.moe/Clash/non_ip/stream_hk.txt"
        );
        assert_eq!(set.behavior, RuleSetBehavior::Classical);
        // The exit groups the program ships with ✓ are part of it ✓, so
        // applying the built-in preset brings the whole default policy back ✓.
        assert_eq!(config.exit_groups.len(), 33);
        assert!(config.exit_groups.iter().any(|group| group.name == "香港"));
    }

    /// The built-in preset holds the built-in group 默认节点 ✓, and that group
    /// holds every exit group ✓ — so the configuration says what the machine
    /// ends up with ✓.
    #[test]
    fn the_built_in_preset_holds_the_default_group_with_every_exit_group() {
        let config = preset(crate::features::policy_presets::GeoSettings::default()).unwrap();
        let default = config
            .policy_groups
            .iter()
            .find(|group| group.id == DEFAULT_GROUP_ID)
            .expect("the built-in group is there");
        assert_eq!(default.name, DEFAULT_GROUP_NAME);
        // The icon of the file ✓.
        assert_eq!(
            default.icon.as_deref(),
            Some("https://raw.githubusercontent.com/Koolson/Qure/master/IconSet/Color/Proxy.png")
        );
        // Every exit group is a member ✓, and nothing else ✓.
        let members: Vec<&str> = default
            .members
            .iter()
            .map(|member| member.reference.as_str())
            .collect();
        let exits: Vec<&str> = config
            .exit_groups
            .iter()
            .map(|group| group.id.as_str())
            .collect();
        assert_eq!(members, exits);
        assert_eq!(members.len(), 33);
    }

    /// The built-in group 默认节点 holds the exit groups ✓.
    #[test]
    fn the_default_group_holds_the_exit_groups() {
        let exits = crate::features::node_groups::preset::groups().unwrap();
        let group = default_group(&exits);
        assert_eq!(group.id, DEFAULT_GROUP_ID);
        assert_eq!(group.name, DEFAULT_GROUP_NAME);
        assert_eq!(group.members.len(), exits.len());
        for exit in &exits {
            assert!(
                group.members.contains(&PolicyMember::Group {
                    id: exit.id.clone()
                }),
                "{}",
                exit.name
            );
        }
    }

    #[test]
    fn the_default_groups_are_the_ones_of_the_file() {
        let groups = groups().unwrap();
        let names: Vec<&str> = groups.iter().map(|group| group.name.as_str()).collect();
        assert!(names.contains(&"国外AI"));
        assert!(names.contains(&"广告拦截"));
        assert!(names.contains(&"日本网站"));
        // The two built-in groups are the application's own.
        assert!(!names.contains(&DEFAULT_GROUP_NAME));
        assert!(!names.contains(&FALLBACK_NAME));
    }

    /// The built-in groups are the program's own ✓, so their icon comes
    /// from the file too ✓.
    #[test]
    fn the_built_in_groups_keep_the_icon_of_the_file() {
        assert_eq!(
            builtin_icon(DEFAULT_GROUP_NAME).as_deref(),
            Some("https://raw.githubusercontent.com/Koolson/Qure/master/IconSet/Color/Proxy.png")
        );
        assert_eq!(
            builtin_icon(FALLBACK_NAME).as_deref(),
            Some("https://raw.githubusercontent.com/Koolson/Qure/master/IconSet/Color/Streaming!CN.png")
        );
        // A group that is not there has no icon ✓.
        assert_eq!(builtin_icon("没有这个分组"), None);
    }

    /// Every default policy group is picked by hand ✓.
    #[test]
    fn every_default_policy_group_is_picked_by_hand() {
        for group in groups().unwrap() {
            assert_eq!(group.kind, GroupKind::Select, "{}", group.name);
        }
    }

    /// Only 国内网站 points at 直连 when the core starts ✓; the other groups
    /// do not say ✓, and then the core picks the first proxy of the group ✓.
    #[test]
    fn only_the_domestic_group_points_at_direct_by_default() {
        let groups = groups().unwrap();
        let domestic = groups
            .iter()
            .find(|group| group.name == "国内网站")
            .expect("the group is there");
        assert_eq!(domestic.default_selected.as_deref(), Some("DIRECT"));
        for group in &groups {
            if group.name == "国内网站" {
                continue;
            }
            assert_eq!(group.default_selected, None, "{}", group.name);
        }
    }

    /// The default selection is part of the built-in preset ✓, so applying it
    /// gives the groups their default again ✓.
    #[test]
    fn the_built_in_preset_carries_the_default_selection() {
        let config = preset(crate::features::policy_presets::GeoSettings::default()).unwrap();
        let domestic = config
            .policy_groups
            .iter()
            .find(|group| group.name == "国内网站")
            .expect("the group is there");
        assert_eq!(domestic.default_selected.as_deref(), Some("DIRECT"));
        let other = config
            .policy_groups
            .iter()
            .find(|group| group.name == "国外AI")
            .expect("the group is there");
        assert_eq!(other.default_selected, None);
    }

    #[test]
    fn the_members_of_a_default_group_are_generated_by_the_application() {
        let groups = groups().unwrap();
        for group in &groups {
            assert_eq!(group.members.len(), 1);
            assert_eq!(
                group.members[0],
                PolicyMember::Group {
                    id: DEFAULT_GROUP_ID.to_string()
                }
            );
        }
    }

    #[test]
    fn the_settings_of_a_group_are_taken_from_the_file() {
        let groups = groups().unwrap();
        let ai = groups
            .iter()
            .find(|group| group.name == "国外AI")
            .expect("the group is there");
        assert_eq!(ai.kind, GroupKind::Select);
        assert_eq!(ai.params.url, "https://chat.openai.com/cdn-cgi/trace");
        assert_eq!(ai.params.interval, 300);
        assert!(ai.params.lazy);
        assert_eq!(
            ai.icon.as_deref(),
            Some("https://raw.githubusercontent.com/Koolson/Qure/master/IconSet/Color/ChatGPT.png")
        );
    }

    #[test]
    fn the_default_rules_point_at_the_groups_by_their_id() {
        let groups = groups().unwrap();
        let rules = rules(&groups).unwrap();
        assert!(rules.len() > 30, "the file has a lot of rules");
        // The first rule of the file is a port rule that goes out directly.
        assert_eq!(rules[0].kind, RuleKind::DstPort);
        assert_eq!(rules[0].value, "22");
        assert_eq!(rules[0].target, DIRECT);
        // A rule that points at a group points at its id.
        let media = groups
            .iter()
            .find(|group| group.name == "华语媒体")
            .expect("the group is there");
        let rule = rules
            .iter()
            .find(|rule| rule.kind == RuleKind::RuleSet && rule.value == "hk-media")
            .expect("the rule is there");
        assert_eq!(rule.target, media.id);
        // The rule that catches everything points at the built-in group.
        let last = rules.last().expect("there is a last rule");
        assert_eq!(last.kind, RuleKind::Match);
        assert_eq!(last.target, FALLBACK_EXIT_ID);
    }

    /// The domestic rule matches the country of the destination address
    /// (GEOIP,cn), not the geosite list: the old GEOSITE,cn rule is gone.
    #[test]
    fn the_domestic_rule_matches_cn_addresses_by_geoip() {
        let groups = groups().unwrap();
        let rules = rules(&groups).unwrap();
        let domestic = groups
            .iter()
            .find(|group| group.name == "国内网站")
            .expect("the group is there");
        let rule = rules
            .iter()
            .find(|rule| rule.kind == RuleKind::Geoip && rule.value.eq_ignore_ascii_case("cn"))
            .expect("the cn rule is a GEOIP rule");
        assert_eq!(rule.target, domestic.id);
        assert!(!rule.no_resolve);
        let line = crate::features::routing_rules::config_line(rule);
        assert!(line.starts_with("GEOIP,cn,"), "{line}");
        assert!(!line.contains("no-resolve"), "{line}");
        assert!(
            !rules
                .iter()
                .any(|rule| rule.kind == RuleKind::Geosite && rule.value == "cn"),
            "the old GEOSITE,cn rule is gone"
        );
    }

    #[test]
    fn a_rule_can_say_that_the_domain_is_not_resolved() {
        let groups = groups().unwrap();
        let rules = rules(&groups).unwrap();
        let rule = rules
            .iter()
            .find(|rule| rule.kind == RuleKind::Geoip && rule.value == "jp")
            .expect("the rule is there");
        assert_eq!(rule.value, "jp");
        assert!(rule.no_resolve);
        let line = crate::features::routing_rules::config_line(rule);
        assert!(line.starts_with("GEOIP,jp,"), "{line}");
        assert!(line.ends_with(",no-resolve"), "{line}");
    }
}
