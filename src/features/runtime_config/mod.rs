//! Builds the mihomo runtime configuration from custom settings and enabled subscriptions.

use std::{collections::BTreeSet, net::IpAddr, path::Path};

use serde_yaml::{Mapping, Value};

use crate::features::config_support::atomic_write;
use crate::features::subscription_manager::store::SubscriptionStore;

const PROXIES: &str = "proxies";
const PROXY_PROVIDERS: &str = "proxy-providers";
const RULE_PROVIDERS: &str = "rule-providers";
const PROXY_GROUPS: &str = "proxy-groups";
const DNS: &str = "dns";
const RULES: &str = "rules";
const PROXY_SERVER_NAMESERVER: &str = "proxy-server-nameserver";
const PROXY_SERVER_NAMESERVER_POLICY: &str = "proxy-server-nameserver-policy";

pub struct ProfileSource {
    pub name: String,
    /// The subscription's YAML, read for its DNS settings. The nodes themselves
    /// come from the database.
    pub yaml: String,
    /// Added to the front of every node name from this profile. Empty means none.
    pub name_prefix: String,
    /// The nodes of this subscription, as they are stored.
    pub nodes: Vec<crate::features::subscription_manager::nodes::NodeRecord>,
}

/// The health check the core runs for a provider's nodes.
///
/// The core only runs it when the application asks for it, so a provider never
/// tests its nodes in the background.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderHealthCheck {
    /// The URL every node is asked to reach.
    pub url: String,
    /// How long one node may take, in ms.
    pub timeout_ms: u64,
}

impl Default for ProviderHealthCheck {
    fn default() -> Self {
        Self {
            url: "https://www.gstatic.com/generate_204".to_string(),
            timeout_ms: 5000,
        }
    }
}

pub struct RuntimeConfig {
    pub value: Value,
    pub warnings: Vec<String>,
}

/// The pieces the runtime configuration is built from.
///
/// They are read from the database separately from the building, so a change
/// that is not saved yet can be put in before the configuration is built.
pub struct RuntimeInputs {
    /// The enabled subscriptions, with their nodes.
    pub profiles: Vec<ProfileSource>,
    /// The node groups.
    pub groups: Vec<crate::features::node_groups::NodeGroup>,
    /// The policy groups.
    pub policies: Vec<crate::features::policy_groups::PolicyGroup>,
    /// The routing rules.
    pub rules: Vec<crate::features::routing_rules::RoutingRule>,
    /// The built-in group 漏网之鱼: the members the user picked ✓.
    ///
    /// It is not a policy group ✓: it is the group the traffic that matches
    /// no rule goes through ✓.
    pub fallback: Option<crate::features::policy_groups::PolicyGroup>,
}

/// The runtime configuration a change to the groups would produce.
///
/// The groups and the policy groups replace the ones in the database, so the
/// result is the configuration the change would produce. It is not written
/// anywhere: it is built so the core can be asked whether it accepts it.
pub fn candidate_runtime(
    custom: &Value,
    store: &SubscriptionStore,
    groups: Option<&[crate::features::node_groups::NodeGroup]>,
    policies: Option<&[crate::features::policy_groups::PolicyGroup]>,
    rules: Option<&[crate::features::routing_rules::RoutingRule]>,
    fallback: Option<&crate::features::policy_groups::PolicyGroup>,
    health_check: &ProviderHealthCheck,
) -> Result<Value, String> {
    let (mut inputs, problems) = read_inputs(store, now_seconds());
    if !problems.is_empty() {
        return Err(problems.join("；"));
    }
    if let Some(groups) = groups {
        inputs.groups = groups.to_vec();
    }
    if let Some(policies) = policies {
        inputs.policies = policies.to_vec();
    }
    if let Some(rules) = rules {
        inputs.rules = rules.to_vec();
    }
    if let Some(fallback) = fallback {
        inputs.fallback = Some(fallback.clone());
    }
    Ok(build_runtime(
        custom,
        &inputs.profiles,
        &inputs.groups,
        &inputs.policies,
        &inputs.rules,
        inputs.fallback.as_ref(),
        health_check,
    )?
    .value)
}

/// Reads the pieces of the runtime configuration from the database.
///
/// The reasons a part could not be read are returned with them, so the caller
/// can show them.
///
/// `now` is the current time in seconds since the epoch. It decides whether a
/// subscription is still within its time.
pub fn read_inputs(store: &SubscriptionStore, now: u64) -> (RuntimeInputs, Vec<String>) {
    let mut problems = Vec::new();
    let mut sources = Vec::new();
    match store.list() {
        Ok(subscriptions) => {
            for subscription in subscriptions
                .iter()
                .filter(|subscription| subscription.takes_part(now))
            {
                let nodes = match store.list_nodes(std::slice::from_ref(&subscription.id)) {
                    Ok(nodes) => nodes,
                    Err(error) => {
                        problems.push(error);
                        continue;
                    }
                };
                match store.read_profile(subscription) {
                    Ok(yaml) => sources.push(ProfileSource {
                        name: subscription.name.clone(),
                        yaml,
                        name_prefix: subscription.name_prefix.clone(),
                        nodes,
                    }),
                    Err(error) => problems.push(error),
                }
            }
        }
        Err(error) => problems.push(format!("读取订阅列表失败：{error}")),
    }
    // The node groups become proxy groups of the core.
    let groups = match store.list_groups() {
        Ok(rows) => rows
            .iter()
            .map(crate::features::node_groups::NodeGroup::from_row)
            .collect(),
        Err(error) => {
            problems.push(format!("读取出口分组失败：{error}"));
            Vec::new()
        }
    };
    // The policy groups become proxy groups of the core as well.
    let (policies, fallback) = match crate::features::policy_groups::store::load(store) {
        Ok(policies) => {
            // The built-in group 漏网之鱼 is not a policy group ✓: it is the
            // group the traffic that matches no rule goes through ✓.
            let mut fallback = None;
            let mut list = Vec::new();
            for group in policies {
                if crate::features::policy_groups::is_fallback_group(&group) {
                    fallback = Some(group);
                } else {
                    list.push(group);
                }
            }
            (list, fallback)
        }
        Err(error) => {
            problems.push(format!("读取策略组失败：{error}"));
            (Vec::new(), None)
        }
    };
    // The routing rules send the traffic they match to a policy group.
    let rules = match crate::features::routing_rules::store::load(store) {
        Ok(rules) => rules,
        Err(error) => {
            problems.push(format!("读取路由规则失败：{error}"));
            Vec::new()
        }
    };
    (
        RuntimeInputs {
            profiles: sources,
            groups,
            policies,
            rules,
            fallback,
        },
        problems,
    )
}

/// Builds the runtime configuration.
///
/// The user's own proxies stay in the top-level `proxies` list. Every enabled
/// subscription becomes one proxy provider named after the subscription, so the
/// core keeps the nodes of one source together and the node page can test them
/// as a group.
pub fn build_runtime(
    custom: &Value,
    profiles: &[ProfileSource],
    groups: &[crate::features::node_groups::NodeGroup],
    policies: &[crate::features::policy_groups::PolicyGroup],
    rules: &[crate::features::routing_rules::RoutingRule],
    fallback: Option<&crate::features::policy_groups::PolicyGroup>,
    health_check: &ProviderHealthCheck,
) -> Result<RuntimeConfig, String> {
    let custom = custom
        .as_mapping()
        .ok_or_else(|| "自定义 mihomo 配置必须是映射".to_string())?;
    let mut warnings = Vec::new();
    let mut runtime = custom.clone();

    let mut proxies = Vec::new();
    let mut nameservers = Vec::new();
    let mut policy = Mapping::new();
    let mut providers = Mapping::new();
    // Every node the core knows, used to generate the nameserver policy. The
    // subscription nodes live in their provider, not in the top-level list.
    let mut all_nodes: Vec<Value> = Vec::new();

    collect(
        custom,
        "自定义配置",
        &mut proxies,
        &mut nameservers,
        &mut policy,
        &mut warnings,
    );
    all_nodes.extend(proxies.iter().cloned());
    for profile in profiles {
        // The nodes come from the database; the YAML is only read for the
        // subscription's DNS settings.
        let warned_before = warnings.len();
        match serde_yaml::from_str::<Value>(&profile.yaml) {
            Ok(document) => match document.as_mapping() {
                Some(mapping) => collect(
                    mapping,
                    &profile.name,
                    &mut Vec::new(),
                    &mut nameservers,
                    &mut policy,
                    &mut warnings,
                ),
                None => warnings.push(format!("订阅「{}」不是映射，已跳过", profile.name)),
            },
            Err(error) => {
                warnings.push(format!("订阅「{}」解析失败，已跳过：{error}", profile.name))
            }
        }
        let mut nodes = Vec::new();
        for record in &profile.nodes {
            let runtime_name = format!("{}{}", profile.name_prefix, record.name);
            let Some(value) = crate::features::subscription_manager::nodes::proxy_value(
                &record.config,
                &runtime_name,
            ) else {
                warnings.push(format!(
                    "订阅「{}」的节点「{}」无法解析，已跳过",
                    profile.name, record.name
                ));
                continue;
            };
            nodes.push(value);
        }
        if nodes.is_empty() {
            if warnings.len() == warned_before {
                warnings.push(format!("订阅「{}」没有节点，未生成代理合集", profile.name));
            }
            continue;
        }
        if providers.contains_key(Value::from(profile.name.clone())) {
            warnings.push(format!(
                "订阅「{}」的名称与其他订阅相同，只保留第一个代理合集",
                profile.name
            ));
            continue;
        }
        all_nodes.extend(nodes.iter().cloned());
        // The nodes are also written to the top-level list: a proxy group can
        // only name the proxies the core knows by name, and the rules refer to
        // them the same way.
        proxies.extend(nodes.iter().cloned());
        providers.insert(
            Value::from(profile.name.clone()),
            provider_value(nodes, health_check),
        );
    }

    if !proxies.is_empty() {
        runtime.insert(Value::from(PROXIES), Value::Sequence(proxies.clone()));
    }
    if !providers.is_empty() {
        runtime.insert(Value::from(PROXY_PROVIDERS), Value::Mapping(providers));
    }

    // The exit groups become proxy groups, so the core can use them.
    let (mut proxy_groups, mut group_proxies) =
        build_exit_groups(groups, profiles, &all_nodes, &mut warnings);
    // The names the core already knows, so no proxy group gets the same name.
    let mut taken: Vec<String> = proxy_groups
        .iter()
        .filter_map(|group| group.get("name").and_then(Value::as_str))
        .map(str::to_string)
        .collect();
    // The built-in group 漏网之鱼 catches the exit groups and the built-in
    // policy group. It belongs to the exit layer, so it is written before the
    // policy groups that may point at it. Its name is taken first, so a policy
    // group of the user's own cannot have it.
    taken.push(crate::features::node_groups::FALLBACK_EXIT_NAME.to_string());
    // The names of the policy groups are worked out first: the fallback holds
    // the built-in policy group, so the name the core knows it by has to be
    // known before the fallback is written.
    let (policy_names, built_policies) =
        policy_group_names(policies, &all_nodes, &taken, &mut warnings);
    // The name the core knows the built-in policy group by.
    let default_name = policy_names
        .get(crate::features::policy_groups::DEFAULT_GROUP_ID)
        .cloned();
    // The built-in policy group holds the fallback? Then the fallback cannot
    // hold the built-in policy group back: the core refuses to start with a
    // group that reaches itself.
    let default_holds_the_fallback = built_policies
        .iter()
        .find(|policy| crate::features::policy_groups::is_default_group(policy))
        .map(|policy| {
            policy
                .members
                .contains(&crate::features::policy_groups::PolicyMember::Group {
                    id: crate::features::node_groups::FALLBACK_EXIT_ID.to_string(),
                })
        })
        .unwrap_or(false);
    // The members the user picked for the built-in group ✓.
    let fallback_members: Vec<crate::features::policy_groups::PolicyMember> = fallback
        .as_ref()
        .map(|group| group.members.clone())
        .unwrap_or_default();
    let fallback_icon = fallback
        .as_ref()
        .and_then(|group| group.icon.as_deref())
        .filter(|_| !default_holds_the_fallback);
    let fallback = build_fallback_exit(
        &fallback_members,
        &group_proxies,
        default_name
            .as_deref()
            .filter(|_| !default_holds_the_fallback),
        fallback_icon,
        &mut warnings,
    );
    if let Some(value) = &fallback {
        let name = value
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        taken.push(name.clone());
        group_proxies.insert(
            crate::features::node_groups::FALLBACK_EXIT_ID.to_string(),
            name,
        );
        proxy_groups.push(value.clone());
    }
    // The policy groups become proxy groups as well: their members are picked
    // by hand, so they always hold `DIRECT` and `REJECT` as well.
    let policy_groups = build_policy_groups(
        &built_policies,
        profiles,
        &group_proxies,
        groups,
        &mut warnings,
    );
    proxy_groups.extend(policy_groups);
    if !proxy_groups.is_empty() {
        runtime.insert(Value::from(PROXY_GROUPS), Value::Sequence(proxy_groups));
    }

    // The routing rules send the traffic they match to a policy group. Only the
    // groups the core really knows are valid targets.
    let mut rule_targets = policy_names;
    if let Some(value) = &fallback {
        if let Some(name) = value.get("name").and_then(Value::as_str) {
            rule_targets.insert(
                crate::features::node_groups::FALLBACK_EXIT_ID.to_string(),
                name.to_string(),
            );
        }
    }
    let rule_lines = build_rules(rules, &rule_targets, &mut warnings);
    if !rule_lines.is_empty() {
        runtime.insert(
            Value::from(RULES),
            Value::Sequence(rule_lines.into_iter().map(Value::from).collect()),
        );
    }

    // The rule sets the rules point at are written here, so the core knows
    // them.
    let providers = build_rule_providers(rules, &mut warnings);
    if !providers.is_empty() {
        runtime.insert(Value::from(RULE_PROVIDERS), Value::Mapping(providers));
    }

    // The program talks to its core through the local socket ✓, so the local
    // socket is written here ✓. The address of the HTTP controller is the
    // user's ✓: it is written as it is ✓, and the kernel opens the port the
    // user asked for ✓.
    if let Some(local) = local_controller() {
        runtime.insert(local.0, local.1);
    }

    let mut dns = runtime
        .get(DNS)
        .and_then(Value::as_mapping)
        .cloned()
        .unwrap_or_else(Mapping::new);
    if !nameservers.is_empty() {
        dns.insert(
            Value::from(PROXY_SERVER_NAMESERVER),
            Value::Sequence(nameservers.iter().cloned().map(Value::from).collect()),
        );
    }
    if policy.is_empty() && !nameservers.is_empty() {
        policy = generate_policy(&all_nodes, &nameservers);
    }
    if !policy.is_empty() {
        dns.insert(
            Value::from(PROXY_SERVER_NAMESERVER_POLICY),
            Value::Mapping(policy),
        );
    }
    if !dns.is_empty() {
        runtime.insert(Value::from(DNS), Value::Mapping(dns));
    }

    Ok(RuntimeConfig {
        value: Value::Mapping(runtime),
        warnings,
    })
}

