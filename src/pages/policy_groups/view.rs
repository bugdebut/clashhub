//! The 策略视图 tab of the 分流策略 page: a sankey diagram of the whole
//! policy.
//!
//! The diagram has four layers, from left to right, the way the traffic
//! flows: the routing rules that match, the policy groups they send the
//! traffic to, the exit groups those policy groups lead through, and the nodes
//! the exit groups have picked. The link widths say how many connections there
//! are, not how much traffic there is — the traffic itself is not known here.
//!
//! Hovering a policy group shows the rules that hit it.

use gpui_kit::base::plot::label::measure_text_width;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::empty::{Empty, EmptyDescription, EmptyHeader, EmptyTitle};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::table::{Column, ColumnSort, DataTable, TableDelegate, TableState};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, Size};
use gpui_kit::*;

use crate::app::App;
use crate::features::core_stats::connections::Connection;
use crate::features::core_stats::ConnectionsReader;
use crate::features::node_groups::FALLBACK_EXIT_ID;
use crate::features::policy_groups::{GroupSelection, PolicyGroup, PolicyMember};
use crate::features::routing_rules::RoutingRule;
use crate::pages::components::data_table::{
    cell_text, ShellDelegate, TableColumn, TableControls, TableShell,
};
use crate::pages::settings::app_entity;

use super::flow_chart::{ChartLink, ChartNode, FlowChart, LayoutCache};
use super::presets;

/// The layer a node of the diagram belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Layer {
    /// A routing rule.
    Rule,
    /// A policy group.
    Policy,
    /// An exit: an exit group, the built-in fallback, `DIRECT` or `REJECT`.
    Exit,
    /// A node of the core: the proxy the traffic really goes through ✓.
    Node,
}

/// One node of the diagram.
#[derive(Clone, Debug)]
struct FlowNode {
    /// The key the node is known by, so the same exit is one node wherever it
    /// is used.
    id: String,
    /// The layer the node belongs to.
    layer: Layer,
    /// The flow the node belongs to: the index of the policy group whose path
    /// it is part of. The nodes of one flow share a colour, so the path can be
    /// followed across the diagram. `None` for a node that belongs to no single
    /// flow, such as an exit several policy groups share.
    flow: Option<usize>,
    /// How much the node's colour differs from its flow's, so the nodes of one
    /// flow can be told apart.
    shade: f32,
    /// The name drawn next to the node.
    label: String,
    /// The line drawn above the name ✓: the number of rules ✓, the member an
    /// exit group points at ✓.
    value: Option<String>,
    /// The label of the tooltip's row.
    tooltip_name: String,
    /// The text of the tooltip's row. Several rules are one line each.
    tooltip_value: String,
}

/// A flow of the diagram: from one node to another.
struct FlowLink {
    /// The index of the node the flow starts at.
    source: usize,
    /// The index of the node the flow ends at.
    target: usize,
    /// How much the flow carries.
    value: f64,
    /// How many connections went through the flow right now.
    connections: usize,
    /// The title of the tooltip ✓.
    ///
    /// The tooltip of a flow has no row of its own ✓: the destination is a
    /// node of the diagram ✓, so the flow does not repeat it ✓.
    tooltip_title: String,
}

/// The diagram: its nodes, its links and what was left out.
struct Flow {
    nodes: Vec<FlowNode>,
    links: Vec<FlowLink>,
    /// The rules that point at a policy group that is gone.
    dropped_rules: usize,
    /// The members that point at an exit that is gone.
    dropped_members: usize,
}

/// The 策略视图 tab: the diagram and the summary below it.
pub fn render(app: &App, window: &mut Window, cx: &mut Context<App>) -> Div {
    // The connections belong to the program, so they are read from the global.
    let connections = cx
        .default_global::<ConnectionsReader>()
        .state
        .connections
        .clone();
    let flow = build_flow(app, &connections, app.policy_groups.only_active());
    div()
        .size_full()
        .flex()
        .flex_col()
        .child(page_header(app, cx))
        .child(content(&flow, &connections, window, cx))
}

/// The header that explains what the diagram shows, with the button that opens
/// the policy management (where a configuration is imported and exported).
fn page_header(app: &App, cx: &mut Context<App>) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_3()
        .px_4()
        .py_3()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child("从左到右是流量流转的顺序：命中的规则 → 策略组 → 出口分组 → 节点。每个策略组一个颜色，线宽是连接的条数，不是流量。"),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    Switch::new(SharedString::from("policy-view-only-active"))
                        .accessibility_label("只看有连接的链路")
                        .checked(app.policy_groups.only_active())
                        .on_click(|checked, window, cx| {
                            if let Some(app) = app_entity(window, cx) {
                                app.update(cx, |app, cx| {
                                    app.set_view_only_active(*checked, cx);
                                });
                            }
                        }),
                )
                .child(
                    Button::new("policy-management")
                        .small()
                        .label("策略管理")
                        .on_click(|_, window, cx| {
                            presets::open_management_dialog(window, cx);
                        }),
                ),
        )
}

/// The colour key: one entry per policy group, and the neutral colour.
fn legend(flow: &Flow, cx: &mut Context<App>) -> AnyElement {
    let palette = flow_palette(
        flow.nodes
            .iter()
            .filter(|node| node.layer == Layer::Policy)
            .count(),
        cx.theme(),
    );
    let neutral = cx.theme().muted_foreground;
    let mut items = div().flex().flex_wrap().items_center().gap_3();
    for node in flow.nodes.iter().filter(|node| node.layer == Layer::Policy) {
        let color = node_color(node, &palette, neutral);
        items = items.child(
            div()
                .flex()
                .items_center()
                .gap_1p5()
                .text_xs()
                .child(div().size_2().rounded(cx.theme().radius.half()).bg(color))
                .child(node.label.clone()),
        );
    }
    // The nodes that belong to no single flow are neutral.
    items = items.child(
        div()
            .flex()
            .items_center()
            .gap_1p5()
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child(div().size_2().rounded(cx.theme().radius.half()).bg(neutral))
            .child("共用出口 / 节点 / 直连"),
    );
    items.into_any_element()
}

/// The diagram, or the empty state when there is nothing to draw.
fn content(
    flow: &Flow,
    connections: &[Connection],
    window: &mut Window,
    cx: &mut Context<App>,
) -> AnyElement {
    if flow.nodes.is_empty() || flow.links.is_empty() {
        return div()
            .flex_1()
            .size_full()
            .child(
                Empty::new().header(
                    EmptyHeader::new()
                        .title(EmptyTitle::new().child("还没有可画的策略"))
                        .description(
                            EmptyDescription::new()
                                .child("新建一条路由规则，指到一个策略组，图上就会出现这条流向。"),
                        ),
                ),
            )
            .into_any_element();
    }
    let neutral = cx.theme().muted_foreground;
    // One colour per policy group, so each path can be followed across the
    // diagram.
    let flows = flow
        .nodes
        .iter()
        .filter(|node| node.layer == Layer::Policy)
        .count();
    let palette = flow_palette(flows, cx.theme());

    // The chart draws the nodes and the flows and answers the mouse over
    // both of them.
    let chart_nodes: Vec<ChartNode> = flow
        .nodes
        .iter()
        .map(|node| ChartNode {
            label: node.label.clone(),
            value: node.value.clone(),
            color: node_color(node, &palette, neutral),
            tooltip_title: node.label.clone(),
            tooltip_name: node.tooltip_name.clone(),
            tooltip_value: node.tooltip_value.clone(),
        })
        .collect();
    let chart_links: Vec<ChartLink> = flow
        .links
        .iter()
        .map(|link| ChartLink {
            source: link.source,
            target: link.target,
            value: link.value,
            tooltip_title: link.tooltip_title.clone(),
        })
        .collect();
    // The placement of the diagram is kept in the window ✓, so the page can be
    // drawn again without the diagram being measured once more ✓.
    let cache = window.use_keyed_state("policy-sankey-layout", cx, |_window, _cx| {
        LayoutCache::new()
    });
    let chart = FlowChart::new(chart_nodes, chart_links)
        .id("policy-sankey")
        .link_opacity(0.45)
        .cache(cache);

    div()
        .flex_1()
        .min_h_0()
        .overflow_y_scrollbar()
        .p_4()
        .flex()
        .flex_col()
        .gap_3()
        .child(
            div()
                .h(px(520.))
                .w_full()
                .rounded(cx.theme().radius)
                .border_1()
                .border_color(cx.theme().border)
                .bg(cx.theme().background)
                .child(chart),
        )
        .child(legend(flow, cx))
        .child(summary(flow, cx))
        .child(summary_table(connections, window, cx))
        .into_any_element()
}

