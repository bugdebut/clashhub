//! The 分流策略 page: the routing groups of the core and the rules that send
//! traffic to them.
//!
//! The page has two tabs: 策略组 holds the groups, 路由规则 holds the rules.

use gpui_kit::base::StyledExt as _;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;

use crate::app::App;
use crate::pages::settings::app_entity;

pub mod exits;
pub mod flow_chart;
pub mod groups;
pub mod presets;
pub mod rule_set_names;
pub mod rules;
pub mod tree_table;
pub mod view;

/// The action that makes a group use a member.
///
/// The core is told which member the group should point at ✓, so the traffic
/// of that group goes through it ✓ from then on ✓.
///
/// `None` means the member cannot be picked ✓: the group is not one the user
/// picks a member of ✓ (a group of the kind 自动选择 ✓ or 自动回退 ✓ picks by
/// itself ✓, and a group of the kind 负载均衡 ✓ spreads the traffic ✓), or
/// it is a built-in group ✓.
pub(super) fn pick_member(
    group: Option<&str>,
    member: &str,
    kind: crate::features::node_groups::GroupKind,
    manual_nodes: bool,
) -> crate::pages::components::node_card::ClickAction {
    use crate::features::node_groups::GroupKind;
    let group = group?;
    // A group the user picks a member of ✓: the core listens ✓.
    if kind != GroupKind::Select && !manual_nodes {
        return None;
    }
    let group = group.to_string();
    let member = member.to_string();
    Some(Box::new(move |window, cx| {
        if let Some(app) = app_entity(window, cx) {
            app.update(cx, |app, cx| {
                app.select_group_member(group.clone(), member.clone(), cx);
            });
        }
    }))
}

/// The tabs of the page, in the order the traffic flows: a rule matches the
/// traffic, the policy group picks the exits, the exit group holds the nodes.
const TABS: [&str; 4] = ["路由规则", "策略组", "出口分组", "策略视图"];

/// Page ID: page.policy_groups
/// Aliases: 分流策略, 策略组, 策略, 出口分组, 策略视图
pub fn render(app: &App, window: &mut Window, cx: &mut Context<App>) -> Div {
    div()
        .size_full()
        .flex()
        .flex_col()
        .child(page_header(app, cx))
        .child(tab_bar(app, cx))
        .child(match app.policy_groups.tab {
            1 => groups::render(app, window, cx),
            2 => exits::render(app, window, cx),
            3 => view::render(app, window, cx),
            _ => rules::render(app, window, cx),
        })
}

/// The title of the page.
fn page_header(app: &App, cx: &mut Context<App>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .px_4()
        .pt_4()
        .child(div().text_lg().font_semibold().child("分流策略"))
        .child(
            div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(match app.policy_groups.tab {
                1 => "策略组决定流量有哪些出口，路由规则决定什么流量走哪个出口。",
                2 => "出口分组按条件挑出节点，作为流量离开的出口。内置的漏网之鱼分组兜住全部节点。",
                3 => "整张分流策略的流向图。鼠标停在策略组上，可以看到命中它的规则。",
                _ => "把匹配到的流量分流到策略组。规则从上到下匹配，排在前面的优先级更高。",
            }),
        )
}

/// The tabs that switch between the groups and the rules.
fn tab_bar(app: &App, cx: &mut Context<App>) -> Div {
    div()
        .px_4()
        .pt_3()
        .border_b_1()
        .border_color(cx.theme().border)
        .child(
            TabBar::new("policy-group-tabs")
                .underline()
                .selected_index(app.policy_groups.tab)
                .children(TABS.iter().map(|label| Tab::new().label(*label)))
                .on_click(move |index, window, cx| {
                    if let Some(app) = app_entity(window, cx) {
                        app.update(cx, |app, cx| {
                            app.policy_groups.tab = *index;
                            cx.notify();
                        });
                    }
                }),
        )
}
