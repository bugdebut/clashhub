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
pub mod fallback;
pub mod flow_chart;
pub mod groups;
pub mod identity;
pub mod presets;
pub mod preview;
pub mod rule_set_names;
pub mod rules;
pub mod view;

/// The bar that shows where the dragged card goes ✓.
///
/// It lies on the edge of the card ✓, so it is clear where the card will be
/// put ✓.
pub(super) fn insertion_bar(insertion: Insertion, cx: &mut Context<App>) -> AnyElement {
    let bar = div()
        .absolute()
        .left_0()
        .right_0()
        .h(px(3.))
        .bg(cx.theme().primary);
    match insertion {
        Insertion::Top => bar.top_0(),
        Insertion::Bottom => bar.bottom_0(),
    }
    .into_any_element()
}

/// The line that shows where the dragged card goes.
///
/// The line is between the cards ✓: at the top of a card ✓ means the dragged
/// card goes before it ✓, at the bottom ✓ means it goes after it ✓.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Insertion {
    /// The line is at the top of the card ✓.
    Top,
    /// The line is at the bottom of the card ✓.
    Bottom,
}

/// Where the line is drawn on a card ✓.
///
/// The gap is the number of cards that come before the dragged card ✓; the
/// card that is dragged is not one of them ✓, so the gap moves when it is
/// before the gap ✓.
pub(super) fn insertion_line(
    index: usize,
    target: Option<usize>,
    dragged: Option<usize>,
) -> Option<Insertion> {
    let (target, dragged) = (target?, dragged?);
    let gap = insertion_gap(target, dragged);
    // The line is between the cards ✓: at the bottom of the card before the
    // gap ✓.
    if gap == index + 1 {
        return Some(Insertion::Bottom);
    }
    // Before the first card ✓: the line is at the top of it ✓.
    if gap == 0 && index == 0 {
        return Some(Insertion::Top);
    }
    None
}

/// The gap between the cards of a list.
///
/// The gap belongs to the cards around it ✓, so the pointer can be in the gap
/// ✓ and the card still says where the dragged card goes ✓.
pub(super) const CARD_GAP: f32 = 12.;

/// Where a dragged card is dropped.
///
/// The card under the pointer says where it goes ✓: the pointer in the upper
/// half of that card means the dragged card goes **before** it ✓, in the lower
/// half means **after** it ✓. So the card can be put anywhere ✓, not only
/// where it was ✓.
///
/// The result is the place in the list the dragged card ends up at ✓. The
/// dragged card is taken out of the list before it is put back ✓, so the
/// place of the card under the pointer moves when the dragged card was
/// before it ✓.
///
/// `before` says which half of the card the pointer is in ✓, `dragged` is the
/// place the dragged card has now ✓ and `target` the place of the card under
/// the pointer ✓.
pub(super) fn drop_index(target: usize, dragged: usize, before: bool, count: usize) -> usize {
    if count == 0 {
        return 0;
    }
    let index = if before {
        // Before the card under the pointer ✓.
        target.saturating_sub(usize::from(dragged < target))
    } else {
        // After the card under the pointer ✓.
        target + 1 - usize::from(dragged <= target)
    };
    index.min(count - 1)
}

/// The gap the dragged card is put in ✓.
///
/// The gap is between the cards ✓: the number of cards that come before the
/// dragged card ✓. The card that is dragged is not one of them ✓, so the gap
/// moves when it is before the gap ✓.
pub(super) fn insertion_gap(target: usize, dragged: usize) -> usize {
    target + usize::from(dragged < target)
}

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
            3 => view::render(app, cx),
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

#[cfg(test)]
mod tests {
    use super::drop_index;

    #[test]
    fn a_card_dropped_on_the_upper_half_goes_before_the_card_under_the_pointer() {
        // The third card is dragged ✓ and put on the second one ✓.
        assert_eq!(drop_index(1, 2, true, 5), 1);
        // The first card is dragged ✓ and put on the third one ✓: the place
        // of the card under the pointer moves ✓, because the dragged card is
        // taken out of the list first ✓.
        assert_eq!(drop_index(2, 0, true, 5), 1);
    }

    #[test]
    fn a_card_dropped_on_the_lower_half_goes_after_the_card_under_the_pointer() {
        // The third card is dragged ✓ and put on the second one ✓.
        assert_eq!(drop_index(1, 2, false, 5), 2);
        // The first card is dragged ✓ and put on the third one ✓.
        assert_eq!(drop_index(2, 0, false, 5), 2);
    }

    #[test]
    fn a_card_can_go_up_and_down_anywhere() {
        // The last card is dragged ✓ to the very top ✓.
        assert_eq!(drop_index(0, 4, true, 5), 0);
        // The first card is dragged ✓ to the very bottom ✓.
        assert_eq!(drop_index(4, 0, false, 5), 4);
    }

    #[test]
    fn a_card_stays_in_the_list() {
        // The place is never past the last one ✓.
        assert_eq!(drop_index(4, 0, false, 5), 4);
        assert_eq!(drop_index(0, 4, true, 5), 0);
        // An empty list has no place ✓.
        assert_eq!(drop_index(0, 0, true, 0), 0);
    }
}