/// The counts of the diagram and what was left out of it.
fn summary(flow: &Flow, cx: &mut Context<App>) -> AnyElement {
    let rules = flow
        .nodes
        .iter()
        .filter(|node| node.layer == Layer::Rule)
        .count();
    let policies = flow
        .nodes
        .iter()
        .filter(|node| node.layer == Layer::Policy)
        .count();
    let exits = flow
        .nodes
        .iter()
        .filter(|node| node.layer == Layer::Exit)
        .count();
    let nodes = flow
        .nodes
        .iter()
        .filter(|node| node.layer == Layer::Node)
        .count();
    let mut counts = div().flex().items_center().gap_3().text_xs();
    for (label, count) in [
        ("条规则", rules),
        ("个策略组", policies),
        ("个出口", exits),
        ("个节点", nodes),
    ] {
        counts = counts.child(
            div()
                .flex()
                .items_center()
                .gap_1p5()
                .text_color(cx.theme().muted_foreground)
                .child(format!("{count}"))
                .child(label),
        );
    }
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(counts)
        .child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(summary_text(flow)),
        )
        .into_any_element()
}

/// The sentence below the diagram: what was left out of it.
fn summary_text(flow: &Flow) -> String {
    let mut parts = Vec::new();
    if flow.dropped_rules > 0 {
        parts.push(format!(
            "{} 条规则指向的策略组已经不存在，未画在图上",
            flow.dropped_rules
        ));
    }
    if flow.dropped_members > 0 {
        parts.push(format!(
            "{} 个成员指向的出口已经不存在，未画在图上",
            flow.dropped_members
        ));
    }
    if parts.is_empty() {
        return "图上的每一层都和运行时配置一致。".to_string();
    }
    parts.join("；")
}

/// The shades the nodes of one flow differ by, so they can be told apart.
const SHADES: [f32; 4] = [0.10, 0.03, -0.03, -0.10];

/// The shade of the n-th node of a flow.
fn shade_for(index: usize) -> f32 {
    SHADES[index % SHADES.len()]
}

/// One colour per flow.
///
/// The hues walk around the colour wheel in steps of the golden ratio, so two
/// flows never share a hue however many there are. The saturation and the
/// lightness come from the theme's primary colour, so the palette still belongs
/// to the theme.
fn flow_palette(count: usize, theme: &gpui_kit::component::theme::Theme) -> Vec<Hsla> {
    let base = theme.primary;
    let saturation = base.s.clamp(0.45, 0.9);
    let lightness = base.l.clamp(0.45, 0.7);
    (0..count.max(1))
        .map(|index| Hsla {
            h: (base.h + index as f32 * 0.618_034) % 1.,
            s: saturation,
            l: lightness,
            a: 1.,
        })
        .collect()
}

/// The colour of a node.
///
/// The nodes of one flow share a hue and differ in lightness, so the path of a
/// policy group can be followed across the diagram. A node that belongs to no
/// single flow — a rule that points straight at an exit, or an exit several
/// policy groups share — stays neutral.
fn node_color(node: &FlowNode, palette: &[Hsla], neutral: Hsla) -> Hsla {
    let Some(flow) = node.flow else {
        return neutral;
    };
    let Some(base) = palette.get(flow) else {
        return neutral;
    };
    Hsla {
        l: (base.l + node.shade).clamp(0.12, 0.9),
        ..*base
    }
}

/// An exit group the diagram can show.
#[derive(Clone, Debug)]
struct ExitInfo {
    /// The id of the exit group.
    id: String,
    /// The name the core knows it by.
    name: String,
    /// How many nodes the group holds.
    nodes: usize,
    /// What the count means ✓: the nodes of an exit group ✓, the exit groups
    /// of the built-in fallback ✓.
    count_label: Option<String>,
}

/// The data the diagram is built from.
///
/// It is gathered from the application and handed to [`build_flow`], so the
/// shape of the diagram can be worked out without an application.
struct FlowInput<'a> {
    /// The policy groups.
    policies: &'a [PolicyGroup],
    /// The routing rules.
    rules: &'a [RoutingRule],
    /// The exit groups that exist, by id.
    exits: &'a [ExitInfo],
    /// The nodes that exist, by id, with the names the core knows them by.
    nodes: &'a std::collections::HashMap<String, String>,
    /// What the core says every group points at, by the name of the group.
    selections: &'a std::collections::HashMap<String, GroupSelection>,
    /// The connections the core has right now.
    connections: &'a [Connection],
}

/// Builds the diagram from the saved rules and groups.
fn build_flow(app: &App, connections: &[Connection], only_active: bool) -> Flow {
    let mut exits: Vec<ExitInfo> = app
        .node_groups
        .groups
        .iter()
        .map(|group| ExitInfo {
            id: group.id.clone(),
            name: group.name.clone(),
            nodes: app
                .node_groups
                .members
                .get(&group.id)
                .map(|members| members.len())
                .unwrap_or(0),
            count_label: None,
        })
        .collect();
    // The built-in group holds the exit groups and the built-in policy group ✓.
    exits.push(ExitInfo {
        id: FALLBACK_EXIT_ID.to_string(),
        name: crate::features::node_groups::FALLBACK_EXIT_NAME.to_string(),
        nodes: app.node_groups.groups.len(),
        count_label: Some("个出口分组".to_string()),
    });
    // The built-in policy group with the exit groups is a member of every
    // other policy group ✓, so it is an exit of them ✓ and is drawn in the
    // exit column ✓.
    if let Some(default) = app
        .policy_groups
        .groups
        .iter()
        .find(|group| crate::features::policy_groups::is_default_group(group))
    {
        exits.push(ExitInfo {
            id: default.id.clone(),
            name: default.name.clone(),
            nodes: default.members.len(),
            count_label: Some("个出口分组".to_string()),
        });
    }
    let nodes: std::collections::HashMap<String, String> = app
        .nodes
        .iter()
        .map(|node| (node.id.clone(), node.runtime_name.clone()))
        .collect();
    let input = FlowInput {
        policies: &app.policy_groups.groups,
        rules: &app.routing_rules.rules,
        exits: &exits,
        nodes: &nodes,
        selections: &app.policy_groups.selections,
        connections,
    };
    let flow = build_flow_from(&input);
    if only_active {
        only_active_flow(&flow)
    } else {
        flow
    }
}