/// Builds the proxy groups of the core from the exit groups.
///
/// The members of a group are the nodes its conditions pick. A group without
/// members, or with a name the core already uses, is left out: the core
/// refuses to start with such a group.
///
/// The second value maps the id of every exit group that became a proxy group
/// to the name the core knows it by. A policy group refers to an exit group by
/// this name, so a group that did not become one cannot be named.
fn build_exit_groups(
    groups: &[crate::features::node_groups::NodeGroup],
    profiles: &[ProfileSource],
    all_nodes: &[Value],
    warnings: &mut Vec<String>,
) -> (Vec<Value>, std::collections::HashMap<String, String>) {
    use crate::features::node_groups::GroupKind;
    /// The names the core uses for its own entries.
    const RESERVED: [&str; 7] = [
        "DIRECT",
        "REJECT",
        "REJECT-DROP",
        "PASS",
        "PASS-RULE",
        "GLOBAL",
        "COMPATIBLE",
    ];
    let mut built = Vec::new();
    // The proxy group of every exit group that became one, by the group's id.
    // A policy group refers to an exit group by this name.
    let mut proxy_names = std::collections::HashMap::new();
    for group in groups {
        if !group.enabled {
            continue;
        }
        // The name of the built-in fallback exit group belongs to the core's
        // own fallback group, so an exit group cannot take it.
        if group.name == crate::features::node_groups::FALLBACK_EXIT_NAME {
            warnings.push(format!(
                "出口分组「{}」的名称是内置的漏网之鱼分组的名称，未生成代理组",
                group.name
            ));
            continue;
        }
        let members = group_members(group, profiles);
        if members.is_empty() {
            warnings.push(format!(
                "出口分组「{}」没有匹配的节点，未生成代理组",
                group.name
            ));
            continue;
        }
        if RESERVED.contains(&group.name.as_str())
            || all_nodes
                .iter()
                .any(|node| node.get("name").and_then(Value::as_str) == Some(group.name.as_str()))
        {
            warnings.push(format!(
                "出口分组「{}」的名称与节点或内核内置项重名，未生成代理组",
                group.name
            ));
            continue;
        }
        let mut mapping = Mapping::new();
        mapping.insert(Value::from("name"), Value::from(group.name.clone()));
        // The nodes the user picked by hand are a group of the kind `select` ✓:
        // the core keeps the nodes that are in it ✓.
        let kind = if group.nodes.is_empty() {
            group.kind
        } else {
            GroupKind::Select
        };
        mapping.insert(Value::from("type"), Value::from(kind.config_name()));
        if let Some(icon) = group.icon.as_ref().filter(|icon| !icon.is_empty()) {
            mapping.insert(Value::from("icon"), Value::from(icon.clone()));
        }
        mapping.insert(
            Value::from("proxies"),
            Value::Sequence(members.into_iter().map(Value::from).collect()),
        );
        match group.kind {
            GroupKind::Select => {}
            GroupKind::UrlTest => {
                mapping.insert(Value::from("url"), Value::from(group.params.url.clone()));
                mapping.insert(Value::from("interval"), Value::from(group.params.interval));
                mapping.insert(
                    Value::from("tolerance"),
                    Value::from(group.params.tolerance),
                );
                mapping.insert(Value::from("lazy"), Value::from(group.params.lazy));
            }
            GroupKind::Fallback => {
                mapping.insert(Value::from("url"), Value::from(group.params.url.clone()));
                mapping.insert(Value::from("interval"), Value::from(group.params.interval));
                mapping.insert(Value::from("lazy"), Value::from(group.params.lazy));
            }
            GroupKind::LoadBalance => {
                mapping.insert(
                    Value::from("strategy"),
                    Value::from(group.params.strategy.config_name()),
                );
                mapping.insert(Value::from("url"), Value::from(group.params.url.clone()));
                mapping.insert(Value::from("interval"), Value::from(group.params.interval));
                mapping.insert(Value::from("lazy"), Value::from(group.params.lazy));
            }
        }
        proxy_names.insert(group.id.clone(), group.name.clone());
        built.push(Value::Mapping(mapping));
    }
    (built, proxy_names)
}

/// The built-in group 漏网之鱼: it holds the exit groups and the built-in
/// policy group, so the traffic that matches no rule has a way out.
///
/// It is not stored: it is built when the runtime configuration is written. Its
/// name is reserved, so it cannot collide with an exit group of the user's own.
///
/// The exit groups are the names of the proxy groups they became ✓, and the
/// built-in policy group is the group with the exit groups ✓ — so the traffic
/// that matches no rule goes out through an exit group ✓, and the user can
/// still pick `DIRECT` or `REJECT` by hand ✓.
fn build_fallback_exit(
    picked: &[crate::features::policy_groups::PolicyMember],
    group_proxies: &std::collections::HashMap<String, String>,
    default_group: Option<&str>,
    icon: Option<&str>,
    warnings: &mut Vec<String>,
) -> Option<Value> {
    use crate::features::node_groups::FALLBACK_EXIT_NAME;
    use crate::features::policy_groups::{DIRECT, REJECT};
    if group_proxies
        .values()
        .any(|name| name == FALLBACK_EXIT_NAME)
    {
        warnings.push("内置的漏网之鱼分组的名称与其他代理组重名，未生成代理组".to_string());
        return None;
    }
    let mut members: Vec<String> = Vec::new();
    // The members the user picked ✓: the exit groups ✓ and the built-in
    // policy group ✓.
    for member in picked {
        let name = match member {
            crate::features::policy_groups::PolicyMember::Group { id }
                if id == crate::features::policy_groups::DEFAULT_GROUP_ID =>
            {
                default_group
            }
            crate::features::policy_groups::PolicyMember::Group { id } => {
                group_proxies.get(id).map(String::as_str)
            }
            // The built-in group holds groups ✓, not nodes ✓.
            crate::features::policy_groups::PolicyMember::Node { .. } => None,
        };
        let Some(name) = name else {
            continue;
        };
        if !members.iter().any(|member| member == name) {
            members.push(name.to_string());
        }
    }
    // The core's own way out and way to block are always in the fallback, so
    // the group can always reach them.
    for always in [DIRECT, REJECT] {
        if !members.iter().any(|name| name == always) {
            members.push(always.to_string());
        }
    }
    // The group is written even when it holds nothing but `DIRECT` and
    // `REJECT` ✓: the traffic that matches no rule always has a way out ✓,
    // and a rule can always point at it ✓.
    let mut mapping = Mapping::new();
    mapping.insert(Value::from("name"), Value::from(FALLBACK_EXIT_NAME));
    mapping.insert(Value::from("type"), Value::from("select"));
    // The icon of the group ✓, so the core's own page shows it too ✓.
    if let Some(icon) = icon.filter(|icon| !icon.is_empty()) {
        mapping.insert(Value::from("icon"), Value::from(icon));
    }
    mapping.insert(
        Value::from("proxies"),
        Value::Sequence(members.into_iter().map(Value::from).collect()),
    );
    Some(Value::Mapping(mapping))
}

/// The proxy groups of the policy groups.
///
/// A policy group names its members by hand: whole exit groups and single
/// nodes. An exit group is named by its own proxy group, so the core nests the
/// groups instead of listing the same nodes twice. A member that points at
/// something the core does not have is left out with a warning: the core
/// refuses to start with a group that names an unknown proxy.
///
/// Every policy group also holds `DIRECT` and `REJECT`.
///
/// The second value maps the id of every policy group that became a proxy group
/// to the name the core knows it by. A routing rule refers to a policy group by
/// this name, so a group that did not become one cannot be the target of a
/// rule.
fn build_policy_groups(
    built_policies: &[&crate::features::policy_groups::PolicyGroup],
    profiles: &[ProfileSource],
    group_proxies: &std::collections::HashMap<String, String>,
    exit_groups: &[crate::features::node_groups::NodeGroup],
    warnings: &mut Vec<String>,
) -> Vec<Value> {
    use crate::features::policy_groups::MemberNames;
    // The names of the nodes, by the id the database knows them by, and the
    // proxy group of every exit group that became one, by the group's id.
    let mut node_names = std::collections::HashMap::new();
    for profile in profiles {
        for record in &profile.nodes {
            node_names.insert(
                record.id.clone(),
                format!("{}{}", profile.name_prefix, record.name),
            );
        }
    }
    let mut members = MemberNames {
        group_proxies: group_proxies.clone(),
        node_names,
        default_group: None,
    };
    // The built-in group is a proxy group of the core ✓, so the groups that
    // hold it know the name the core knows it by ✓. The name is known before
    // the members are looked at ✓, so the order of the groups does not
    // matter ✓.
    members.default_group = built_policies
        .iter()
        .find(|policy| crate::features::policy_groups::is_default_group(policy))
        .map(|policy| policy.name.clone());

    let mut built = Vec::new();
    for policy in built_policies {
        // A member that points at something the core does not have cannot be
        // named, so it is left out.
        for member in &policy.members {
            let missing = match member {
                // The built-in group is a policy group ✓, so the core knows it
                // by its own name ✓.
                crate::features::policy_groups::PolicyMember::Group { id }
                    if id == crate::features::policy_groups::DEFAULT_GROUP_ID =>
                {
                    members.default_group.is_none()
                }
                crate::features::policy_groups::PolicyMember::Group { id } => {
                    !group_proxies.contains_key(id)
                }
                crate::features::policy_groups::PolicyMember::Node { id } => {
                    !members.node_names.contains_key(id)
                }
            };
            if missing {
                // A member that is an exit group ✓ that has no nodes ✓ is not
                // gone ✓ — it just has nothing in it ✓, so the warning says
                // that ✓ and names it ✓.
                let empty = match member {
                    crate::features::policy_groups::PolicyMember::Group { id } => exit_groups
                        .iter()
                        .find(|group| group.id == *id && group.enabled)
                        .map(|group| group.name.clone()),
                    _ => None,
                };
                warnings.push(match empty {
                    Some(name) => format!(
                        "策略「{}」的成员「{}」没有节点，未生成该成员",
                        policy.name, name
                    ),
                    None => format!("策略「{}」的成员已不存在，未生成该成员", policy.name),
                });
            }
        }
        let proxies = members.proxies(policy);
        built.push(proxy_group_value(
            &policy.name,
            policy.kind,
            &policy.params,
            proxies,
            policy.icon.as_deref(),
            policy.default_selected.as_deref(),
        ));
    }
    built
}

/// The names of the policy groups that become proxy groups.
///
/// The first value maps the id of every policy group that became a proxy group
/// to the name the core knows it by ✓; a routing rule may only point at one of
/// these ✓. The second value holds the groups that became one ✓, in the order
/// they were built ✓.
///
/// A group whose name the core already uses is left out ✓: the core refuses to
/// start with two proxy groups of the same name ✓.
fn policy_group_names<'a>(
    policies: &'a [crate::features::policy_groups::PolicyGroup],
    all_nodes: &[Value],
    taken: &[String],
    warnings: &mut Vec<String>,
) -> (
    std::collections::HashMap<String, String>,
    Vec<&'a crate::features::policy_groups::PolicyGroup>,
) {
    /// The names the core uses for its own entries.
    const RESERVED: [&str; 7] = [
        "DIRECT",
        "REJECT",
        "REJECT-DROP",
        "PASS",
        "PASS-RULE",
        "GLOBAL",
        "COMPATIBLE",
    ];
    let mut policy_names = std::collections::HashMap::new();
    let mut names: Vec<String> = taken.to_vec();
    let mut built: Vec<&crate::features::policy_groups::PolicyGroup> = Vec::new();
    for policy in policies {
        if !policy.enabled {
            continue;
        }
        if RESERVED.contains(&policy.name.as_str())
            || all_nodes
                .iter()
                .any(|node| node.get("name").and_then(Value::as_str) == Some(policy.name.as_str()))
            || names.contains(&policy.name)
        {
            warnings.push(format!(
                "策略「{}」的名称与节点、内置项或其他策略重名，未生成代理组",
                policy.name
            ));
            continue;
        }
        names.push(policy.name.clone());
        policy_names.insert(policy.id.clone(), policy.name.clone());
        built.push(policy);
    }
    (policy_names, built)
}

/// The routing rules of the core, as the lines it reads.
///
/// A rule points at a policy group by its id; the core knows the group by its
/// name, so the id is resolved here. A rule that points at a group the core
/// does not have is left out: the core refuses to start with such a rule.
///
/// Only the policy groups that really became a proxy group are valid targets,
/// so a rule pointing at a group that was left out (a disabled group, or one
/// whose name collides) is skipped as well.
fn build_rules(
    rules: &[crate::features::routing_rules::RoutingRule],
    policy_names: &std::collections::HashMap<String, String>,
    warnings: &mut Vec<String>,
) -> Vec<String> {
    use crate::features::routing_rules::{DIRECT, REJECT};

    let mut lines = Vec::new();
    for rule in rules {
        if !rule.enabled {
            continue;
        }
        let target = if rule.target == DIRECT || rule.target == REJECT {
            Some(rule.target.as_str())
        } else {
            policy_names.get(rule.target.as_str()).map(String::as_str)
        };
        let Some(target) = target else {
            warnings.push(format!(
                "规则「{}」的目标策略组不存在，已跳过",
                crate::features::routing_rules::config_line(rule)
            ));
            continue;
        };
        // The core reads the target as the last field of the line.
        let mut line = rule.clone();
        line.target = target.to_string();
        lines.push(crate::features::routing_rules::config_line(&line));
    }
    lines
}

