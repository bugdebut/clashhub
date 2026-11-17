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
pub mod identity;
pub mod presets;
pub mod preview;
pub mod rules;
pub mod view;

/// The gap between the cards of a list.
pub(super) const CARD_GAP: f32 = 12.;

/// Where a dragged card would be dropped.
///
/// The card follows the pointer ✓, so how far it has moved tells which place
/// it is dropped in ✓: one card is this high ✓, so every card it has passed
/// is one place ✓. The card can be dropped before the first one and after the
/// last one ✓.
///
/// The place the pointer was in when the drag began is remembered ✓, so the
/// card can be dropped where it was picked up ✓.
pub(super) fn drag_target(
    index: usize,
    origin: &mut Option<(usize, f32)>,
    position: f32,
    height: f32,
    count: usize,
) -> usize {
    if count == 0 {
        return 0;
    }
    // The drag begins where the pointer was the first time ✓; the drag of
    // another card begins over ✓.
    let start = match origin {
        Some((old_index, y)) if *old_index == index => *y,
        _ => {
            *origin = Some((index, position));
            position
        }
    };
    // One card is this high ✓: the card and the gap under it ✓.
    let step = (height + CARD_GAP).max(1.0);
    let moved = position - start;
    let offset = (moved / step).round() as i32;
    (index as i32 + offset).clamp(0, count as i32 - 1) as usize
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
    use super::drag_target;

    #[test]
    fn a_card_that_is_dragged_down_goes_down() {
        let mut origin = None;
        // The drag begins at the second card ✓.
        let start = drag_target(1, &mut origin, 100.0, 80.0, 5);
        assert_eq!(start, 1);
        // One card down ✓ (the card is 80 high and the gap under it 12 ✓).
        let target = drag_target(1, &mut origin, 100.0 + 92.0, 80.0, 5);
        assert_eq!(target, 2);
    }

    #[test]
    fn a_card_that_is_dragged_up_goes_up() {
        let mut origin = None;
        let start = drag_target(3, &mut origin, 100.0, 80.0, 5);
        assert_eq!(start, 3);
        // Two cards up ✓.
        let target = drag_target(3, &mut origin, 100.0 - 184.0, 80.0, 5);
        assert_eq!(target, 1);
    }

    #[test]
    fn a_card_stays_in_the_list() {
        let mut origin = None;
        // Up beyond the first one ✓.
        drag_target(1, &mut origin, 100.0, 80.0, 5);
        let target = drag_target(1, &mut origin, 100.0 - 1000.0, 80.0, 5);
        assert_eq!(target, 0);
        // Down beyond the last one ✓.
        let mut origin = None;
        drag_target(3, &mut origin, 100.0, 80.0, 5);
        let target = drag_target(3, &mut origin, 100.0 + 1000.0, 80.0, 5);
        assert_eq!(target, 4);
    }

    #[test]
    fn the_drag_of_another_card_begins_over() {
        let mut origin = None;
        drag_target(1, &mut origin, 100.0, 80.0, 5);
        // Another card is dragged ✓, so the place the pointer began in is
        // forgotten ✓.
        let target = drag_target(2, &mut origin, 100.0 + 92.0, 80.0, 5);
        assert_eq!(target, 2);
    }
}