/// Works out the shape of the diagram.
///
/// A reference to something that does not exist any more is left out, the same
/// way it is left out of the runtime configuration: the core does not know it
/// either.
fn build_flow_from(input: &FlowInput) -> Flow {
    let mut nodes: Vec<FlowNode> = Vec::new();
    let mut links: Vec<FlowLink> = Vec::new();
    // The index of every node, by its key, so a link can name it.
    let mut index: std::collections::HashMap<String, usize> = std::collections::HashMap::new();

    let policies: Vec<&PolicyGroup> = input
        .policies
        .iter()
        .filter(|policy| policy.enabled)
        .collect();
    let rules: Vec<&RoutingRule> = input.rules.iter().filter(|rule| rule.enabled).collect();

    let mut dropped_rules = 0usize;
    let mut dropped_members = 0usize;

    // The nodes the core knows, by the name it knows them by ✓.
    let node_ids: std::collections::HashMap<&str, &str> = input
        .nodes
        .iter()
        .map(|(id, name)| (name.as_str(), id.as_str()))
        .collect();

    // The node every exit group points at right now ✓, by the id of the group
    // ✓.
    let mut exit_nodes: std::collections::HashMap<String, String> =
        std::collections::HashMap::new();
    for exit in input.exits {
        let Some(member) = current_member(input, &exit.name) else {
            continue;
        };
        let Some(id) = node_ids.get(member.as_str()) else {
            continue;
        };
        exit_nodes.insert(exit.id.clone(), (*id).to_string());
    }

    // How many policy groups lead through each exit group, so an exit several
    // groups share can be told apart from one that belongs to a single group.
    let mut exit_users: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for policy in &policies {
        for member in &policy.members {
            if let PolicyMember::Group { id } = member {
                *exit_users.entry(id.clone()).or_default() += 1;
            }
        }
    }

    // How many policy groups reach each node ✓, so a node several groups share
    // can be told apart from one that belongs to a single group ✓.
    let mut node_users: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for policy in &policies {
        let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
        for member in &policy.members {
            let node = match member {
                PolicyMember::Node { id } => Some(id.clone()),
                PolicyMember::Group { id } => exit_nodes.get(id).cloned(),
            };
            if let Some(node) = node {
                if seen.insert(node.clone()) {
                    *node_users.entry(node).or_default() += 1;
                }
            }
        }
    }

    // The policy groups and the rules that hit them.
    for (flow, policy) in policies.iter().enumerate() {
        let policy_index = push_node(
            &mut nodes,
            &mut index,
            FlowNode {
                id: format!("policy:{}", policy.id),
                layer: Layer::Policy,
                flow: Some(flow),
                shade: 0.,
                label: policy.name.clone(),
                value: None,
                tooltip_name: "命中的规则".to_string(),
                tooltip_value: "还没有规则指向它".to_string(),
            },
        );

        // The rules that hit this policy group.
        let mut hits: Vec<String> = Vec::new();
        for rule in &rules {
            if rule.target != policy.id {
                continue;
            }
            let rule_index = push_node(
                &mut nodes,
                &mut index,
                FlowNode {
                    id: format!("rule:{}", rule.id),
                    layer: Layer::Rule,
                    flow: Some(flow),
                    shade: shade_for(hits.len()),
                    label: rule_text(rule),
                    value: None,
                    tooltip_name: "目标".to_string(),
                    tooltip_value: policy.name.clone(),
                },
            );
            links.push(FlowLink {
                source: rule_index,
                target: policy_index,
                value: 1.,
                connections: 0,
                tooltip_title: format!("{} → {}", rule_text(rule), policy.name),
            });
            hits.push(rule_text(rule));
        }
        if !hits.is_empty() {
            nodes[policy_index].value = Some(format!("{} 条规则", hits.len()));
            nodes[policy_index].tooltip_value = rule_list(&hits);
        }

        // The exits this policy group leads through ✓.
        for member in &policy.members {
            match member {
                PolicyMember::Group { id } => {
                    let Some(exit) = input.exits.iter().find(|exit| exit.id == *id) else {
                        dropped_members += 1;
                        continue;
                    };
                    // The member the exit group points at right now ✓.
                    let picked = current_member(input, &exit.name);
                    let exit_index = push_node(
                        &mut nodes,
                        &mut index,
                        FlowNode {
                            id: format!("exit:{}", exit.id),
                            layer: Layer::Exit,
                            // An exit several policy groups share does not
                            // belong to one flow, so it stays neutral.
                            flow: (exit_users.get(&exit.id) == Some(&1)).then_some(flow),
                            shade: 0.,
                            label: exit.name.clone(),
                            // Under the name of the group: the member it points
                            // at ✓.
                            value: picked.clone(),
                            tooltip_name: "当前指向".to_string(),
                            tooltip_value: match &picked {
                                Some(picked) => {
                                    format!("{picked}（共 {}）", exit_count(exit))
                                }
                                None => format!("还不知道指向哪里（共 {}）", exit_count(exit)),
                            },
                        },
                    );
                    links.push(FlowLink {
                        source: policy_index,
                        target: exit_index,
                        value: 1.,
                        connections: 0,
                        tooltip_title: format!("{} → {}", policy.name, exit.name),
                    });
                    // The node the exit group points at ✓.
                    if let Some(node_id) = exit_nodes.get(&exit.id) {
                        let name = input.nodes.get(node_id).cloned().unwrap_or_default();
                        let node_index = push_node(
                            &mut nodes,
                            &mut index,
                            FlowNode {
                                id: format!("node:{node_id}"),
                                layer: Layer::Node,
                                // A node several groups share does not belong to
                                // one flow, so it stays neutral.
                                flow: (node_users.get(node_id) == Some(&1)).then_some(flow),
                                shade: 0.,
                                label: name.clone(),
                                value: None,
                                tooltip_name: "节点".to_string(),
                                tooltip_value: node_id.clone(),
                            },
                        );
                        links.push(FlowLink {
                            source: exit_index,
                            target: node_index,
                            value: 1.,
                            connections: 0,
                            tooltip_title: format!("{} → {}", exit.name, name),
                        });
                    }
                }
                PolicyMember::Node { id } => {
                    // The node is gone: the core does not know it either, so it
                    // is left out of the diagram.
                    let Some(name) = input.nodes.get(id) else {
                        dropped_members += 1;
                        continue;
                    };
                    // A single node is a node of the diagram ✓, so the reader
                    // sees which node it is ✓.
                    let node_index = push_node(
                        &mut nodes,
                        &mut index,
                        FlowNode {
                            id: format!("node:{id}"),
                            layer: Layer::Node,
                            // A node several groups share does not belong to one
                            // flow, so it stays neutral.
                            flow: (node_users.get(id) == Some(&1)).then_some(flow),
                            shade: 0.,
                            label: name.clone(),
                            value: None,
                            tooltip_name: "节点".to_string(),
                            tooltip_value: id.clone(),
                        },
                    );
                    links.push(FlowLink {
                        source: policy_index,
                        target: node_index,
                        value: 1.,
                        connections: 0,
                        tooltip_title: format!("{} → {}", policy.name, name),
                    });
                }
            }
        }
    }

    // The rules that point at an exit instead of a policy group.
    for rule in &rules {
        if policies.iter().any(|policy| policy.id == rule.target) {
            continue;
        }
        let Some(exit) = direct_exit(rule) else {
            dropped_rules += 1;
            continue;
        };
        let rule_index = push_node(
            &mut nodes,
            &mut index,
            FlowNode {
                id: format!("rule:{}", rule.id),
                layer: Layer::Rule,
                // A rule that points at an exit belongs to no policy group, so
                // it has no flow of its own.
                flow: None,
                shade: 0.,
                label: rule_text(rule),
                value: None,
                tooltip_name: "目标".to_string(),
                tooltip_value: exit.1.clone(),
            },
        );
        let exit_index = push_node(
            &mut nodes,
            &mut index,
            FlowNode {
                id: exit.0.clone(),
                layer: Layer::Exit,
                flow: None,
                shade: 0.,
                label: exit.1.clone(),
                value: None,
                tooltip_name: "类型".to_string(),
                tooltip_value: builtin_exit_kind(&exit.1).to_string(),
            },
        );
        links.push(FlowLink {
            source: rule_index,
            target: exit_index,
            value: 1.,
            connections: 0,
            tooltip_title: format!("{} → {}", rule_text(rule), exit.1),
        });
    }

    count_connections(&nodes, &mut links, input.connections);

    Flow {
        nodes,
        links,
        dropped_rules,
        dropped_members,
    }
}