/// The rule sets the rules point at.
///
/// A rule of the kind 规则集 names a rule set ✓, and the settings of that set
/// are the rule's own ✓, so they are written here ✓. Two rules that name the
/// same set ✓ write it once ✓.
fn build_rule_providers(
    rules: &[crate::features::routing_rules::RoutingRule],
    warnings: &mut Vec<String>,
) -> Mapping {
    use crate::features::routing_rules::{RuleKind, RuleSetKind};
    let mut providers = Mapping::new();
    for rule in rules {
        if rule.kind != RuleKind::RuleSet {
            continue;
        }
        let Some(set) = rule.rule_set.as_ref() else {
            warnings.push(format!(
                "规则「{}」没有规则集的设置，已跳过",
                crate::features::routing_rules::config_line(rule)
            ));
            continue;
        };
        let name = rule.value.trim();
        if name.is_empty() {
            continue;
        }
        let mut mapping = Mapping::new();
        mapping.insert(Value::from("type"), Value::from(set.kind.config_name()));
        if !set.url.trim().is_empty() {
            mapping.insert(Value::from("url"), Value::from(set.url.trim()));
        }
        mapping.insert(
            Value::from("behavior"),
            Value::from(set.behavior.config_name()),
        );
        mapping.insert(Value::from("format"), Value::from(set.format.config_name()));
        if set.interval > 0 {
            mapping.insert(Value::from("interval"), Value::from(set.interval));
        }
        if !set.path.trim().is_empty() {
            mapping.insert(Value::from("path"), Value::from(set.path.trim()));
        }
        if set.kind == RuleSetKind::Inline {
            let payload: Vec<Value> = set
                .payload
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map(Value::from)
                .collect();
            mapping.insert(Value::from("payload"), Value::Sequence(payload));
        }
        if providers.contains_key(Value::from(name)) {
            warnings.push(format!("规则集「{name}」被多条规则指着，只保留第一份"));
            continue;
        }
        providers.insert(Value::from(name), Value::Mapping(mapping));
    }
    providers
}

/// One proxy group of the core.
fn proxy_group_value(
    name: &str,
    kind: crate::features::node_groups::GroupKind,
    params: &crate::features::node_groups::GroupParams,
    members: Vec<String>,
    icon: Option<&str>,
    default_selected: Option<&str>,
) -> Value {
    use crate::features::node_groups::GroupKind;
    let mut mapping = Mapping::new();
    mapping.insert(Value::from("name"), Value::from(name.to_string()));
    mapping.insert(Value::from("type"), Value::from(kind.config_name()));
    if let Some(icon) = icon.filter(|icon| !icon.is_empty()) {
        mapping.insert(Value::from("icon"), Value::from(icon.to_string()));
    }
    // The proxy the group points at when the core starts ✓; without it the
    // core picks the first proxy of the group ✓.
    if let Some(selected) = default_selected.filter(|name| !name.is_empty()) {
        mapping.insert(
            Value::from("default-selected"),
            Value::from(selected.to_string()),
        );
    }
    mapping.insert(
        Value::from("proxies"),
        Value::Sequence(members.into_iter().map(Value::from).collect()),
    );
    match kind {
        GroupKind::Select => {}
        GroupKind::UrlTest => {
            mapping.insert(Value::from("url"), Value::from(params.url.clone()));
            mapping.insert(Value::from("interval"), Value::from(params.interval));
            mapping.insert(Value::from("tolerance"), Value::from(params.tolerance));
            mapping.insert(Value::from("lazy"), Value::from(params.lazy));
        }
        GroupKind::Fallback => {
            mapping.insert(Value::from("url"), Value::from(params.url.clone()));
            mapping.insert(Value::from("interval"), Value::from(params.interval));
            mapping.insert(Value::from("lazy"), Value::from(params.lazy));
        }
        GroupKind::LoadBalance => {
            mapping.insert(
                Value::from("strategy"),
                Value::from(params.strategy.config_name()),
            );
            mapping.insert(Value::from("url"), Value::from(params.url.clone()));
            mapping.insert(Value::from("interval"), Value::from(params.interval));
            mapping.insert(Value::from("lazy"), Value::from(params.lazy));
        }
    }
    Value::Mapping(mapping)
}

/// The nodes a group picks, with the names the core knows them by.
fn group_members(
    group: &crate::features::node_groups::NodeGroup,
    profiles: &[ProfileSource],
) -> Vec<String> {
    use crate::features::node_groups::{matches_group, NodeFacts};
    // The nodes the user picked by hand are the members of the group ✓; the
    // conditions only pick the nodes when there are none ✓.
    if !group.nodes.is_empty() {
        let known: Vec<String> = profiles
            .iter()
            .flat_map(|profile| {
                profile
                    .nodes
                    .iter()
                    .map(|record| format!("{}{}", profile.name_prefix, record.name))
            })
            .collect();
        return group
            .nodes
            .iter()
            .filter(|node| known.contains(node))
            .cloned()
            .collect();
    }
    let mut members = Vec::new();
    for profile in profiles {
        for record in &profile.nodes {
            let runtime_name = format!("{}{}", profile.name_prefix, record.name);
            let facts = NodeFacts {
                name: runtime_name.as_str(),
                kind: record.kind.as_str(),
                subscription: profile.name.as_str(),
            };
            if matches_group(group, &facts) {
                members.push(runtime_name);
            }
        }
    }
    members
}

/// The setting that makes the core listen on the local socket, and its path.
///
/// The path is fixed in the application data directory, so the interface works
/// without a network port and the user does not have to configure anything.
fn local_controller() -> Option<(Value, Value)> {
    #[cfg(windows)]
    {
        let path = crate::features::core_manager::controller_pipe_path().ok()?;
        Some((Value::from("external-controller-pipe"), Value::from(path)))
    }
    #[cfg(not(windows))]
    {
        let path = crate::features::core_manager::controller_socket_path().ok()?;
        Some((
            Value::from("external-controller-unix"),
            Value::from(path.to_string_lossy().to_string()),
        ))
    }
}

/// One proxy provider: the subscription's nodes and the health check the core
/// runs when the application asks for it.
fn provider_value(nodes: Vec<Value>, health_check: &ProviderHealthCheck) -> Value {
    let mut provider = Mapping::new();
    provider.insert(Value::from("type"), Value::from("inline"));
    provider.insert(Value::from("payload"), Value::Sequence(nodes));
    let mut check = Mapping::new();
    // The core tests a provider in the background when the health check is
    // enabled. The application triggers the test itself, so it stays off.
    check.insert(Value::from("enable"), Value::from(false));
    check.insert(Value::from("url"), Value::from(health_check.url.clone()));
    check.insert(Value::from("timeout"), Value::from(health_check.timeout_ms));
    provider.insert(Value::from("health-check"), Value::Mapping(check));
    Value::Mapping(provider)
}

fn collect(
    source: &Mapping,
    label: &str,
    proxies: &mut Vec<Value>,
    nameservers: &mut Vec<String>,
    policy: &mut Mapping,
    warnings: &mut Vec<String>,
) {
    if let Some(value) = source.get(PROXIES) {
        match value {
            Value::Null => {}
            Value::Sequence(items) => proxies.extend(items.iter().cloned()),
            _ => warnings.push(format!("{label} 的 proxies 不是列表，已跳过")),
        }
    }

    let Some(dns) = source.get(DNS).and_then(Value::as_mapping) else {
        return;
    };
    if let Some(items) = dns.get(PROXY_SERVER_NAMESERVER) {
        for item in string_list(items) {
            if !nameservers.contains(&item) {
                nameservers.push(item);
            }
        }
    }
    if let Some(entries) = dns
        .get(PROXY_SERVER_NAMESERVER_POLICY)
        .and_then(Value::as_mapping)
    {
        for (key, value) in entries {
            if !policy.contains_key(key) {
                policy.insert(key.clone(), value.clone());
            }
        }
    }
}

fn string_list(value: &Value) -> Vec<String> {
    match value {
        Value::String(text) => vec![text.clone()],
        Value::Sequence(items) => items
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect(),
        _ => Vec::new(),
    }
}

fn generate_policy(proxies: &[Value], nameservers: &[String]) -> Mapping {
    let mut domains = BTreeSet::new();
    for proxy in proxies {
        let Some(server) = proxy
            .as_mapping()
            .and_then(|mapping| mapping.get("server"))
            .and_then(Value::as_str)
        else {
            continue;
        };
        if server.parse::<IpAddr>().is_err() {
            domains.insert(server.to_string());
        }
    }

    let servers = Value::Sequence(nameservers.iter().cloned().map(Value::from).collect());
    let mut policy = Mapping::new();
    for domain in domains {
        policy.insert(Value::from(domain), servers.clone());
    }
    policy
}

pub fn write_runtime(path: &Path, runtime: &Value) -> Result<(), String> {
    let yaml = format_yaml(runtime)?;
    atomic_write(path, yaml.as_bytes())
}

/// Serializes `value` in the conventional YAML layout: block sequence items are
/// indented under their key, and YAML 1.1 boolean spellings stay quoted so no
/// reader can turn a string into a boolean. The output is parsed back and must
/// equal `value`; otherwise nothing is written.
pub fn format_yaml(value: &Value) -> Result<String, String> {
    let emitted = serde_yaml::to_string(value).map_err(|error| error.to_string())?;
    let formatted = quote_yaml11_booleans(&indent_sequences(&emitted));
    let reparsed: Value = serde_yaml::from_str(&formatted)
        .map_err(|error| format!("格式化后的运行时配置无法解析：{error}"))?;
    if &reparsed != value {
        return Err("格式化改变了运行时配置的内容，已取消写入".to_string());
    }
    Ok(formatted)
}

/// Indents block sequence items under their parent key by two spaces. Each item
/// line and its continuation lines move together, so the block keeps its shape.
/// Only leading whitespace changes.
fn indent_sequences(yaml: &str) -> String {
    let lines: Vec<&str> = yaml.lines().collect();
    let mut out: Vec<String> = Vec::with_capacity(lines.len());
    let mut key_indent: Option<usize> = None;
    let mut shift_until: Option<usize> = None;
    let mut shift_by = 0usize;
    for line in &lines {
        let indent = line.len() - line.trim_start().len();
        let trimmed = line.trim_start();
        if trimmed.is_empty() {
            out.push(line.to_string());
            continue;
        }
        let is_item = trimmed == "-" || trimmed.starts_with("- ");
        if let Some(item_indent) = shift_until {
            if indent > item_indent {
                out.push(format!("{}{}", " ".repeat(shift_by + indent), trimmed));
                continue;
            }
            shift_until = None;
        }
        if is_item && key_indent == Some(indent) {
            out.push(format!("{}{}", " ".repeat(indent + 2), trimmed));
            shift_until = Some(indent);
            shift_by = 2;
            continue;
        }
        if !is_item && trimmed.ends_with(':') {
            key_indent = Some(indent);
        } else if !is_item {
            key_indent = None;
        }
        out.push(line.to_string());
    }
    let mut text = out.join("\n");
    text.push('\n');
    text
}

/// YAML 1.1 boolean spellings that some readers treat as booleans.
const YAML11_BOOLEANS: [&str; 12] = [
    "y", "Y", "yes", "Yes", "YES", "n", "N", "no", "No", "NO", "on", "On",
];

/// Quotes single-line scalars that are YAML 1.1 boolean spellings. Only whole
/// `key: value` and `- value` lines are touched, so block scalar bodies are safe.
fn quote_yaml11_booleans(yaml: &str) -> String {
    let mut out = Vec::new();
    for line in yaml.lines() {
        let trimmed = line.trim_start();
        let indent = &line[..line.len() - trimmed.len()];
        let rewritten = if let Some(rest) = trimmed.strip_prefix("- ") {
            quote_value(rest).map(|value| format!("{indent}- {value}"))
        } else if let Some((key, value)) = trimmed.split_once(": ") {
            quote_value(value).map(|value| format!("{indent}{key}: {value}"))
        } else {
            None
        };
        out.push(rewritten.unwrap_or_else(|| line.to_string()));
    }
    let mut text = out.join("\n");
    text.push('\n');
    text
}

fn quote_value(value: &str) -> Option<String> {
    YAML11_BOOLEANS
        .contains(&value)
        .then(|| format!("'{value}'"))
}

/// The current time in seconds since the epoch.
///
/// It is read once for a configuration, so every subscription of that
/// configuration is judged by the same moment.
fn now_seconds() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or_default()
}

/// What the page shows after the runtime configuration was written ✓.
///
/// The warnings are not a failure ✓: the configuration is written ✓ and the
/// core can start ✓, so they only go into the log ✓. The page shows a
/// configuration that could not be written ✓.
pub fn problem_to_show(result: Result<Vec<String>, String>) -> Option<String> {
    match result {
        Ok(warnings) => {
            log_warnings(&warnings);
            None
        }
        Err(problem) => Some(problem),
    }
}

/// Writes the warnings of the runtime configuration into the log ✓.
pub fn log_warnings(warnings: &[String]) {
    if warnings.is_empty() {
        return;
    }
    crate::features::logging::warn("core", &format!("运行时配置有 {} 条提醒", warnings.len()));
    for warning in warnings {
        crate::features::logging::warn("core", warning);
    }
}