/// The key a rule is counted by: its kind and its content, written the way the
/// core writes them and the way the page writes them alike.
fn key_of(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_alphanumeric() || *c == '.' || *c == ':' || *c == '/')
        .flat_map(|c| c.to_lowercase())
        .collect()
}

/// Counts the connections on the links they went through.
///
/// A connection names the rule that matched it and the chain of proxies it went
/// through. The core lists the chain from the exit outwards: the first name is
/// the exit the traffic left by, the last one the policy group the rule
/// matched, and the names in between are the groups that led there. Read from
/// the outside in, every step of the chain goes from a group to the one below
/// it; the steps the diagram draws as a link from a policy group to an exit
/// carry the connection.
fn count_connections(nodes: &[FlowNode], links: &mut [FlowLink], connections: &[Connection]) {
    use std::collections::HashMap;
    // The link of every rule, by the kind and the content of the rule.
    let mut by_rule: HashMap<String, usize> = HashMap::new();
    // The link of every policy group to every exit, by their names.
    let mut by_exit: HashMap<(String, String), usize> = HashMap::new();
    // The link of every exit to the node it points at, by their names.
    let mut by_node: HashMap<(String, String), usize> = HashMap::new();
    for (at, link) in links.iter().enumerate() {
        let (source, target) = (&nodes[link.source], &nodes[link.target]);
        match source.layer {
            Layer::Rule => {
                by_rule.insert(key_of(&source.label), at);
            }
            Layer::Policy if target.layer == Layer::Exit => {
                by_exit.insert((source.label.clone(), target.label.clone()), at);
            }
            Layer::Exit if target.layer == Layer::Node => {
                by_node.insert((source.label.clone(), target.label.clone()), at);
            }
            _ => {}
        }
    }
    for connection in connections {
        let rule = format!("{},{}", connection.rule, connection.rule_payload);
        if let Some(&at) = by_rule.get(&key_of(&rule)) {
            links[at].value += 1.;
            links[at].connections += 1;
        }
        // The chain read from the outside in: every step goes from a group to
        // the one below it.
        for step in connection.chains.windows(2).rev() {
            let (inner, outer) = (&step[0], &step[1]);
            if let Some(&at) = by_exit.get(&(outer.clone(), inner.clone())) {
                links[at].value += 1.;
                links[at].connections += 1;
            }
            // The step from the exit group to the node it points at ✓.
            if let Some(&at) = by_node.get(&(outer.clone(), inner.clone())) {
                links[at].value += 1.;
                links[at].connections += 1;
            }
        }
    }
}

/// The diagram with only the links that carry a connection right now, and the
/// nodes those links touch.
fn only_active_flow(flow: &Flow) -> Flow {
    use std::collections::HashMap;
    let mut place: HashMap<usize, usize> = HashMap::new();
    let mut nodes: Vec<FlowNode> = Vec::new();
    let mut links: Vec<FlowLink> = Vec::new();
    for link in flow.links.iter().filter(|link| link.connections > 0) {
        for end in [link.source, link.target] {
            let next = nodes.len();
            place.entry(end).or_insert_with(|| {
                nodes.push(flow.nodes[end].clone());
                next
            });
        }
        links.push(FlowLink {
            source: place[&link.source],
            target: place[&link.target],
            value: link.value,
            connections: link.connections,
            tooltip_title: link.tooltip_title.clone(),
        });
    }
    Flow {
        nodes,
        links,
        dropped_rules: flow.dropped_rules,
        dropped_members: flow.dropped_members,
    }
}

/// One row of the table below the diagram: a rule, the policy group it sent the
/// traffic to, the exit that group picked, and how many connections went that
/// way.
#[derive(Clone, Debug, PartialEq, Eq)]
struct SummaryRow {
    rule: String,
    policy: String,
    exit: String,
    count: usize,
}

/// The rows of the table below the diagram.
fn summary_rows(connections: &[Connection]) -> Vec<SummaryRow> {
    use std::collections::HashMap;
    let mut counts: HashMap<(String, String, String), usize> = HashMap::new();
    for connection in connections {
        // The core lists the chain from the exit outwards: the first name is
        // the exit the traffic left by, the last one the policy group the rule
        // matched.
        let exit = connection.chains.first().cloned().unwrap_or_default();
        let policy = connection.chains.last().cloned().unwrap_or_default();
        let rule = if connection.rule_payload.is_empty() {
            connection.rule.clone()
        } else {
            format!("{},{}", connection.rule, connection.rule_payload)
        };
        *counts.entry((rule, policy, exit)).or_default() += 1;
    }
    counts
        .into_iter()
        .map(|((rule, policy, exit), count)| SummaryRow {
            rule,
            policy,
            exit,
            count,
        })
        .collect()
}

/// The columns of the table below the diagram: the key, the name and the width.
const SUMMARY_COLUMNS: [(&str, &str, f32); 4] = [
    ("rule", "规则", 300.),
    ("policy", "策略组", 180.),
    ("exit", "出口", 180.),
    ("count", "连接数", 100.),
];

/// The delegate of the table below the diagram.
struct SummaryDelegate {
    rows: Vec<SummaryRow>,
    visible: Vec<usize>,
    shell: TableShell,
}

impl SummaryDelegate {
    fn new() -> Self {
        Self {
            rows: Vec::new(),
            visible: Vec::new(),
            shell: TableShell::new(
                SUMMARY_COLUMNS
                    .iter()
                    .map(|(key, name, width)| TableColumn::new(key, name, *width))
                    .collect(),
            ),
        }
    }

    /// Puts the given rows in place of the old ones; answers whether anything
    /// changed.
    fn set_rows(&mut self, rows: &[SummaryRow]) -> bool {
        if self.rows == rows {
            return false;
        }
        self.rows = rows.to_vec();
        self.rebuild_rows();
        true
    }

    fn row(&self, row_ix: usize) -> Option<&SummaryRow> {
        self.visible.get(row_ix).map(|&row| &self.rows[row])
    }

    fn keeps(&self, row: &SummaryRow) -> bool {
        self.shell.matches(&row.rule)
            || self.shell.matches(&row.policy)
            || self.shell.matches(&row.exit)
    }

    fn sort_rows(&mut self) {
        let Some((key, order)) = self.shell.sort() else {
            return;
        };
        let rows = &self.rows;
        self.visible.sort_by(|left, right| {
            let (left, right) = (&rows[*left], &rows[*right]);
            let ordering = match key {
                "count" => left.count.cmp(&right.count),
                "policy" => left.policy.cmp(&right.policy),
                "exit" => left.exit.cmp(&right.exit),
                _ => left.rule.cmp(&right.rule),
            };
            if order == ColumnSort::Descending {
                ordering.reverse()
            } else {
                ordering
            }
        });
    }

    fn text_of(&self, row: &SummaryRow, col_ix: usize) -> String {
        match self.shell.key_at(col_ix) {
            "rule" => row.rule.clone(),
            "policy" => row.policy.clone(),
            "exit" => row.exit.clone(),
            "count" => row.count.to_string(),
            _ => String::new(),
        }
    }
}

impl ShellDelegate for SummaryDelegate {
    fn shell(&self) -> &TableShell {
        &self.shell
    }

    fn shell_mut(&mut self) -> &mut TableShell {
        &mut self.shell
    }

    fn rebuild_rows(&mut self) {
        self.visible = self
            .rows
            .iter()
            .enumerate()
            .filter(|(_, row)| self.keeps(row))
            .map(|(ix, _)| ix)
            .collect();
        self.sort_rows();
    }
}

impl TableDelegate for SummaryDelegate {
    fn columns_count(&self, _: &gpui_kit::App) -> usize {
        self.shell.columns_count()
    }

    fn rows_count(&self, _: &gpui_kit::App) -> usize {
        self.visible.len()
    }

    fn column(&self, col_ix: usize, _: &gpui_kit::App) -> Column {
        self.shell.column(col_ix)
    }

    fn perform_sort(
        &mut self,
        col_ix: usize,
        sort: ColumnSort,
        _window: &mut Window,
        _cx: &mut Context<TableState<Self>>,
    ) {
        self.shell.set_sort(col_ix, sort);
        self.sort_rows();
    }

    fn render_td(
        &mut self,
        row_ix: usize,
        col_ix: usize,
        _window: &mut Window,
        _cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let id = format!("policy-view-summary-cell-{row_ix}-{col_ix}");
        match self.row(row_ix) {
            Some(row) => {
                let text = self.text_of(row, col_ix);
                cell_text(id, text, None)
            }
            None => div().into_any_element(),
        }
    }

    fn cell_label(&self, row_ix: usize, col_ix: usize, _: &gpui_kit::App) -> Option<SharedString> {
        let row = self.row(row_ix)?;
        let text = self.text_of(row, col_ix);
        (!text.is_empty()).then(|| text.into())
    }

    fn fit_column(
        &mut self,
        col_ix: usize,
        window: &mut Window,
        _cx: &mut Context<TableState<Self>>,
    ) -> Option<Pixels> {
        let mut widest = 0.0f32;
        for row_ix in 0..self.visible.len() {
            let Some(row) = self.row(row_ix) else {
                continue;
            };
            let text = self.text_of(row, col_ix);
            widest = widest.max(measure_text_width(&text.into(), px(14.), window));
        }
        let header = self.shell.name_at(col_ix);
        widest = widest.max(measure_text_width(&header.into(), px(14.), window));
        Some(px(widest))
    }
}

/// The table below the diagram: where the connections go right now.
fn summary_table(
    connections: &[Connection],
    window: &mut Window,
    cx: &mut Context<App>,
) -> AnyElement {
    let rows = summary_rows(connections);
    let table = window.use_keyed_state("policy-view-summary-table", cx, |window, cx| {
        TableState::new(SummaryDelegate::new(), window, cx)
            .sortable(true)
            .row_selectable(false)
            .col_selectable(false)
    });
    table.update(cx, |table, cx| {
        if table.delegate_mut().set_rows(&rows) {
            cx.notify();
        }
    });
    let controls = window.use_keyed_state("policy-view-summary-controls", cx, |window, cx| {
        TableControls::new(window, cx, table.clone(), "policy-view-summary", &[])
    });
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(div().text_sm().font_semibold().child("连接去向"))
                .child(controls),
        )
        .child(
            div()
                .h(px(260.))
                .rounded_md()
                .border_1()
                .border_color(cx.theme().border)
                .child(
                    DataTable::new(&table)
                        .stripe(true)
                        .bordered(true)
                        .with_size(Size::Small)
                        .accessibility_label("连接去向"),
                ),
        )
        .into_any_element()
}

/// Adds a node to the diagram, or returns the index of the one that is already
/// there.
fn push_node(
    nodes: &mut Vec<FlowNode>,
    index: &mut std::collections::HashMap<String, usize>,
    node: FlowNode,
) -> usize {
    if let Some(existing) = index.get(&node.id) {
        return *existing;
    }
    let position = nodes.len();
    nodes.push(node);
    index.insert(nodes[position].id.clone(), position);
    position
}

/// The rules of a policy group as the tooltip shows them: one rule per line.
///
/// A group with many rules would make the tooltip taller than the screen, so
/// only the first few are listed and the rest is counted.
fn rule_list(rules: &[String]) -> String {
    const SHOWN: usize = 8;
    if rules.len() <= SHOWN {
        return rules.join("\n");
    }
    let mut lines: Vec<&str> = rules.iter().take(SHOWN).map(String::as_str).collect();
    let rest = format!("等 {} 条规则", rules.len());
    lines.push(&rest);
    lines.join("\n")
}

/// The member the core says a group points at right now ✓.
///
/// The core says it for every group it knows ✓, so the diagram can show which
/// node an exit group has picked ✓.
fn current_member(input: &FlowInput, name: &str) -> Option<String> {
    input
        .selections
        .get(name)
        .and_then(|selection| selection.now.clone())
}

/// The count of the members of an exit group, the way the diagram says it ✓.
fn exit_count(exit: &ExitInfo) -> String {
    format!(
        "{} {}",
        exit.nodes,
        exit.count_label.as_deref().unwrap_or("个节点")
    )
}

/// What an exit the core brings itself is ✓.
fn builtin_exit_kind(name: &str) -> &'static str {
    if name == crate::features::routing_rules::DIRECT {
        "直连"
    } else if name == crate::features::routing_rules::REJECT {
        "拒绝"
    } else {
        "兜底分组"
    }
}

/// The exit a rule points at directly, when it does not point at a policy
/// group: the built-in fallback, `DIRECT` or `REJECT`.
///
/// The second value is the name the core knows the exit by.
fn direct_exit(rule: &RoutingRule) -> Option<(String, String)> {
    if rule.target == FALLBACK_EXIT_ID {
        return Some((
            format!("exit:{FALLBACK_EXIT_ID}"),
            crate::features::node_groups::FALLBACK_EXIT_NAME.to_string(),
        ));
    }
    if rule.target == crate::features::routing_rules::DIRECT {
        return Some(("exit:DIRECT".to_string(), "DIRECT".to_string()));
    }
    if rule.target == crate::features::routing_rules::REJECT {
        return Some(("exit:REJECT".to_string(), "REJECT".to_string()));
    }
    // The rule points at a policy group that is gone or disabled.
    None
}

/// The rule as it is drawn on the diagram: the type and the content, without the
/// target, which is the node the rule points at.
fn rule_text(rule: &RoutingRule) -> String {
    if rule.kind.needs_value() {
        format!("{},{}", rule.kind.config_name(), rule.value.trim())
    } else {
        rule.kind.config_name().to_string()
    }
}

#[cfg(test)]
mod tests {
    // The parent's glob import brings in `gpui_kit::*`, whose `test` module
    // shadows the built-in `#[test]` attribute, so the imports are explicit.
    use super::{
        build_flow_from, only_active_flow, rule_text, summary_rows, ExitInfo, FlowInput, Layer,
    };
    use crate::features::core_stats::connections::Connection;
    use crate::features::node_groups::FALLBACK_EXIT_ID;
    use crate::features::policy_groups::{GroupSelection, PolicyGroup, PolicyMember};
    use crate::features::routing_rules::{RoutingRule, RuleKind};
    use std::collections::HashMap;

    fn rule(id: &str, kind: RuleKind, value: &str, target: &str) -> RoutingRule {
        RoutingRule {
            no_resolve: false,
            src: false,
            rule_set: None,
            id: id.to_string(),
            kind,
            value: value.to_string(),
            target: target.to_string(),
            enabled: true,
            position: 0,
        }
    }