/// Writes the runtime configuration.
///
/// The warnings are what is not quite right ✓ (a member that is gone ✓, a
/// node that cannot be parsed ✓); the configuration is written anyway ✓, so
/// the core can start ✓. Only a configuration that cannot be written is an
/// error ✓.
pub fn regenerate(
    custom: &Value,
    store: &SubscriptionStore,
    path: &Path,
    health_check: &ProviderHealthCheck,
) -> Result<Vec<String>, String> {
    let (inputs, mut problems) = read_inputs(store, now_seconds());
    let built = build_runtime(
        custom,
        &inputs.profiles,
        &inputs.groups,
        &inputs.policies,
        &inputs.rules,
        inputs.fallback.as_ref(),
        health_check,
    );
    match built {
        Ok(runtime) => {
            if let Err(error) = write_runtime(path, &runtime.value) {
                return Err(format!("生成运行时配置失败：{error}"));
            }
            problems.extend(runtime.warnings);
            Ok(problems)
        }
        Err(error) => Err(format!("生成运行时配置失败：{error}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::config_support::empty_mapping;

    /// A profile whose nodes are the ones the database would hold for the YAML.
    fn profile(name: &str, yaml: &str) -> ProfileSource {
        ProfileSource {
            name: name.to_string(),
            yaml: yaml.to_string(),
            name_prefix: String::new(),
            nodes: crate::features::subscription_manager::nodes::nodes_from_profile("sub", yaml),
        }
    }

    fn prefixed(name: &str, prefix: &str, yaml: &str) -> ProfileSource {
        ProfileSource {
            name: name.to_string(),
            yaml: yaml.to_string(),
            name_prefix: prefix.to_string(),
            nodes: crate::features::subscription_manager::nodes::nodes_from_profile("sub", yaml),
        }
    }

    fn custom(yaml: &str) -> Value {
        serde_yaml::from_str(yaml).unwrap()
    }

    fn get<'a>(value: &'a Value, path: &[&str]) -> Option<&'a Value> {
        path.iter()
            .try_fold(value, |current, key| current.as_mapping()?.get(*key))
    }

    fn runtime_proxy_names(runtime: &RuntimeConfig) -> Vec<String> {
        get(&runtime.value, &["proxies"])
            .and_then(Value::as_sequence)
            .unwrap()
            .iter()
            .map(|proxy| proxy["name"].as_str().unwrap().to_string())
            .collect()
    }

    /// Builds the runtime configuration with the default health check.
    fn build(custom: &Value, profiles: &[ProfileSource]) -> Result<RuntimeConfig, String> {
        build_runtime(
            custom,
            profiles,
            &[],
            &[],
            &[],
            None,
            &ProviderHealthCheck::default(),
        )
    }

    /// The built-in fallback with the members it holds.
    fn fallback(
        members: Vec<crate::features::policy_groups::PolicyMember>,
    ) -> crate::features::policy_groups::PolicyGroup {
        let mut group = crate::features::policy_groups::PolicyGroup::new(
            crate::features::node_groups::FALLBACK_EXIT_NAME.to_string(),
        );
        group.id = crate::features::node_groups::FALLBACK_EXIT_ID.to_string();
        group.members = members;
        group
    }

    /// The names of the proxy groups of the core.
    fn proxy_group_names(runtime: &RuntimeConfig) -> Vec<String> {
        get(&runtime.value, &["proxy-groups"])
            .and_then(Value::as_sequence)
            .unwrap_or(&Vec::new())
            .iter()
            .map(|group| group["name"].as_str().unwrap_or_default().to_string())
            .collect()
    }

    fn provider_names(runtime: &RuntimeConfig) -> Vec<String> {
        get(&runtime.value, &["proxy-providers"])
            .and_then(Value::as_mapping)
            .map(|providers| {
                providers
                    .keys()
                    .map(|name| name.as_str().unwrap().to_string())
                    .collect()
            })
            .unwrap_or_default()
    }

    fn provider_node_names(runtime: &RuntimeConfig, provider: &str) -> Vec<String> {
        get(&runtime.value, &["proxy-providers", provider, "payload"])
            .and_then(Value::as_sequence)
            .unwrap()
            .iter()
            .map(|proxy| proxy["name"].as_str().unwrap().to_string())
            .collect()
    }

    #[test]
    fn every_subscription_becomes_a_provider_named_after_it() {
        let runtime = build(
            &custom("mode: rule\n"),
            &[
                profile("a", "proxies:\n  - name: x\n    server: 1.1.1.1\n"),
                profile("b", "proxies:\n  - name: y\n    server: 2.2.2.2\n"),
            ],
        )
        .unwrap();
        assert_eq!(provider_names(&runtime), ["a", "b"]);
        assert_eq!(provider_node_names(&runtime, "a"), ["x"]);
        assert_eq!(provider_node_names(&runtime, "b"), ["y"]);
    }

    #[test]
    fn the_nodes_are_in_the_top_level_list_and_in_the_provider() {
        let custom = custom("mode: rule\nproxies:\n  - name: mine\n    server: 1.1.1.1\n");
        let runtime = build(
            &custom,
            &[profile(
                "sub",
                "proxies:\n  - name: 01\n    server: 2.2.2.2\n",
            )],
        )
        .unwrap();
        assert_eq!(
            runtime_proxy_names(&runtime),
            ["mine", "01"],
            "a proxy group can only name the proxies the core knows by name"
        );
        assert_eq!(provider_node_names(&runtime, "sub"), ["01"]);
    }

    /// A group with the given name, kind and conditions.
    fn group(
        name: &str,
        kind: crate::features::node_groups::GroupKind,
        value: &str,
    ) -> crate::features::node_groups::NodeGroup {
        use crate::features::node_groups::{
            Combinator, Condition, ConditionField, ConditionOperator,
        };
        crate::features::node_groups::NodeGroup {
            icon: None,
            id: "g1".to_string(),
            name: name.to_string(),
            combinator: Combinator::Any,
            nodes: Vec::new(),
            conditions: vec![Condition {
                field: ConditionField::Name,
                operator: ConditionOperator::Contains,
                value: value.to_string(),
            }],
            enabled: true,
            position: 0,
            kind,
            params: crate::features::node_groups::GroupParams::default(),
        }
    }

    #[test]
    fn a_node_group_becomes_a_proxy_group_with_its_nodes() {
        let mut group = group(
            "香港",
            crate::features::node_groups::GroupKind::UrlTest,
            "香港",
        );
        group.params = crate::features::node_groups::GroupParams {
            url: "https://example.com/204".to_string(),
            interval: 600,
            tolerance: 80,
            lazy: false,
            strategy: crate::features::node_groups::LoadBalanceStrategy::default(),
        };
        let runtime = build_runtime(
            &custom("mode: rule\n"),
            &[profile(
                "白月光",
                "proxies:\n  - name: 香港 01\n    type: vless\n  - name: 日本 01\n    type: vless\n",
            )],
            &[group],
            &[],
            &[],
            None,
            &ProviderHealthCheck::default(),
        )
        .unwrap();
        let groups = get(&runtime.value, &["proxy-groups"])
            .unwrap()
            .as_sequence()
            .unwrap();
        let group = groups[0].as_mapping().unwrap();
        assert_eq!(group.get("name"), Some(&Value::from("香港")));
        assert_eq!(group.get("type"), Some(&Value::from("url-test")));
        assert_eq!(
            group.get("url"),
            Some(&Value::from("https://example.com/204"))
        );
        assert_eq!(group.get("interval"), Some(&Value::from(600)));
        assert_eq!(group.get("tolerance"), Some(&Value::from(80)));
        assert_eq!(group.get("lazy"), Some(&Value::from(false)));
        let members = group.get("proxies").unwrap().as_sequence().unwrap();
        assert_eq!(members.len(), 1);
        assert_eq!(members[0], Value::from("香港 01"));
    }

    #[test]
    fn a_group_with_the_nodes_picked_by_hand_holds_them() {
        let mut group = group(
            "香港",
            crate::features::node_groups::GroupKind::UrlTest,
            "香港",
        );
        // The user picked the nodes by hand ✓, so the conditions do not count ✓.
        group.nodes = vec!["日本 01".to_string()];
        let runtime = build_runtime(
            &custom("mode: rule\n"),
            &[profile(
                "白月光",
                "proxies:\n  - name: 香港 01\n    type: vless\n  - name: 日本 01\n    type: vless\n",
            )],
            &[group],
            &[],
            &[],
            None,
            &ProviderHealthCheck::default(),
        )
        .unwrap();
        let groups = get(&runtime.value, &["proxy-groups"])
            .unwrap()
            .as_sequence()
            .unwrap();
        let group = groups[0].as_mapping().unwrap();
        assert_eq!(group.get("name"), Some(&Value::from("香港")));
        // The group with the nodes the user picked is a group the user chooses
        // from ✓.
        assert_eq!(group.get("type"), Some(&Value::from("select")));
        let members = group.get("proxies").unwrap().as_sequence().unwrap();
        assert_eq!(members.len(), 1);
        assert_eq!(members[0], Value::from("日本 01"));
    }

    #[test]
    fn a_node_that_is_not_there_is_not_a_member_of_the_group() {
        let mut group = group(
            "香港",
            crate::features::node_groups::GroupKind::Select,
            "香港",
        );
        group.nodes = vec!["香港 01".to_string(), "已经没有的节点".to_string()];
        let runtime = build_runtime(
            &custom("mode: rule\n"),
            &[profile(
                "白月光",
                "proxies:\n  - name: 香港 01\n    type: vless\n",
            )],
            &[group],
            &[],
            &[],
            None,
            &ProviderHealthCheck::default(),
        )
        .unwrap();
        let groups = get(&runtime.value, &["proxy-groups"])
            .unwrap()
            .as_sequence()
            .unwrap();
        let members = groups[0]
            .as_mapping()
            .unwrap()
            .get("proxies")
            .unwrap()
            .as_sequence()
            .unwrap();
        assert_eq!(members.len(), 1);
        assert_eq!(members[0], Value::from("香港 01"));
    }

    #[test]
    fn a_group_with_an_icon_writes_it_into_the_proxy_group() {
        let mut group = group(
            "香港",
            crate::features::node_groups::GroupKind::Select,
            "香港",
        );
        group.icon = Some("https://example.com/hongkong.png".to_string());
        let mut policy = crate::features::policy_groups::PolicyGroup {
            icon: None,
            default_selected: None,
            id: "p1".to_string(),
            name: "流媒体".to_string(),
            kind: crate::features::node_groups::GroupKind::Select,
            params: crate::features::node_groups::GroupParams::default(),
            members: vec![],
            enabled: true,
            position: 0,
        };
        policy.icon = Some("https://example.com/streaming.png".to_string());
        let runtime = build_runtime(
            &custom("mode: rule\n"),
            &[profile(
                "白月光",
                "proxies:\n  - name: 香港 01\n    type: vless\n",
            )],
            &[group],
            &[policy],
            &[],
            None,
            &ProviderHealthCheck::default(),
        )
        .unwrap();
        let groups = get(&runtime.value, &["proxy-groups"])
            .unwrap()
            .as_sequence()
            .unwrap();
        let icons: Vec<Option<&Value>> = groups
            .iter()
            .map(|group| group.as_mapping().unwrap().get("icon"))
            .collect();
        assert_eq!(
            icons,
            [
                Some(&Value::from("https://example.com/hongkong.png")),
                // The built-in fallback group has no icon.
                None,
                Some(&Value::from("https://example.com/streaming.png")),
            ]
        );
    }

    /// A policy group that says which proxy it points at when the core
    /// starts writes it ✓; a group that does not say writes nothing ✓.
    #[test]
    fn a_policy_group_with_a_default_selection_writes_it_into_the_proxy_group() {
        let mut policy = policy(
            "国内网站",
            vec![crate::features::policy_groups::PolicyMember::Node {
                id: "sub/01".to_string(),
            }],
        );
        policy.default_selected = Some("DIRECT".to_string());
        let runtime = build_runtime(
            &custom("mode: rule\n"),
            &[profile("sub", "proxies:\n  - name: 01\n    type: vless\n")],
            &[],
            &[policy],
            &[],
            None,
            &ProviderHealthCheck::default(),
        )
        .unwrap();
        let groups = get(&runtime.value, &["proxy-groups"])
            .unwrap()
            .as_sequence()
            .unwrap();
        let domestic = groups
            .iter()
            .find(|group| group["name"].as_str() == Some("国内网站"))
            .expect("the group is there")
            .as_mapping()
            .unwrap();
        assert_eq!(
            domestic.get("default-selected"),
            Some(&Value::from("DIRECT"))
        );
        // The group that does not say writes nothing ✓.
        let other = groups
            .iter()
            .find(|group| group["name"].as_str() == Some("漏网之鱼"))
            .expect("the group is there")
            .as_mapping()
            .unwrap();
        assert!(other.get("default-selected").is_none());
    }

    #[test]
    fn a_group_without_an_icon_writes_none() {
        let runtime = build_runtime(
            &custom("mode: rule\n"),
            &[profile(
                "白月光",
                "proxies:\n  - name: 香港 01\n    type: vless\n",
            )],
            &[group(
                "香港",
                crate::features::node_groups::GroupKind::Select,
                "香港",
            )],
            &[],
            &[],
            None,
            &ProviderHealthCheck::default(),
        )
        .unwrap();
        let groups = get(&runtime.value, &["proxy-groups"])
            .unwrap()
            .as_sequence()
            .unwrap();
        assert!(groups
            .iter()
            .all(|group| group.as_mapping().unwrap().get("icon").is_none()));
    }

    #[test]
    fn a_group_without_matching_nodes_is_left_out() {
        let runtime = build_runtime(
            &custom("mode: rule\n"),
            &[profile("sub", "proxies:\n  - name: 01\n    type: vless\n")],
            &[group(
                "没有节点",
                crate::features::node_groups::GroupKind::Select,
                "没有",
            )],
            &[],
            &[],
            None,
            &ProviderHealthCheck::default(),
        )
        .unwrap();
        assert_eq!(proxy_group_names(&runtime), ["漏网之鱼"]);
        assert_eq!(runtime.warnings.len(), 1);
        assert!(
            runtime.warnings[0].contains("没有匹配的节点"),
            "{:?}",
            runtime.warnings
        );
    }

    #[test]
    fn a_group_with_the_name_of_a_node_is_left_out() {
        let runtime = build_runtime(
            &custom("mode: rule\n"),
            &[profile("sub", "proxies:\n  - name: 01\n    type: vless\n")],
            &[group(
                "01",
                crate::features::node_groups::GroupKind::Select,
                "01",
            )],
            &[],
            &[],
            None,
            &ProviderHealthCheck::default(),
        )
        .unwrap();
        assert_eq!(proxy_group_names(&runtime), ["漏网之鱼"]);
        assert!(
            runtime.warnings[0].contains("重名"),
            "{:?}",
            runtime.warnings
        );
    }

    #[test]
    fn a_disabled_group_is_not_a_proxy_group() {
        let mut group = group(
            "香港",
            crate::features::node_groups::GroupKind::Select,
            "01",
        );
        group.enabled = false;
        let runtime = build_runtime(
            &custom("mode: rule\n"),
            &[profile("sub", "proxies:\n  - name: 01\n    type: vless\n")],
            &[group],
            &[],
            &[],
            None,
            &ProviderHealthCheck::default(),
        )
        .unwrap();
        assert_eq!(proxy_group_names(&runtime), ["漏网之鱼"]);
    }

    /// A policy group with the given name and members.
    fn policy(
        name: &str,
        members: Vec<crate::features::policy_groups::PolicyMember>,
    ) -> crate::features::policy_groups::PolicyGroup {
        crate::features::policy_groups::PolicyGroup {
            icon: None,
            default_selected: None,
            id: format!("p-{name}"),
            name: name.to_string(),
            kind: crate::features::node_groups::GroupKind::Select,
            params: crate::features::node_groups::GroupParams::default(),
            members,
            enabled: true,
            position: 0,
        }
    }

    /// The members of one proxy group of the core.
    fn proxy_group_members(runtime: &RuntimeConfig, name: &str) -> Vec<String> {
        get(&runtime.value, &["proxy-groups"])
            .and_then(Value::as_sequence)
            .unwrap()
            .iter()
            .find(|group| group["name"].as_str() == Some(name))
            .and_then(|group| group.get("proxies"))
            .and_then(Value::as_sequence)
            .unwrap()
            .iter()
            .map(|proxy| proxy.as_str().unwrap().to_string())
            .collect()
    }

    #[test]
    fn a_policy_group_becomes_a_proxy_group_with_direct_and_reject() {
        let runtime = build_runtime(
            &custom("mode: rule\n"),
            &[profile("sub", "proxies:\n  - name: 01\n    type: vless\n")],
            &[],
            &[policy(
                "我的策略",
                vec![crate::features::policy_groups::PolicyMember::Node {
                    id: "sub/01".to_string(),
                }],
            )],
            &[],
            None,
            &ProviderHealthCheck::default(),
        )
        .unwrap();
        assert_eq!(
            proxy_group_members(&runtime, "我的策略"),
            ["01", "DIRECT", "REJECT"]
        );
    }

    #[test]
    fn a_policy_group_member_that_is_gone_is_left_out() {
        // The node the member points at is not in the database any more, so the
        // core does not know it either. Naming it would stop the core.
        let runtime = build_runtime(
            &custom("mode: rule\n"),
            &[profile("sub", "proxies:\n  - name: 01\n    type: vless\n")],
            &[],
            &[policy(
                "我的策略",
                vec![
                    crate::features::policy_groups::PolicyMember::Node {
                        id: "sub/gone".to_string(),
                    },
                    crate::features::policy_groups::PolicyMember::Node {
                        id: "sub/01".to_string(),
                    },
                ],
            )],
            &[],
            None,
            &ProviderHealthCheck::default(),
        )
        .unwrap();
        assert_eq!(
            proxy_group_members(&runtime, "我的策略"),
            ["01", "DIRECT", "REJECT"]
        );
        assert!(
            runtime
                .warnings
                .iter()
                .any(|warning| warning.contains("已不存在")),
            "{:?}",
            runtime.warnings
        );
    }

    #[test]
    fn a_policy_group_member_that_is_a_gone_exit_group_is_left_out() {
        // The exit group the member points at was deleted, so it has no proxy
        // group the core could name.
        let runtime = build_runtime(
            &custom("mode: rule\n"),
            &[profile("sub", "proxies:\n  - name: 01\n    type: vless\n")],
            &[],
            &[policy(
                "我的策略",
                vec![
                    crate::features::policy_groups::PolicyMember::Group {
                        id: "gone".to_string(),
                    },
                    crate::features::policy_groups::PolicyMember::Node {
                        id: "sub/01".to_string(),
                    },
                ],
            )],
            &[],
            None,
            &ProviderHealthCheck::default(),
        )
        .unwrap();
        assert_eq!(
            proxy_group_members(&runtime, "我的策略"),
            ["01", "DIRECT", "REJECT"]
        );
        assert!(
            runtime
                .warnings
                .iter()
                .any(|warning| warning.contains("已不存在")),
            "{:?}",
            runtime.warnings
        );
    }

    #[test]
    fn the_built_in_group_does_not_reach_itself() {
        // A group that names itself is refused by the core, so the member that
        // points at the built-in group is left out of the built-in group.
        let mut default = policy(
            crate::features::policy_groups::DEFAULT_GROUP_NAME,
            vec![
                crate::features::policy_groups::PolicyMember::Group {
                    id: crate::features::policy_groups::DEFAULT_GROUP_ID.to_string(),
                },
                crate::features::policy_groups::PolicyMember::Node {
                    id: "sub/01".to_string(),
                },
            ],
        );
        default.id = crate::features::policy_groups::DEFAULT_GROUP_ID.to_string();
        let runtime = build_runtime(
            &custom("mode: rule\n"),
            &[profile("sub", "proxies:\n  - name: 01\n    type: vless\n")],
            &[],
            &[default],
            &[],
            None,
            &ProviderHealthCheck::default(),
        )
        .unwrap();
        assert_eq!(
            proxy_group_members(&runtime, crate::features::policy_groups::DEFAULT_GROUP_NAME),
            ["01", "DIRECT", "REJECT"]
        );
    }

    #[test]
    fn a_policy_group_can_point_at_the_built_in_exit_group() {
        let runtime = build_runtime(
            &custom("mode: rule\n"),
            &[profile("sub", "proxies:\n  - name: 01\n    type: vless\n")],
            &[],
            &[policy(
                "我的策略",
                vec![crate::features::policy_groups::PolicyMember::Group {
                    id: crate::features::node_groups::FALLBACK_EXIT_ID.to_string(),
                }],
            )],
            &[],
            None,
            &ProviderHealthCheck::default(),
        )
        .unwrap();
        assert_eq!(
            proxy_group_members(&runtime, "我的策略"),
            ["漏网之鱼", "DIRECT", "REJECT"]
        );
    }

    #[test]
    fn a_rule_that_points_at_a_policy_group_that_was_left_out_is_left_out() {
        // The policy group has the same name as a node, so it did not become a
        // proxy group. A rule pointing at it would stop the core.
        let runtime = build_runtime(
            &custom("mode: rule\n"),
            &[profile("sub", "proxies:\n  - name: 01\n    type: vless\n")],
            &[],
            &[policy(
                "01",
                vec![crate::features::policy_groups::PolicyMember::Node {
                    id: "sub/01".to_string(),
                }],
            )],
            &[rule(
                crate::features::routing_rules::RuleKind::Domain,
                "example.com",
                "p-01",
            )],
            None,
            &ProviderHealthCheck::default(),
        )
        .unwrap();
        assert!(rule_lines(&runtime).is_empty());
        assert!(
            runtime
                .warnings
                .iter()
                .any(|warning| warning.contains("目标策略组")),
            "{:?}",
            runtime.warnings
        );
    }

    #[test]
    fn the_rule_set_of_a_rule_is_written_into_the_configuration() {
        let mut rule = rule(
            crate::features::routing_rules::RuleKind::RuleSet,
            "hk-media",
            "p-01",
        );
        rule.rule_set = Some(crate::features::routing_rules::RuleSet {
            kind: crate::features::routing_rules::RuleSetKind::Http,
            url: "https://example.com/hk-media.txt".to_string(),
            behavior: crate::features::routing_rules::RuleSetBehavior::Classical,
            format: crate::features::routing_rules::RuleSetFormat::Text,
            interval: 86400,
            path: "./ruleset/hk-media.txt".to_string(),
            payload: String::new(),
        });
        let runtime = build_runtime(
            &custom("mode: rule\n"),
            &[profile("sub", "proxies:\n  - name: 01\n    type: vless\n")],
            &[],
            &[policy("01", vec![])],
            &[rule],
            None,
            &ProviderHealthCheck::default(),
        )
        .unwrap();
        let providers = runtime
            .value
            .get("rule-providers")
            .and_then(Value::as_mapping)
            .expect("the rule set is written");
        let set = providers
            .get("hk-media")
            .and_then(Value::as_mapping)
            .expect("the rule set is there");
        assert_eq!(set.get("type").and_then(Value::as_str), Some("http"));
        assert_eq!(
            set.get("url").and_then(Value::as_str),
            Some("https://example.com/hk-media.txt")
        );
        assert_eq!(
            set.get("behavior").and_then(Value::as_str),
            Some("classical")
        );
        assert_eq!(set.get("format").and_then(Value::as_str), Some("text"));
        assert_eq!(set.get("interval").and_then(Value::as_u64), Some(86400));
        assert_eq!(
            set.get("path").and_then(Value::as_str),
            Some("./ruleset/hk-media.txt")
        );
    }

    #[test]
    fn a_policy_group_names_the_node_group_it_points_at() {
        let node_group = group(
            "香港",
            crate::features::node_groups::GroupKind::Select,
            "香港",
        );
        let runtime = build_runtime(
            &custom("mode: rule\n"),
            &[profile(
                "sub",
                "proxies:\n  - name: 香港 01\n    type: vless\n  - name: 日本 01\n    type: vless\n",
            )],
            &[node_group],
            &[policy(
                "我的策略",
                vec![crate::features::policy_groups::PolicyMember::Group {
                    id: "g1".to_string(),
                }],
            )],
            &[],
            None,
            &ProviderHealthCheck::default(),
        )
        .unwrap();
        // The node group is named by its own proxy group, so the core nests
        // the groups instead of listing the same nodes twice.
        assert_eq!(
            proxy_group_members(&runtime, "我的策略"),
            ["香港", "DIRECT", "REJECT"]
        );
    }

    #[test]
    fn the_groups_are_nested_the_way_the_traffic_goes() {
        use crate::features::policy_groups::{default_member, PolicyMember};
        // Two exit groups ✓.
        let mut hong = group(
            "HK香港",
            crate::features::node_groups::GroupKind::Select,
            "01",
        );
        hong.id = "g-hk".to_string();
        let mut taiwan = group(
            "TW台湾",
            crate::features::node_groups::GroupKind::Select,
            "01",
        );
        taiwan.id = "g-tw".to_string();
        // The built-in policy group with the exit groups ✓.
        let mut default = policy(
            "默认节点",
            vec![
                PolicyMember::Group {
                    id: "g-hk".to_string(),
                },
                PolicyMember::Group {
                    id: "g-tw".to_string(),
                },
            ],
        );
        default.id = crate::features::policy_groups::DEFAULT_GROUP_ID.to_string();
        // A policy group ✓, which holds the built-in one first ✓.
        let media = policy(
            "媒体",
            vec![
                default_member(),
                PolicyMember::Group {
                    id: "g-hk".to_string(),
                },
                PolicyMember::Group {
                    id: "g-tw".to_string(),
                },
            ],
        );
        // The built-in fallback ✓, with the built-in policy group and the
        // exit groups ✓.
        let fallback = fallback(vec![
            crate::features::policy_groups::default_member(),
            PolicyMember::Group {
                id: "g-hk".to_string(),
            },
            PolicyMember::Group {
                id: "g-tw".to_string(),
            },
        ]);
        let runtime = build_runtime(
            &custom("mode: rule\n"),
            &[profile("sub", "proxies:\n  - name: 01\n    type: vless\n")],
            &[hong, taiwan],
            &[default, media],
            &[],
            Some(&fallback),
            &ProviderHealthCheck::default(),
        )
        .unwrap();
        // The built-in policy group holds the exit groups ✓.
        assert_eq!(
            proxy_group_members(&runtime, "默认节点"),
            ["HK香港", "TW台湾", "DIRECT", "REJECT"]
        );
        // The built-in fallback holds the built-in policy group and the exit
        // groups ✓, so the traffic that matches no rule goes out through one
        // of them ✓.
        assert_eq!(
            proxy_group_members(&runtime, "漏网之鱼"),
            ["默认节点", "HK香港", "TW台湾", "DIRECT", "REJECT"]
        );
        // The policy group holds the built-in policy group first ✓.
        assert_eq!(
            proxy_group_members(&runtime, "媒体"),
            ["默认节点", "HK香港", "TW台湾", "DIRECT", "REJECT"]
        );
    }

    #[test]
    fn the_built_in_group_does_not_hold_itself() {
        use crate::features::policy_groups::{default_member, PolicyMember};
        // The built-in policy group holds the built-in fallback ✓: then the
        // fallback cannot hold the built-in policy group back ✓, because the
        // core refuses to start with a group that reaches itself ✓.
        let mut default = policy(
            "默认节点",
            vec![PolicyMember::Group {
                id: crate::features::node_groups::FALLBACK_EXIT_ID.to_string(),
            }],
        );
        default.id = crate::features::policy_groups::DEFAULT_GROUP_ID.to_string();
        let mut hong = group(
            "HK香港",
            crate::features::node_groups::GroupKind::Select,
            "01",
        );
        hong.id = "g-hk".to_string();
        // The built-in fallback holds the built-in policy group ✓.
        let fallback = fallback(vec![crate::features::policy_groups::default_member()]);
        let runtime = build_runtime(
            &custom("mode: rule\n"),
            &[profile("sub", "proxies:\n  - name: 01\n    type: vless\n")],
            &[hong],
            &[default],
            &[],
            Some(&fallback),
            &ProviderHealthCheck::default(),
        )
        .unwrap();
        // The fallback does not hold the built-in policy group ✓, because
        // that one holds the fallback ✓.
        assert_eq!(
            proxy_group_members(&runtime, "漏网之鱼"),
            ["DIRECT", "REJECT"]
        );
        // The built-in policy group holds the fallback ✓.
        assert_eq!(
            proxy_group_members(&runtime, "默认节点"),
            ["漏网之鱼", "DIRECT", "REJECT"]
        );
        // The default member of a policy group is the built-in one ✓.
        assert_eq!(
            default_member(),
            PolicyMember::Group {
                id: crate::features::policy_groups::DEFAULT_GROUP_ID.to_string(),
            }
        );
    }

    #[test]
    fn the_built_in_group_holds_the_exit_groups_and_comes_before_the_policy_groups() {
        let node_group = group(
            "香港",
            crate::features::node_groups::GroupKind::Select,
            "01",
        );
        // The built-in fallback holds the exit group ✓.
        let fallback = fallback(vec![crate::features::policy_groups::PolicyMember::Group {
            id: "g1".to_string(),
        }]);
        let runtime = build_runtime(
            &custom("mode: rule\n"),
            &[profile("sub", "proxies:\n  - name: 01\n    type: vless\n")],
            &[node_group],
            &[policy(
                "我的策略",
                vec![crate::features::policy_groups::PolicyMember::Node {
                    id: "sub/01".to_string(),
                }],
            )],
            &[],
            Some(&fallback),
            &ProviderHealthCheck::default(),
        )
        .unwrap();
        let names = proxy_group_names(&runtime);
        // The built-in group is an exit group, so it comes before the policy
        // groups that may point at it.
        assert_eq!(names, ["香港", "漏网之鱼", "我的策略"]);
        // The built-in group holds the exit groups ✓, so the traffic that
        // matches no rule goes out through one of them ✓.
        assert_eq!(
            proxy_group_members(&runtime, "漏网之鱼"),
            ["香港", "DIRECT", "REJECT"]
        );
    }

    #[test]
    fn the_built_in_group_is_there_without_any_policy_group() {
        let runtime = build_runtime(
            &custom("mode: rule\n"),
            &[profile("sub", "proxies:\n  - name: 01\n    type: vless\n")],
            &[],
            &[],
            &[],
            None,
            &ProviderHealthCheck::default(),
        )
        .unwrap();
        assert_eq!(proxy_group_names(&runtime), ["漏网之鱼"]);
        // There is no exit group, so the group holds the core's own entries ✓.
        assert_eq!(
            proxy_group_members(&runtime, "漏网之鱼"),
            ["DIRECT", "REJECT"]
        );
    }

    #[test]
    fn the_built_in_group_is_there_without_anything_to_catch() {
        // The group is always written ✓: the traffic that matches no rule
        // always has a way out ✓.
        let runtime = build_runtime(
            &custom("mode: rule\n"),
            &[],
            &[],
            &[],
            &[],
            None,
            &ProviderHealthCheck::default(),
        )
        .unwrap();
        assert_eq!(proxy_group_names(&runtime), ["漏网之鱼"]);
        assert_eq!(
            proxy_group_members(&runtime, "漏网之鱼"),
            ["DIRECT", "REJECT"]
        );
    }

    #[test]
    fn the_built_in_group_is_a_select_group() {
        let runtime = build_runtime(
            &custom("mode: rule\n"),
            &[profile("sub", "proxies:\n  - name: 01\n    type: vless\n")],
            &[],
            &[],
            &[],
            None,
            &ProviderHealthCheck::default(),
        )
        .unwrap();
        let fallback = get(&runtime.value, &["proxy-groups"])
            .unwrap()
            .as_sequence()
            .unwrap()
            .iter()
            .find(|group| group["name"].as_str() == Some("漏网之鱼"))
            .unwrap();
        assert_eq!(fallback.get("type"), Some(&Value::from("select")));
    }

    #[test]
    fn a_disabled_policy_group_is_not_a_proxy_group() {
        let mut policy = policy(
            "我的策略",
            vec![crate::features::policy_groups::PolicyMember::Node {
                id: "sub/01".to_string(),
            }],
        );
        policy.enabled = false;
        let runtime = build_runtime(
            &custom("mode: rule\n"),
            &[profile("sub", "proxies:\n  - name: 01\n    type: vless\n")],
            &[],
            &[policy],
            &[],
            None,
            &ProviderHealthCheck::default(),
        )
        .unwrap();
        assert_eq!(proxy_group_names(&runtime), ["漏网之鱼"]);
    }

    #[test]
    fn a_policy_group_with_the_name_of_the_built_in_group_is_left_out() {
        let runtime = build_runtime(
            &custom("mode: rule\n"),
            &[profile("sub", "proxies:\n  - name: 01\n    type: vless\n")],
            &[],
            &[policy(
                "漏网之鱼",
                vec![crate::features::policy_groups::PolicyMember::Node {
                    id: "sub/01".to_string(),
                }],
            )],
            &[],
            None,
            &ProviderHealthCheck::default(),
        )
        .unwrap();
        assert_eq!(proxy_group_names(&runtime), ["漏网之鱼"]);
        assert!(
            runtime
                .warnings
                .iter()
                .any(|warning| warning.contains("重名")),
            "{:?}",
            runtime.warnings
        );
    }

    /// A routing rule with the given kind, value and target.
    fn rule(
        kind: crate::features::routing_rules::RuleKind,
        value: &str,
        target: &str,
    ) -> crate::features::routing_rules::RoutingRule {
        crate::features::routing_rules::RoutingRule {
            no_resolve: false,
            src: false,
            rule_set: None,
            id: format!("r-{value}"),
            kind,
            value: value.to_string(),
            target: target.to_string(),
            enabled: true,
            position: 0,
        }
    }

    /// The routing rules of the core.
    fn rule_lines(runtime: &RuntimeConfig) -> Vec<String> {
        get(&runtime.value, &["rules"])
            .and_then(Value::as_sequence)
            .unwrap_or(&Vec::new())
            .iter()
            .map(|line| line.as_str().unwrap().to_string())
            .collect()
    }

    #[test]
    fn a_rule_points_at_the_policy_group_by_its_name() {
        let runtime = build_runtime(
            &custom("mode: rule\n"),
            &[profile("sub", "proxies:\n  - name: 01\n    type: vless\n")],
            &[],
            &[policy(
                "我的策略",
                vec![crate::features::policy_groups::PolicyMember::Node {
                    id: "sub/01".to_string(),
                }],
            )],
            &[rule(
                crate::features::routing_rules::RuleKind::DomainSuffix,
                "google.com",
                "p-我的策略",
            )],
            None,
            &ProviderHealthCheck::default(),
        )
        .unwrap();
        assert_eq!(rule_lines(&runtime), ["DOMAIN-SUFFIX,google.com,我的策略"]);
    }

    #[test]
    fn a_rule_may_point_at_direct_and_reject() {
        let runtime = build_runtime(
            &custom("mode: rule\n"),
            &[profile("sub", "proxies:\n  - name: 01\n    type: vless\n")],
            &[],
            &[],
            &[
                rule(
                    crate::features::routing_rules::RuleKind::Geoip,
                    "CN",
                    "DIRECT",
                ),
                rule(
                    crate::features::routing_rules::RuleKind::Match,
                    "",
                    "REJECT",
                ),
            ],
            None,
            &ProviderHealthCheck::default(),
        )
        .unwrap();
        assert_eq!(rule_lines(&runtime), ["GEOIP,CN,DIRECT", "MATCH,REJECT"]);
    }

    #[test]
    fn a_disabled_rule_is_not_written() {
        let mut disabled = rule(
            crate::features::routing_rules::RuleKind::Domain,
            "example.com",
            "DIRECT",
        );
        disabled.enabled = false;
        let runtime = build_runtime(
            &custom("mode: rule\n"),
            &[profile("sub", "proxies:\n  - name: 01\n    type: vless\n")],
            &[],
            &[],
            &[disabled],
            None,
            &ProviderHealthCheck::default(),
        )
        .unwrap();
        assert!(rule_lines(&runtime).is_empty());
    }

    #[test]
    fn a_rule_that_points_at_a_missing_group_is_left_out() {
        let runtime = build_runtime(
            &custom("mode: rule\n"),
            &[profile("sub", "proxies:\n  - name: 01\n    type: vless\n")],
            &[],
            &[],
            &[rule(
                crate::features::routing_rules::RuleKind::Domain,
                "example.com",
                "gone",
            )],
            None,
            &ProviderHealthCheck::default(),
        )
        .unwrap();
        assert!(rule_lines(&runtime).is_empty());
        assert!(
            runtime
                .warnings
                .iter()
                .any(|warning| warning.contains("目标策略组")),
            "{:?}",
            runtime.warnings
        );
    }

    #[test]
    fn the_rules_keep_the_order_they_are_given_in() {
        let runtime = build_runtime(
            &custom("mode: rule\n"),
            &[profile("sub", "proxies:\n  - name: 01\n    type: vless\n")],
            &[],
            &[],
            &[
                rule(
                    crate::features::routing_rules::RuleKind::Domain,
                    "a.com",
                    "DIRECT",
                ),
                rule(
                    crate::features::routing_rules::RuleKind::Domain,
                    "b.com",
                    "DIRECT",
                ),
                rule(
                    crate::features::routing_rules::RuleKind::Domain,
                    "c.com",
                    "DIRECT",
                ),
            ],
            None,
            &ProviderHealthCheck::default(),
        )
        .unwrap();
        assert_eq!(
            rule_lines(&runtime),
            [
                "DOMAIN,a.com,DIRECT",
                "DOMAIN,b.com,DIRECT",
                "DOMAIN,c.com,DIRECT"
            ]
        );
    }

    #[test]
    fn a_rule_that_points_at_a_disabled_group_is_left_out() {
        let mut policy = policy(
            "我的策略",
            vec![crate::features::policy_groups::PolicyMember::Node {
                id: "sub/01".to_string(),
            }],
        );
        policy.enabled = false;
        let runtime = build_runtime(
            &custom("mode: rule\n"),
            &[profile("sub", "proxies:\n  - name: 01\n    type: vless\n")],
            &[],
            &[policy],
            &[rule(
                crate::features::routing_rules::RuleKind::Domain,
                "example.com",
                "p-我的策略",
            )],
            None,
            &ProviderHealthCheck::default(),
        )
        .unwrap();
        assert!(
            rule_lines(&runtime).is_empty(),
            "a disabled group is not a proxy group, so the rule cannot point at it"
        );
        assert!(
            runtime
                .warnings
                .iter()
                .any(|warning| warning.contains("目标策略组")),
            "{:?}",
            runtime.warnings
        );
    }

    #[test]
    fn a_provider_keeps_the_health_check_the_application_asked_for() {
        let check = ProviderHealthCheck {
            url: "https://example.com/204".to_string(),
            timeout_ms: 3000,
        };
        let runtime = build_runtime(
            &custom("mode: rule\n"),
            &[profile(
                "sub",
                "proxies:\n  - name: 01\n    server: 2.2.2.2\n",
            )],
            &[],
            &[],
            &[],
            None,
            &check,
        )
        .unwrap();
        let provider = get(&runtime.value, &["proxy-providers", "sub"]).unwrap();
        assert_eq!(provider["type"], Value::from("inline"));
        let health = provider["health-check"].as_mapping().unwrap();
        assert_eq!(health.get("enable"), Some(&Value::from(false)));
        assert_eq!(
            health.get("url"),
            Some(&Value::from("https://example.com/204"))
        );
        assert_eq!(health.get("timeout"), Some(&Value::from(3000)));
    }

    #[test]
    fn prefix_is_added_to_profile_node_names_only() {
        let custom = custom("mode: rule\nproxies:\n  - name: mine\n    server: 1.1.1.1\n");
        let runtime = build(
            &custom,
            &[prefixed(
                "sub",
                "HK ",
                "proxies:\n  - name: 01\n    server: 2.2.2.2\n",
            )],
        )
        .unwrap();
        assert_eq!(runtime_proxy_names(&runtime), ["mine", "HK 01"]);
        assert_eq!(provider_node_names(&runtime, "sub"), ["HK 01"]);
    }

    #[test]
    fn empty_prefix_leaves_node_names_unchanged() {
        let runtime = build(
            &custom("mode: rule\n"),
            &[prefixed(
                "sub",
                "",
                "proxies:\n  - name: 01\n    server: 2.2.2.2\n",
            )],
        )
        .unwrap();
        assert_eq!(provider_node_names(&runtime, "sub"), ["01"]);
    }

    #[test]
    fn prefix_applies_per_subscription() {
        let runtime = build(
            &custom("mode: rule\n"),
            &[
                prefixed("a", "A-", "proxies:\n  - name: x\n    server: 1.1.1.1\n"),
                prefixed("b", "B-", "proxies:\n  - name: x\n    server: 2.2.2.2\n"),
            ],
        )
        .unwrap();
        assert_eq!(provider_node_names(&runtime, "a"), ["A-x"]);
        assert_eq!(provider_node_names(&runtime, "b"), ["B-x"]);
    }

    #[test]
    fn a_subscription_without_nodes_produces_no_provider() {
        let runtime = build(&custom("mode: rule\n"), &[profile("empty", "proxies:\n")]).unwrap();
        assert!(provider_names(&runtime).is_empty());
        assert_eq!(runtime.warnings.len(), 1);
        assert!(
            runtime.warnings[0].contains("empty"),
            "{:?}",
            runtime.warnings
        );
    }

    #[test]
    fn two_subscriptions_with_the_same_name_keep_the_first_provider() {
        let runtime = build(
            &custom("mode: rule\n"),
            &[
                profile("same", "proxies:\n  - name: first\n    server: 1.1.1.1\n"),
                profile("same", "proxies:\n  - name: second\n    server: 2.2.2.2\n"),
            ],
        )
        .unwrap();
        assert_eq!(provider_names(&runtime), ["same"]);
        assert_eq!(provider_node_names(&runtime, "same"), ["first"]);
        assert_eq!(runtime.warnings.len(), 1);
        assert!(
            runtime.warnings[0].contains("same"),
            "{:?}",
            runtime.warnings
        );
    }

    #[test]
    fn concatenates_proxies_in_order_without_deduplication() {
        let custom = custom("mode: rule\nproxies:\n  - name: a\n    server: 1.1.1.1\n");
        let profiles = [
            profile("s1", "proxies:\n  - name: b\n    server: 2.2.2.2\n"),
            profile("s2", "proxies:\n  - name: a\n    server: 3.3.3.3\n"),
        ];
        let runtime = build(&custom, &profiles).unwrap();
        let names: Vec<_> = get(&runtime.value, &["proxies"])
            .unwrap()
            .as_sequence()
            .unwrap()
            .iter()
            .map(|proxy| proxy["name"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(names, ["a", "b", "a"]);
        assert_eq!(provider_node_names(&runtime, "s1"), ["b"]);
        assert_eq!(provider_node_names(&runtime, "s2"), ["a"]);
        assert!(runtime.warnings.is_empty());
    }

    #[test]
    fn merges_proxy_server_nameserver_without_duplicates() {
        let custom = custom("dns:\n  proxy-server-nameserver:\n    - https://a/dns-query\n");
        let profiles = [profile(
            "s1",
            "dns:\n  proxy-server-nameserver:\n    - https://a/dns-query\n    - https://b/dns-query\n",
        )];
        let runtime = build(&custom, &profiles).unwrap();
        let servers = get(&runtime.value, &["dns", "proxy-server-nameserver"]).unwrap();
        assert_eq!(
            servers,
            &Value::Sequence(vec![
                Value::from("https://a/dns-query"),
                Value::from("https://b/dns-query"),
            ])
        );
    }

    #[test]
    fn keeps_existing_policy_and_does_not_generate_one() {
        let custom = custom(
            "dns:\n  proxy-server-nameserver:\n    - 1.1.1.1\n  proxy-server-nameserver-policy:\n    node.example.com: 114.114.114.114\n",
        );
        let profiles = [profile(
            "s1",
            "proxies:\n  - name: n\n    server: other.example.com\n",
        )];
        let runtime = build(&custom, &profiles).unwrap();
        let policy = get(&runtime.value, &["dns", "proxy-server-nameserver-policy"])
            .unwrap()
            .as_mapping()
            .unwrap();
        assert_eq!(policy.len(), 1);
        assert_eq!(
            policy.get("node.example.com"),
            Some(&Value::from("114.114.114.114"))
        );
    }

    #[test]
    fn custom_policy_overrides_subscription_policy_for_same_key() {
        let custom = custom(
            "dns:\n  proxy-server-nameserver:\n    - 1.1.1.1\n  proxy-server-nameserver-policy:\n    a.example.com: 114.114.114.114\n",
        );
        let profiles = [profile(
            "s1",
            "dns:\n  proxy-server-nameserver-policy:\n    a.example.com: 9.9.9.9\n    b.example.com: 8.8.8.8\n",
        )];
        let runtime = build(&custom, &profiles).unwrap();
        let policy = get(&runtime.value, &["dns", "proxy-server-nameserver-policy"])
            .unwrap()
            .as_mapping()
            .unwrap();
        assert_eq!(
            policy.get("a.example.com"),
            Some(&Value::from("114.114.114.114"))
        );
        assert_eq!(policy.get("b.example.com"), Some(&Value::from("8.8.8.8")));
    }

    #[test]
    fn generates_policy_for_domain_servers_only() {
        let custom = custom("dns:\n  proxy-server-nameserver:\n    - https://doh.pub/dns-query\n");
        let profiles = [profile(
            "s1",
            "proxies:\n  - name: d\n    server: node.example.com\n  - name: v4\n    server: 1.2.3.4\n  - name: v6\n    server: '2001:db8::1'\n  - name: dup\n    server: node.example.com\n",
        )];
        let runtime = build(&custom, &profiles).unwrap();
        let policy = get(&runtime.value, &["dns", "proxy-server-nameserver-policy"])
            .unwrap()
            .as_mapping()
            .unwrap();
        assert_eq!(policy.len(), 1);
        assert_eq!(
            policy.get("node.example.com"),
            Some(&Value::Sequence(vec![Value::from(
                "https://doh.pub/dns-query"
            )]))
        );
    }

    #[test]
    fn no_policy_without_proxy_server_nameserver() {
        let custom = custom("mode: rule\n");
        let profiles = [profile(
            "s1",
            "proxies:\n  - name: d\n    server: node.example.com\n",
        )];
        let runtime = build(&custom, &profiles).unwrap();
        assert!(get(&runtime.value, &["dns", "proxy-server-nameserver-policy"]).is_none());
        assert!(get(&runtime.value, &["dns", "proxy-server-nameserver"]).is_none());
    }

    #[test]
    fn skips_invalid_profiles_with_warnings() {
        let custom = custom("mode: rule\n");
        let profiles = [
            profile("bad-yaml", "proxies: [\n"),
            profile("bad-proxies", "proxies: not-a-list\n"),
            profile("good", "proxies:\n  - name: ok\n    server: 1.1.1.1\n"),
        ];
        let runtime = build(&custom, &profiles).unwrap();
        assert_eq!(runtime.warnings.len(), 2);
        assert!(runtime.warnings[0].contains("bad-yaml"));
        assert!(runtime.warnings[1].contains("bad-proxies"));
        assert_eq!(provider_names(&runtime), ["good"]);
        assert_eq!(provider_node_names(&runtime, "good"), ["ok"]);
    }

    #[test]
    fn node_without_server_is_skipped_for_policy() {
        let custom = custom("dns:\n  proxy-server-nameserver:\n    - 1.1.1.1\n");
        let profiles = [profile(
            "s1",
            "proxies:\n  - name: no-server\n    type: ss\n",
        )];
        let runtime = build(&custom, &profiles).unwrap();
        assert!(get(&runtime.value, &["dns", "proxy-server-nameserver-policy"]).is_none());
    }

    #[test]
    fn runtime_output_reparses_as_yaml() {
        let custom = custom("dns:\n  proxy-server-nameserver:\n    - 1.1.1.1\n");
        let profiles = [profile(
            "s1",
            "proxies:\n  - name: d\n    server: node.example.com\n",
        )];
        let runtime = build(&custom, &profiles).unwrap();
        let yaml = serde_yaml::to_string(&runtime.value).unwrap();
        let reparsed: Value = serde_yaml::from_str(&yaml).unwrap();
        assert_eq!(reparsed, runtime.value);
    }

    #[test]
    fn writes_runtime_file_that_reads_back_identically() {
        static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "clashhub-runtime-test-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        ));
        let path = dir.join("runtime.yaml");
        let custom = custom("dns:\n  proxy-server-nameserver:\n    - 1.1.1.1\n");
        let profiles = [profile(
            "s1",
            "proxies:\n  - name: d\n    server: node.example.com\n",
        )];
        let runtime = build(&custom, &profiles).unwrap();
        write_runtime(&path, &runtime.value).unwrap();

        let saved = std::fs::read_to_string(&path).unwrap();
        let reparsed: Value = serde_yaml::from_str(&saved).unwrap();
        assert_eq!(reparsed, runtime.value);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A store with one subscription whose node is called `示例节点`.
    fn store_with_a_node() -> (
        crate::features::subscription_manager::store::SubscriptionStore,
        std::path::PathBuf,
    ) {
        // The name has to be unique for every call: two tests that run at the
        // same time would otherwise open the same database and one of them
        // would fail on the schema migration.
        static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!(
            "clashhub-candidate-test-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        ));
        let store = crate::features::subscription_manager::store::SubscriptionStore::new(
            root.join("subscriptions.sqlite3"),
            root.join("subscribes"),
        )
        .unwrap();
        let payload = crate::features::subscription_manager::model::SubscriptionPayload {
            name: Some("测试订阅".to_string()),
            usage: crate::features::subscription_manager::model::SubscriptionUsage {
                upload: 0,
                download: 0,
                total: 0,
                expire: None,
            },
            profile_text: "proxies:\n  - name: 示例节点\n    type: socks5\n    server: 127.0.0.1\n    port: 1080\n".to_string(),
            skipped: 0,
        };
        store.add("https://example.com", "ua", &payload).unwrap();
        (store, root)
    }

    /// A store with one subscription that has the given usage.
    fn store_with_a_subscription(
        usage: crate::features::subscription_manager::model::SubscriptionUsage,
    ) -> (
        crate::features::subscription_manager::store::SubscriptionStore,
        std::path::PathBuf,
    ) {
        static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!(
            "clashhub-usage-test-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        ));
        let store = crate::features::subscription_manager::store::SubscriptionStore::new(
            root.join("subscriptions.sqlite3"),
            root.join("subscribes"),
        )
        .unwrap();
        let payload = crate::features::subscription_manager::model::SubscriptionPayload {
            name: Some("测试订阅".to_string()),
            usage,
            profile_text: "proxies:\n  - name: 示例节点\n    type: socks5\n    server: 127.0.0.1\n    port: 1080\n".to_string(),
            skipped: 0,
        };
        store.add("https://example.com", "ua", &payload).unwrap();
        (store, root)
    }

    fn usage(
        upload: u64,
        download: u64,
        total: u64,
        expire: Option<u64>,
    ) -> crate::features::subscription_manager::model::SubscriptionUsage {
        crate::features::subscription_manager::model::SubscriptionUsage {
            upload,
            download,
            total,
            expire,
        }
    }

    #[test]
    fn a_subscription_whose_traffic_is_used_up_brings_no_nodes() {
        let (store, root) = store_with_a_subscription(usage(60, 40, 100, None));
        let (inputs, problems) = read_inputs(&store, 1000);
        assert!(problems.is_empty(), "{problems:?}");
        assert!(inputs.profiles.is_empty(), "{:?}", inputs.profiles.len());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_subscription_whose_time_is_over_brings_no_nodes() {
        let (store, root) = store_with_a_subscription(usage(0, 0, 0, Some(500)));
        let (inputs, problems) = read_inputs(&store, 1000);
        assert!(problems.is_empty(), "{problems:?}");
        assert!(inputs.profiles.is_empty(), "{:?}", inputs.profiles.len());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_subscription_that_is_in_use_brings_its_nodes() {
        let (store, root) = store_with_a_subscription(usage(1, 2, 100, Some(5000)));
        let (inputs, problems) = read_inputs(&store, 1000);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(inputs.profiles.len(), 1);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_candidate_carries_the_change_that_is_not_saved_yet() {
        let (store, root) = store_with_a_node();
        let policy = crate::features::policy_groups::PolicyGroup {
            icon: None,
            default_selected: None,
            id: "p1".to_string(),
            name: "新的策略".to_string(),
            kind: crate::features::node_groups::GroupKind::Select,
            params: crate::features::node_groups::GroupParams::default(),
            members: vec![],
            enabled: true,
            position: 0,
        };
        let value = candidate_runtime(
            &custom("mode: rule\n"),
            &store,
            None,
            Some(&[policy]),
            None,
            None,
            &ProviderHealthCheck::default(),
        )
        .unwrap();
        let names: Vec<String> = get(&value, &["proxy-groups"])
            .and_then(Value::as_sequence)
            .unwrap()
            .iter()
            .map(|group| group["name"].as_str().unwrap().to_string())
            .collect();
        assert!(names.contains(&"新的策略".to_string()), "{names:?}");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_candidate_with_a_name_the_core_refuses_is_refused() {
        let Ok(executable) = crate::features::core_manager::mihomo_path_on_this_machine() else {
            return;
        };
        let (store, root) = store_with_a_node();
        // Two node groups with the same name: the core refuses the
        // configuration, and the application does not catch it on its own.
        let group = |id: &str| crate::features::node_groups::NodeGroup {
            icon: None,
            id: id.to_string(),
            name: "重复的组".to_string(),
            combinator: crate::features::node_groups::Combinator::Any,
            nodes: Vec::new(),
            conditions: vec![crate::features::node_groups::Condition {
                field: crate::features::node_groups::ConditionField::Name,
                operator: crate::features::node_groups::ConditionOperator::Contains,
                value: "示例节点".to_string(),
            }],
            enabled: true,
            position: 0,
            kind: crate::features::node_groups::GroupKind::Select,
            params: crate::features::node_groups::GroupParams::default(),
        };
        let groups = vec![group("g1"), group("g2")];
        let value = candidate_runtime(
            &custom("mode: rule\n"),
            &store,
            Some(&groups),
            None,
            None,
            None,
            &ProviderHealthCheck::default(),
        )
        .unwrap();
        let data_dir = crate::features::core_manager::app_data_dir().unwrap();
        let error = crate::features::core_check::check_with_core(&executable, &data_dir, &value)
            .unwrap_err();
        assert!(error.contains("duplicate group name"), "{error}");
        assert!(error.contains("重复的组"), "{error}");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_candidate_carries_a_rule_that_is_not_saved_yet() {
        let (store, root) = store_with_a_node();
        let policy = crate::features::policy_groups::PolicyGroup {
            icon: None,
            default_selected: None,
            id: "p1".to_string(),
            name: "我的策略".to_string(),
            kind: crate::features::node_groups::GroupKind::Select,
            params: crate::features::node_groups::GroupParams::default(),
            members: vec![],
            enabled: true,
            position: 0,
        };
        let rule = crate::features::routing_rules::RoutingRule {
            no_resolve: false,
            src: false,
            rule_set: None,
            id: "r1".to_string(),
            kind: crate::features::routing_rules::RuleKind::DomainSuffix,
            value: "google.com".to_string(),
            target: "p1".to_string(),
            enabled: true,
            position: 0,
        };
        let value = candidate_runtime(
            &custom("mode: rule\n"),
            &store,
            None,
            Some(&[policy]),
            Some(&[rule]),
            None,
            &ProviderHealthCheck::default(),
        )
        .unwrap();
        let lines = get(&value, &["rules"])
            .and_then(Value::as_sequence)
            .unwrap();
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0], Value::from("DOMAIN-SUFFIX,google.com,我的策略"));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_rule_that_points_at_the_built_in_group_is_written() {
        let (store, root) = store_with_a_node();
        let rule = crate::features::routing_rules::RoutingRule {
            no_resolve: false,
            src: false,
            rule_set: None,
            id: "r1".to_string(),
            kind: crate::features::routing_rules::RuleKind::DomainSuffix,
            value: "google.com".to_string(),
            target: crate::features::node_groups::FALLBACK_EXIT_ID.to_string(),
            enabled: true,
            position: 0,
        };
        let value = candidate_runtime(
            &custom("mode: rule\n"),
            &store,
            None,
            None,
            Some(&[rule]),
            None,
            &ProviderHealthCheck::default(),
        )
        .unwrap();
        let lines = get(&value, &["rules"])
            .and_then(Value::as_sequence)
            .unwrap();
        assert_eq!(lines.len(), 1);
        assert_eq!(
            lines[0],
            Value::from("DOMAIN-SUFFIX,google.com,漏网之鱼"),
            "the rule points at the built-in group, so it has to be written"
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_candidate_with_a_geosite_the_core_does_not_have_is_refused() {
        let Ok(executable) = crate::features::core_manager::mihomo_path_on_this_machine() else {
            return;
        };
        let (store, root) = store_with_a_node();
        let policy = crate::features::policy_groups::PolicyGroup {
            icon: None,
            default_selected: None,
            id: "p1".to_string(),
            name: "我的策略".to_string(),
            kind: crate::features::node_groups::GroupKind::Select,
            params: crate::features::node_groups::GroupParams::default(),
            members: vec![],
            enabled: true,
            position: 0,
        };
        // A GeoSite list that is not in the geosite data: the core refuses it.
        let rule = crate::features::routing_rules::RoutingRule {
            no_resolve: false,
            src: false,
            rule_set: None,
            id: "r1".to_string(),
            kind: crate::features::routing_rules::RuleKind::Geosite,
            value: "55".to_string(),
            target: "p1".to_string(),
            enabled: true,
            position: 0,
        };
        let value = candidate_runtime(
            &custom("mode: rule\n"),
            &store,
            None,
            Some(&[policy]),
            Some(&[rule]),
            None,
            &ProviderHealthCheck::default(),
        )
        .unwrap();
        let data_dir = crate::features::core_manager::app_data_dir().unwrap();
        let error = crate::features::core_check::check_with_core(&executable, &data_dir, &value)
            .unwrap_err();
        assert!(error.contains("55"), "{error}");
        // The file is called geosite.dat in the old format and GeoSite.dat
        // in the new one, so the name is compared without its case.
        assert!(error.to_lowercase().contains("geosite.dat"), "{error}");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_geosite_that_the_core_does_not_have_is_refused_for_the_built_in_group() {
        let Ok(executable) = crate::features::core_manager::mihomo_path_on_this_machine() else {
            return;
        };
        let (store, root) = store_with_a_node();
        // A GeoSite list that is not in the geosite data: the core refuses it.
        let rule = crate::features::routing_rules::RoutingRule {
            no_resolve: false,
            src: false,
            rule_set: None,
            id: "r1".to_string(),
            kind: crate::features::routing_rules::RuleKind::Geosite,
            value: "55".to_string(),
            target: crate::features::node_groups::FALLBACK_EXIT_ID.to_string(),
            enabled: true,
            position: 0,
        };
        let value = candidate_runtime(
            &custom("mode: rule\n"),
            &store,
            None,
            None,
            Some(&[rule]),
            None,
            &ProviderHealthCheck::default(),
        )
        .unwrap();
        let data_dir = crate::features::core_manager::app_data_dir().unwrap();
        let error = crate::features::core_check::check_with_core(&executable, &data_dir, &value)
            .unwrap_err();
        assert!(error.contains("55"), "{error}");
        // The file is called geosite.dat in the old format and GeoSite.dat
        // in the new one, so the name is compared without its case.
        assert!(error.to_lowercase().contains("geosite.dat"), "{error}");
        let _ = std::fs::remove_dir_all(root);
    }

    /// The content that goes with every kind, so the core can read the rule.
    fn content_for(kind: crate::features::routing_rules::RuleKind) -> &'static str {
        use crate::features::routing_rules::RuleKind;
        match kind {
            RuleKind::Domain => "www.example.com",
            RuleKind::DomainSuffix => "example.com",
            RuleKind::DomainKeyword => "example",
            RuleKind::DomainWildcard => "*.example.com",
            RuleKind::DomainRegex => "^abc.*\\.com$",
            RuleKind::Geosite => "youtube",
            RuleKind::IpCidr => "192.168.0.0/16",
            RuleKind::IpSuffix => "8.8.8.0/24",
            RuleKind::IpAsn => "13335",
            RuleKind::Geoip => "CN",
            RuleKind::SrcIpCidr => "192.168.1.0/24",
            RuleKind::SrcIpSuffix => "192.168.1.0/8",
            RuleKind::SrcIpAsn => "9808",
            RuleKind::SrcGeoip => "CN",
            RuleKind::DstPort => "443",
            RuleKind::SrcPort => "7890",
            RuleKind::InPort => "7890",
            RuleKind::InType => "socks",
            RuleKind::InName => "ss",
            RuleKind::InUser => "mihomo",
            RuleKind::RematchName => "rematch1",
            RuleKind::ProcessName => "curl",
            RuleKind::ProcessNameWildcard => "*telegram*",
            RuleKind::ProcessNameRegex => "^curl$",
            RuleKind::ProcessPath => "/usr/bin/curl",
            RuleKind::ProcessPathWildcard => "/usr/*/curl",
            RuleKind::ProcessPathRegex => ".*bin/curl",
            // The core only reads a user id on Linux; on macOS it refuses the
            // rule, which is not the application's doing.
            RuleKind::Uid => "1001",
            RuleKind::Network => "tcp",
            RuleKind::Dscp => "4",
            RuleKind::RuleSet => "hk-media",
            RuleKind::Match => "",
        }
    }

    /// Every kind the page offers has to be a kind the core reads.
    ///
    /// The kinds are checked one by one, because the core refuses a rule it
    /// does not know. A kind the core refuses is a kind the page must not
    /// offer.
    #[test]
    fn a_member_that_is_gone_is_left_out() {
        // The policy group holds an exit group that is not there any more ✓.
        let policy = policy(
            "媒体",
            vec![crate::features::policy_groups::PolicyMember::Group {
                id: "g-gone".to_string(),
            }],
        );
        let runtime = build_runtime(
            &custom("mode: rule\n"),
            &[profile(
                "白月光",
                "proxies:\n  - name: 香港 01\n    type: vless\n",
            )],
            &[],
            &[policy],
            &[],
            None,
            &ProviderHealthCheck::default(),
        )
        .unwrap();
        let groups = get(&runtime.value, &["proxy-groups"])
            .unwrap()
            .as_sequence()
            .unwrap();
        let media = groups
            .iter()
            .find(|group| group["name"] == "媒体")
            .expect("the policy group is a proxy group");
        // The member that is gone is not in the group ✓, so the core can start ✓.
        let proxies = media["proxies"].as_sequence().unwrap();
        assert!(!proxies.iter().any(|proxy| proxy == "g-gone"));
    }

    #[test]
    fn the_built_in_group_is_found_wherever_it_is() {
        // The built-in group is not the first one ✓.
        let mut default = policy(
            "默认节点",
            vec![crate::features::policy_groups::PolicyMember::Group {
                id: "g1".to_string(),
            }],
        );
        default.id = crate::features::policy_groups::DEFAULT_GROUP_ID.to_string();
        // Another policy group ✓, which holds the built-in one ✓.
        let other = policy(
            "媒体",
            vec![crate::features::policy_groups::default_member()],
        );
        let exit = group(
            "香港",
            crate::features::node_groups::GroupKind::Select,
            "香港",
        );
        let runtime = build_runtime(
            &custom("mode: rule\n"),
            &[profile(
                "白月光",
                "proxies:\n  - name: 香港 01\n    type: vless\n",
            )],
            &[exit],
            &[other, default],
            &[],
            None,
            &ProviderHealthCheck::default(),
        )
        .unwrap();
        // The built-in group is there ✓, so there is nothing missing ✓.
        assert!(runtime.warnings.is_empty(), "{:?}", runtime.warnings);
        let groups = get(&runtime.value, &["proxy-groups"])
            .unwrap()
            .as_sequence()
            .unwrap();
        let media = groups
            .iter()
            .find(|group| group["name"] == "媒体")
            .expect("the other group is a proxy group");
        // The built-in group is its first member ✓.
        assert_eq!(media["proxies"][0], "默认节点");
    }

    #[test]
    fn a_policy_group_holds_the_built_in_group_first() {
        // The built-in group with the exit groups ✓.
        let mut default = policy(
            "默认节点",
            vec![crate::features::policy_groups::PolicyMember::Group {
                id: "g1".to_string(),
            }],
        );
        default.id = crate::features::policy_groups::DEFAULT_GROUP_ID.to_string();
        // Another policy group ✓, which holds the built-in one ✓.
        let other = policy(
            "媒体",
            vec![crate::features::policy_groups::default_member()],
        );
        // The exit group the built-in group holds ✓.
        let exit = group(
            "香港",
            crate::features::node_groups::GroupKind::Select,
            "香港",
        );
        let runtime = build_runtime(
            &custom("mode: rule\n"),
            &[profile(
                "白月光",
                "proxies:\n  - name: 香港 01\n    type: vless\n",
            )],
            &[exit],
            &[default, other],
            &[],
            None,
            &ProviderHealthCheck::default(),
        )
        .unwrap();
        let groups = get(&runtime.value, &["proxy-groups"])
            .unwrap()
            .as_sequence()
            .unwrap();
        // The built-in group became a proxy group ✓.
        let built_in = groups
            .iter()
            .find(|group| group["name"] == "默认节点")
            .expect("the built-in group is a proxy group");
        assert_eq!(built_in["proxies"][0], Value::from("香港"));
        // The other group holds it first ✓.
        let media = groups
            .iter()
            .find(|group| group["name"] == "媒体")
            .expect("the other group is a proxy group");
        assert_eq!(media["proxies"][0], Value::from("默认节点"));
    }

    #[test]
    fn the_core_accepts_every_kind_the_page_offers() {
        let Ok(executable) = crate::features::core_manager::mihomo_path_on_this_machine() else {
            return;
        };
        let (store, root) = store_with_a_node();
        let data_dir = crate::features::core_manager::app_data_dir().unwrap();
        for kind in crate::features::routing_rules::RuleKind::ALL {
            // The core only reads a user id on Linux.
            if kind == crate::features::routing_rules::RuleKind::Uid && !cfg!(target_os = "linux") {
                continue;
            }
            let rule = crate::features::routing_rules::RoutingRule {
                no_resolve: false,
                src: false,
                rule_set: None,
                id: "r1".to_string(),
                kind,
                value: content_for(kind).to_string(),
                target: crate::features::node_groups::FALLBACK_EXIT_ID.to_string(),
                enabled: true,
                position: 0,
            };
            // A rule set has to be in the configuration ✓, so the core can
            // find it ✓.
            let source = if kind == crate::features::routing_rules::RuleKind::RuleSet {
                "mode: rule\nrule-providers:\n  hk-media:\n    type: inline\n    behavior: classical\n    format: text\n    payload:\n      - example.com\n"
            } else {
                "mode: rule\n"
            };
            let value = candidate_runtime(
                &custom(source),
                &store,
                None,
                None,
                Some(&[rule]),
                None,
                &ProviderHealthCheck::default(),
            )
            .unwrap();
            let result =
                crate::features::core_check::check_with_core(&executable, &data_dir, &value);
            assert!(
                result.is_ok(),
                "the core refused the kind {}: {}",
                kind.config_name(),
                result.unwrap_err()
            );
        }
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn formats_sequences_indented_under_their_key() {
        let value: Value = serde_yaml::from_str(
            "lan-allowed-ips:\n  - 0.0.0.0/0\n  - ::/0\nlist-of-maps:\n  - name: a\n    server: x\n",
        )
        .unwrap();
        let formatted = format_yaml(&value).unwrap();
        assert!(
            formatted.contains("lan-allowed-ips:\n  - 0.0.0.0/0\n  - ::/0\n"),
            "{formatted}"
        );
        assert!(
            formatted.contains("list-of-maps:\n  - name: a\n    server: x\n"),
            "{formatted}"
        );
        assert_eq!(serde_yaml::from_str::<Value>(&formatted).unwrap(), value);
    }

    #[test]
    fn quotes_yaml11_boolean_strings_so_readers_keep_them_as_strings() {
        let value: Value =
            serde_yaml::from_str("a: \"yes\"\nb: \"on\"\nc: rule\nd: [\"no\"]\n").unwrap();
        let formatted = format_yaml(&value).unwrap();
        assert!(formatted.contains("a: 'yes'\n"), "{formatted}");
        assert!(formatted.contains("b: 'on'\n"), "{formatted}");
        assert!(formatted.contains("c: rule\n"), "{formatted}");
        assert!(formatted.contains("- 'no'\n"), "{formatted}");
    }

    #[test]
    fn formatting_keeps_block_scalar_bodies_unchanged() {
        let value: Value = serde_yaml::from_str("text: |\n  line one\n  on\n  - item\n").unwrap();
        let formatted = format_yaml(&value).unwrap();
        assert!(formatted.contains("  on\n"), "{formatted}");
        assert_eq!(serde_yaml::from_str::<Value>(&formatted).unwrap(), value);
    }

    #[test]
    fn empty_proxies_key_is_not_reported_as_a_format_error() {
        let custom = custom("mode: rule\n");
        let profiles = [profile("s1", "proxies:\n")];
        let runtime = build(&custom, &profiles).unwrap();
        assert!(get(&runtime.value, &["proxies"]).is_none());
        assert!(get(&runtime.value, &["proxy-providers"]).is_none());
    }

    #[test]
    fn rejects_non_mapping_custom_config() {
        assert!(build_runtime(
            &Value::from("text"),
            &[],
            &[],
            &[],
            &[],
            None,
            &ProviderHealthCheck::default()
        )
        .is_err());
    }

    #[test]
    fn empty_inputs_produce_the_local_controller_and_the_built_in_group() {
        let runtime = build(&empty_mapping(), &[]).unwrap();
        let mapping = runtime.value.as_mapping().unwrap();
        // The local socket ✓ and the built-in group ✓, which holds the core's
        // own entries ✓.
        assert_eq!(mapping.len(), 2);
        assert!(
            mapping.contains_key("external-controller-unix")
                || mapping.contains_key("external-controller-pipe"),
            "the core always listens on the local socket: {mapping:?}"
        );
    }

    /// The address of the controller is the user's ✓, so the core takes it ✓:
    /// an empty one ✓ leaves the port closed ✓, a filled one ✓ opens it ✓.
    #[test]
    fn the_core_takes_the_address_of_the_controller() {
        let Ok(executable) = crate::features::core_manager::mihomo_path_on_this_machine() else {
            return;
        };
        let data_dir = crate::features::core_manager::app_data_dir().unwrap();
        for address in ["", "127.0.0.1:19099"] {
            let custom = custom(&format!("external-controller: {address}\n"));
            let runtime = build(&custom, &[]).unwrap();
            let result = crate::features::core_check::check_with_core(
                &executable,
                &data_dir,
                &runtime.value,
            );
            assert!(result.is_ok(), "the core refuses {address}: {result:?}");
        }
    }

    /// The address of the controller is the user's ✓, so it is written into the
    /// runtime configuration ✓ and the kernel opens the port ✓.
    #[test]
    fn the_address_of_the_controller_is_written_into_the_runtime_config() {
        let custom = custom("external-controller: 127.0.0.1:9090\n");
        let runtime = build(&custom, &[]).unwrap();
        let mapping = runtime.value.as_mapping().unwrap();
        assert_eq!(
            mapping.get("external-controller"),
            Some(&Value::from("127.0.0.1:9090")),
            "the user asked for this port: {mapping:?}"
        );
        // The program talks to its core through the local socket ✓, so the
        // local socket is written as well ✓.
        assert!(
            mapping.contains_key("external-controller-unix")
                || mapping.contains_key("external-controller-pipe"),
            "the core always listens on the local socket: {mapping:?}"
        );
    }

    /// The page shows only a configuration that could not be written ✓: the
    /// warnings go into the log ✓.
    #[test]
    fn the_page_shows_only_a_configuration_that_could_not_be_written() {
        assert_eq!(
            super::problem_to_show(Ok(vec!["出口分组没有匹配的节点".to_string()])),
            None
        );
        assert_eq!(super::problem_to_show(Ok(Vec::new())), None);
        assert_eq!(
            super::problem_to_show(Err("写不了运行时配置".to_string())),
            Some("写不了运行时配置".to_string())
        );
    }
}