    fn policy(id: &str, name: &str, members: Vec<PolicyMember>) -> PolicyGroup {
        PolicyGroup {
            icon: None,
            default_selected: None,
            id: id.to_string(),
            name: name.to_string(),
            kind: crate::features::node_groups::GroupKind::Select,
            params: crate::features::node_groups::GroupParams::default(),
            members,
            enabled: true,
            position: 0,
        }
    }

    fn exits() -> Vec<ExitInfo> {
        vec![
            ExitInfo {
                id: "g1".to_string(),
                name: "香港".to_string(),
                nodes: 3,
                count_label: None,
            },
            ExitInfo {
                id: FALLBACK_EXIT_ID.to_string(),
                name: crate::features::node_groups::FALLBACK_EXIT_NAME.to_string(),
                nodes: 10,
                count_label: Some("个出口分组".to_string()),
            },
        ]
    }

    fn nodes() -> HashMap<String, String> {
        let mut nodes = HashMap::new();
        nodes.insert("sub/01".to_string(), "HK 01".to_string());
        nodes
    }

    /// The selections of a diagram whose groups point at nothing ✓.
    fn no_selections() -> &'static HashMap<String, GroupSelection> {
        static NONE: std::sync::OnceLock<HashMap<String, GroupSelection>> =
            std::sync::OnceLock::new();
        NONE.get_or_init(HashMap::new)
    }

    /// The selections of the groups that point at the given members ✓.
    fn selections(pairs: &[(&str, &str)]) -> HashMap<String, GroupSelection> {
        pairs
            .iter()
            .map(|(name, member)| {
                (
                    name.to_string(),
                    GroupSelection {
                        now: Some(member.to_string()),
                        ..GroupSelection::default()
                    },
                )
            })
            .collect()
    }

    fn input<'a>(
        policies: &'a [PolicyGroup],
        rules: &'a [RoutingRule],
        exits: &'a [ExitInfo],
        nodes: &'a HashMap<String, String>,
    ) -> FlowInput<'a> {
        FlowInput {
            policies,
            rules,
            exits,
            nodes,
            selections: no_selections(),
            connections: &[],
        }
    }

    fn connection(rule: &str, payload: &str, chains: &[&str]) -> Connection {
        Connection {
            rule: rule.to_string(),
            rule_payload: payload.to_string(),
            chains: chains.iter().map(|name| name.to_string()).collect(),
            ..Connection::default()
        }
    }

    /// The label of the node with the given key.
    fn label_of(flow: &super::Flow, id: &str) -> Option<String> {
        flow.nodes
            .iter()
            .find(|node| node.id == id)
            .map(|node| node.label.clone())
    }

    #[test]
    fn a_rule_is_drawn_without_its_target() {
        let rule = rule("r1", RuleKind::DomainSuffix, "google.com", "p1");
        assert_eq!(rule_text(&rule), "DOMAIN-SUFFIX,google.com");
    }

    #[test]
    fn a_rule_that_matches_everything_has_no_content() {
        let rule = rule("r1", RuleKind::Match, "", "p1");
        assert_eq!(rule_text(&rule), "MATCH");
    }

    #[test]
    fn a_rule_and_its_policy_group_are_connected() {
        let policies = vec![policy(
            "p1",
            "我的策略",
            vec![PolicyMember::Group {
                id: "g1".to_string(),
            }],
        )];
        let rules = vec![rule("r1", RuleKind::DomainSuffix, "google.com", "p1")];
        let exits = exits();
        let nodes = nodes();
        let flow = build_flow_from(&input(&policies, &rules, &exits, &nodes));
        assert_eq!(flow.links.len(), 2);
        assert_eq!(
            label_of(&flow, "rule:r1").as_deref(),
            Some("DOMAIN-SUFFIX,google.com")
        );
        assert_eq!(label_of(&flow, "policy:p1").as_deref(), Some("我的策略"));
        assert_eq!(label_of(&flow, "exit:g1").as_deref(), Some("香港"));
    }

    #[test]
    fn the_tooltip_of_a_policy_group_names_the_rules_that_hit_it() {
        let policies = vec![policy(
            "p1",
            "我的策略",
            vec![PolicyMember::Group {
                id: "g1".to_string(),
            }],
        )];
        let rules = vec![
            rule("r1", RuleKind::DomainSuffix, "google.com", "p1"),
            rule("r2", RuleKind::Geoip, "CN", "p1"),
        ];
        let exits = exits();
        let nodes = nodes();
        let flow = build_flow_from(&input(&policies, &rules, &exits, &nodes));
        let policy_node = flow
            .nodes
            .iter()
            .find(|node| node.id == "policy:p1")
            .unwrap();
        assert_eq!(policy_node.tooltip_name, "命中的规则");
        assert_eq!(
            policy_node.tooltip_value,
            "DOMAIN-SUFFIX,google.com\nGEOIP,CN"
        );
        assert_eq!(policy_node.value.as_deref(), Some("2 条规则"));
    }

    #[test]
    fn the_built_in_policy_group_is_drawn_as_an_exit() {
        // The built-in policy group with the exit groups ✓.
        let mut default = policy(
            crate::features::policy_groups::DEFAULT_GROUP_ID,
            "默认节点",
            vec![PolicyMember::Group {
                id: "g1".to_string(),
            }],
        );
        default.id = crate::features::policy_groups::DEFAULT_GROUP_ID.to_string();
        // A policy group that holds it ✓.
        let policies = vec![
            default,
            policy(
                "p1",
                "我的策略",
                vec![PolicyMember::Group {
                    id: crate::features::policy_groups::DEFAULT_GROUP_ID.to_string(),
                }],
            ),
        ];
        let rules = vec![rule("r1", RuleKind::Match, "", "p1")];
        // The exits of the diagram ✓: the built-in policy group is one of
        // them ✓, because it is a member of the other policy groups ✓.
        let mut exits = exits();
        exits.push(ExitInfo {
            id: crate::features::policy_groups::DEFAULT_GROUP_ID.to_string(),
            name: "默认节点".to_string(),
            nodes: 1,
            count_label: Some("个出口分组".to_string()),
        });
        let nodes = nodes();
        let flow = build_flow_from(&input(&policies, &rules, &exits, &nodes));
        // Nothing is left out ✓: the built-in policy group is there ✓.
        assert_eq!(flow.dropped_members, 0);
        assert_eq!(
            label_of(&flow, "exit:built-in-default-nodes").as_deref(),
            Some("默认节点")
        );
    }

    #[test]
    fn a_member_that_is_gone_is_left_out() {
        let policies = vec![policy(
            "p1",
            "我的策略",
            vec![
                PolicyMember::Group {
                    id: "gone".to_string(),
                },
                PolicyMember::Node {
                    id: "sub/gone".to_string(),
                },
                PolicyMember::Node {
                    id: "sub/01".to_string(),
                },
            ],
        )];
        let rules = vec![rule("r1", RuleKind::Match, "", "p1")];
        let exits = exits();
        let nodes = nodes();
        let flow = build_flow_from(&input(&policies, &rules, &exits, &nodes));
        // The rule, the policy group and the one node that is still there.
        assert_eq!(flow.links.len(), 2);
        assert_eq!(flow.dropped_members, 2);
        // The node that is still there is a node of the diagram ✓.
        assert!(label_of(&flow, "node:sub/01").is_some());
    }

    #[test]
    fn a_rule_that_points_at_a_gone_policy_group_is_left_out() {
        let policies = vec![];
        let rules = vec![rule("r1", RuleKind::Match, "", "gone")];
        let exits = exits();
        let nodes = nodes();
        let flow = build_flow_from(&input(&policies, &rules, &exits, &nodes));
        assert!(flow.links.is_empty());
        assert_eq!(flow.dropped_rules, 1);
    }

    #[test]
    fn a_rule_that_points_at_direct_goes_straight_to_it() {
        let policies = vec![];
        let rules = vec![rule("r1", RuleKind::Match, "", "DIRECT")];
        let exits = exits();
        let nodes = nodes();
        let flow = build_flow_from(&input(&policies, &rules, &exits, &nodes));
        assert_eq!(flow.links.len(), 1);
        assert_eq!(label_of(&flow, "exit:DIRECT").as_deref(), Some("DIRECT"));
    }

    #[test]
    fn a_disabled_policy_group_is_not_drawn() {
        let mut policy = policy(
            "p1",
            "我的策略",
            vec![PolicyMember::Group {
                id: "g1".to_string(),
            }],
        );
        policy.enabled = false;
        let policies = vec![policy];
        let rules = vec![rule("r1", RuleKind::Match, "", "p1")];
        let exits = exits();
        let nodes = nodes();
        let flow = build_flow_from(&input(&policies, &rules, &exits, &nodes));
        assert!(flow.links.is_empty());
        assert_eq!(flow.dropped_rules, 1);
    }

    #[test]
    fn a_group_with_many_rules_lists_the_first_few_of_them() {
        let rules: Vec<String> = (0..12).map(|index| format!("RULE,{index}")).collect();
        let listed = super::rule_list(&rules);
        let lines: Vec<&str> = listed.lines().collect();
        assert_eq!(lines.len(), 9);
        assert_eq!(lines[0], "RULE,0");
        assert_eq!(lines[8], "等 12 条规则");
    }

    #[test]
    fn a_group_with_few_rules_lists_all_of_them() {
        let rules: Vec<String> = (0..3).map(|index| format!("RULE,{index}")).collect();
        assert_eq!(super::rule_list(&rules), "RULE,0\nRULE,1\nRULE,2");
    }

    #[test]
    fn a_rule_and_its_policy_group_share_a_flow() {
        let policies = vec![policy(
            "p1",
            "我的策略",
            vec![PolicyMember::Group {
                id: "g1".to_string(),
            }],
        )];
        let rules = vec![rule("r1", RuleKind::Match, "", "p1")];
        let exits = exits();
        let nodes = nodes();
        let flow = build_flow_from(&input(&policies, &rules, &exits, &nodes));
        let of = |id: &str| {
            flow.nodes
                .iter()
                .find(|node| node.id == id)
                .map(|node| (node.flow, node.shade))
        };
        let (policy_flow, policy_shade) = of("policy:p1").unwrap();
        let (rule_flow, _) = of("rule:r1").unwrap();
        assert_eq!(policy_flow, Some(0));
        assert_eq!(rule_flow, policy_flow, "the rule is part of the same flow");
        assert_eq!(policy_shade, 0.);
    }

    #[test]
    fn the_rules_of_one_flow_differ_in_shade() {
        let policies = vec![policy(
            "p1",
            "我的策略",
            vec![PolicyMember::Group {
                id: "g1".to_string(),
            }],
        )];
        let rules = vec![
            rule("r1", RuleKind::Domain, "a.com", "p1"),
            rule("r2", RuleKind::Domain, "b.com", "p1"),
        ];
        let exits = exits();
        let nodes = nodes();
        let flow = build_flow_from(&input(&policies, &rules, &exits, &nodes));
        let shade = |id: &str| {
            flow.nodes
                .iter()
                .find(|node| node.id == id)
                .map(|node| node.shade)
                .unwrap()
        };
        assert_ne!(shade("rule:r1"), shade("rule:r2"));
    }

    #[test]
    fn an_exit_several_groups_share_stays_neutral() {
        let policies = vec![
            policy(
                "p1",
                "策略一",
                vec![PolicyMember::Group {
                    id: "g1".to_string(),
                }],
            ),
            policy(
                "p2",
                "策略二",
                vec![PolicyMember::Group {
                    id: "g1".to_string(),
                }],
            ),
        ];
        let rules = vec![rule("r1", RuleKind::Match, "", "p1")];
        let exits = exits();
        let nodes = nodes();
        let flow = build_flow_from(&input(&policies, &rules, &exits, &nodes));
        let exit = flow.nodes.iter().find(|node| node.id == "exit:g1").unwrap();
        assert_eq!(exit.flow, None, "the exit belongs to no single flow");
    }

    #[test]
    fn an_exit_of_one_group_takes_that_groups_flow() {
        let policies = vec![policy(
            "p1",
            "我的策略",
            vec![PolicyMember::Group {
                id: "g1".to_string(),
            }],
        )];
        let rules = vec![rule("r1", RuleKind::Match, "", "p1")];
        let exits = exits();
        let nodes = nodes();
        let flow = build_flow_from(&input(&policies, &rules, &exits, &nodes));
        let exit = flow.nodes.iter().find(|node| node.id == "exit:g1").unwrap();
        assert_eq!(exit.flow, Some(0));
    }

    #[test]
    fn every_flow_gets_its_own_hue() {
        // The hues walk around the colour wheel, so two flows never share one.
        let palette = super::flow_palette(4, &gpui_kit::component::theme::Theme::default());
        let hues: Vec<f32> = palette.iter().map(|color| color.h).collect();
        for (index, hue) in hues.iter().enumerate() {
            for other in hues.iter().skip(index + 1) {
                assert!((hue - other).abs() > 0.01, "{hues:?}");
            }
        }
    }

    #[test]
    fn the_layers_are_the_layers_of_the_policy() {
        let policies = vec![policy(
            "p1",
            "我的策略",
            vec![PolicyMember::Group {
                id: "g1".to_string(),
            }],
        )];
        let rules = vec![rule("r1", RuleKind::Match, "", "p1")];
        let exits = exits();
        let nodes = nodes();
        let flow = build_flow_from(&input(&policies, &rules, &exits, &nodes));
        let layers: Vec<Layer> = flow.nodes.iter().map(|node| node.layer).collect();
        assert!(layers.contains(&Layer::Rule));
        assert!(layers.contains(&Layer::Policy));
        assert!(layers.contains(&Layer::Exit));
    }

    /// A connection is counted on the link of the rule that matched it and on
    /// the link of the policy group to the exit it picked.
    #[test]
    fn a_connection_is_counted_on_the_links_it_went_through() {
        let policies = vec![policy(
            "p1",
            "我的策略",
            vec![PolicyMember::Group {
                id: "g1".to_string(),
            }],
        )];
        let rules = vec![rule("r1", RuleKind::DomainSuffix, "google.com", "p1")];
        let exits = exits();
        let nodes = nodes();
        // The core lists the chain from the exit outwards.
        let connections = vec![connection(
            "DOMAIN-SUFFIX",
            "google.com",
            &["HK 01", "香港", "我的策略"],
        )];
        let mut flow_input = input(&policies, &rules, &exits, &nodes);
        flow_input.connections = &connections;
        let flow = build_flow_from(&flow_input);
        // The link of the rule to the policy group, and the one of the policy
        // group to the exit: both carry the connection.
        let rule_link = flow
            .links
            .iter()
            .find(|link| flow.nodes[link.source].layer == Layer::Rule)
            .expect("the rule is linked to its policy group");
        assert_eq!(rule_link.value, 2.);
        assert_eq!(rule_link.connections, 1);
        let exit_link = flow
            .links
            .iter()
            .find(|link| flow.nodes[link.source].layer == Layer::Policy)
            .expect("the policy group is linked to its exit");
        assert_eq!(exit_link.value, 2.);
        assert_eq!(exit_link.connections, 1);
    }

    /// A connection that went through the built-in group on its way is
    /// counted on the link of that group to the exit, and not on a link that
    /// is not in the diagram.
    #[test]
    fn a_connection_through_the_built_in_group_is_counted_on_its_link() {
        let policies = vec![
            policy(
                crate::features::policy_groups::DEFAULT_GROUP_ID,
                "默认节点",
                vec![PolicyMember::Group {
                    id: "g1".to_string(),
                }],
            ),
            policy(
                "p1",
                "我的策略",
                vec![PolicyMember::Group {
                    id: crate::features::policy_groups::DEFAULT_GROUP_ID.to_string(),
                }],
            ),
        ];
        let rules = vec![rule("r1", RuleKind::DomainSuffix, "google.com", "p1")];
        let exits = exits();
        let nodes = nodes();
        // The core lists the chain from the exit outwards; the rule matched
        // 「我的策略」, which sent it to the built-in group.
        let connections = vec![connection(
            "DOMAIN-SUFFIX",
            "google.com",
            &["HK 01", "香港", "默认节点", "我的策略"],
        )];
        let mut flow_input = input(&policies, &rules, &exits, &nodes);
        flow_input.connections = &connections;
        let flow = build_flow_from(&flow_input);
        let link = flow
            .links
            .iter()
            .find(|link| {
                flow.nodes[link.source].label == "默认节点"
                    && flow.nodes[link.target].label == "香港"
            })
            .expect("the built-in group is linked to the exit");
        assert_eq!(link.connections, 1, "the connection went that way");
    }

    /// Only the links that carry a connection stay, and the nodes they touch.
    #[test]
    fn only_the_links_with_connections_stay() {
        let policies = vec![policy(
            "p1",
            "我的策略",
            vec![PolicyMember::Group {
                id: "g1".to_string(),
            }],
        )];
        let rules = vec![rule("r1", RuleKind::DomainSuffix, "google.com", "p1")];
        let exits = exits();
        let nodes = nodes();
        let connections = vec![connection(
            "DOMAIN-SUFFIX",
            "google.com",
            &["HK 01", "香港", "我的策略"],
        )];
        let mut flow_input = input(&policies, &rules, &exits, &nodes);
        flow_input.connections = &connections;
        let flow = only_active_flow(&build_flow_from(&flow_input));
        assert_eq!(flow.links.len(), 2);
        assert!(flow.links.iter().all(|link| link.connections > 0));
        // Nothing is connected: nothing is drawn.
        let empty = only_active_flow(&build_flow_from(&input(&policies, &rules, &exits, &nodes)));
        assert!(empty.links.is_empty());
        assert!(empty.nodes.is_empty());
    }

    /// The table below the diagram holds one row for every way the connections
    /// go, with how many went that way.
    #[test]
    fn the_rows_below_the_diagram_count_the_connections_of_every_way() {
        let connections = vec![
            connection(
                "DOMAIN-SUFFIX",
                "google.com",
                &["HK 01", "香港", "我的策略"],
            ),
            connection(
                "DOMAIN-SUFFIX",
                "google.com",
                &["HK 01", "香港", "我的策略"],
            ),
            connection("GEOIP", "CN", &["HK 01", "香港", "我的策略"]),
        ];
        let rows = summary_rows(&connections);
        assert_eq!(rows.len(), 2);
        let google = rows
            .iter()
            .find(|row| row.rule == "DOMAIN-SUFFIX,google.com")
            .expect("the rule of google.com");
        // The policy group is the last name of the chain, the exit the first.
        assert_eq!(google.policy, "我的策略");
        assert_eq!(google.exit, "HK 01");
        assert_eq!(google.count, 2);
        assert_eq!(
            rows.iter().map(|row| row.count).sum::<usize>(),
            connections.len()
        );
    }

    /// The exit group points at the node it has picked ✓, and the node is a
    /// node of the diagram ✓.
    #[test]
    fn the_exit_group_points_at_the_node_it_has_picked() {
        let policies = vec![policy(
            "p1",
            "我的策略",
            vec![PolicyMember::Group {
                id: "g1".to_string(),
            }],
        )];
        let rules = vec![rule("r1", RuleKind::Match, "", "p1")];
        let exits = exits();
        let nodes = nodes();
        let selections = selections(&[("香港", "HK 01")]);
        let mut flow_input = input(&policies, &rules, &exits, &nodes);
        flow_input.selections = &selections;
        let flow = build_flow_from(&flow_input);
        // Under the name of the exit group: the member it points at ✓.
        let exit = flow.nodes.iter().find(|node| node.id == "exit:g1").unwrap();
        assert_eq!(exit.value.as_deref(), Some("HK 01"));
        // The node is a node of the diagram ✓.
        let node = flow
            .nodes
            .iter()
            .find(|node| node.layer == Layer::Node)
            .expect("the node is on the diagram");
        assert_eq!(node.label, "HK 01");
        // The exit group is linked to it ✓.
        let link = flow
            .links
            .iter()
            .find(|link| {
                flow.nodes[link.source].layer == Layer::Exit
                    && flow.nodes[link.target].layer == Layer::Node
            })
            .expect("the exit group is linked to its node");
        assert_eq!(flow.nodes[link.target].label, "HK 01");
    }

    /// The single nodes of a policy group are nodes of the diagram ✓, and not
    /// one node with a count ✓.
    #[test]
    fn the_single_nodes_of_a_policy_group_are_nodes_of_the_diagram() {
        let policies = vec![policy(
            "p1",
            "我的策略",
            vec![PolicyMember::Node {
                id: "sub/01".to_string(),
            }],
        )];
        let rules = vec![rule("r1", RuleKind::Match, "", "p1")];
        let exits = exits();
        let nodes = nodes();
        let flow = build_flow_from(&input(&policies, &rules, &exits, &nodes));
        assert!(
            flow.nodes
                .iter()
                .all(|node| !node.label.contains("单个节点")),
            "the nodes are not collapsed into one"
        );
        let node = flow
            .nodes
            .iter()
            .find(|node| node.layer == Layer::Node)
            .expect("the node is on the diagram");
        assert_eq!(node.label, "HK 01");
        // The policy group is linked to the node ✓.
        let link = flow
            .links
            .iter()
            .find(|link| flow.nodes[link.target].layer == Layer::Node)
            .expect("the policy group is linked to the node");
        assert_eq!(flow.nodes[link.source].layer, Layer::Policy);
    }

    /// The chain of the diagram is read from the left to the right ✓: the rule
    /// hits the policy group ✓, the policy group leads through the exit group
    /// ✓, and the exit group points at the node ✓.
    #[test]
    fn the_chain_is_read_from_the_left_to_the_right() {
        let policies = vec![policy(
            "p1",
            "我的策略",
            vec![PolicyMember::Group {
                id: "g1".to_string(),
            }],
        )];
        let rules = vec![rule("r1", RuleKind::Match, "", "p1")];
        let exits = exits();
        let nodes = nodes();
        let selections = selections(&[("香港", "HK 01")]);
        let mut flow_input = input(&policies, &rules, &exits, &nodes);
        flow_input.selections = &selections;
        let flow = build_flow_from(&flow_input);
        let chain: Vec<Layer> = flow
            .links
            .iter()
            .map(|link| flow.nodes[link.source].layer)
            .collect();
        assert_eq!(
            chain,
            vec![Layer::Rule, Layer::Policy, Layer::Exit],
            "the flows run from the rule to the node"
        );
        // The last flow ends at the node ✓.
        let last = flow.links.last().unwrap();
        assert_eq!(flow.nodes[last.target].layer, Layer::Node);
    }
}
