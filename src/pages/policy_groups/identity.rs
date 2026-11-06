//! The identity of a group: its icon, its name, its type and the node it has
//! picked.
//!
//! The exit groups and the policy groups show their identity the same way, so
//! it lives here and both use it.

use gpui_kit::base::StyledExt as _;
use gpui_kit::component::tag::Tag;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::App;
use crate::features::node_groups::GroupKind;
use crate::pages::components::icon_picker::{group_icon_sized, GROUP_ICON_SIZE};

/// The node a group has picked, as the core reports it.
///
/// Every group of the runtime configuration is a proxy group of the core, and
/// the core answers which member it points at. A group the core does not know
/// (it was not written to the runtime configuration) has no node.
///
/// A load balance group spreads the traffic over its nodes, so the core names
/// no single one; it says so instead.
pub fn picked_node(app: &App, group: &str, kind: GroupKind) -> Option<String> {
    if let Some(picked) = app.policy_groups.selections.get(group) {
        return Some(picked.clone());
    }
    match kind {
        GroupKind::LoadBalance => Some("按节点分配".to_string()),
        _ => None,
    }
}

/// What a group card says about its group.
pub struct GroupIdentity<'a> {
    /// The name of the group.
    pub name: &'a str,
    /// The address of the icon of the group, when it has one.
    pub icon: Option<&'a str>,
    /// The type of the group, e.g. `手动选择`.
    pub kind: &'a str,
    /// The node the group has picked, when the core says one.
    pub picked: Option<&'a str>,
    /// Whether the group is expanded, when it can be expanded at all.
    ///
    /// `None` means the group cannot be expanded, so it has no arrow.
    pub expanded: Option<bool>,
    /// The tags that follow the node, e.g. the number of nodes.
    pub tags: Vec<AnyElement>,
}

/// The identity of a group: the icon on the left, the name next to it, and
/// under the name the type of the group with the node it has picked.
pub fn identity(identity: GroupIdentity, cx: &mut Context<App>) -> AnyElement {
    let name = div()
        .flex()
        .items_center()
        .gap_2()
        .min_w_0()
        .when(identity.expanded.is_some(), |this| {
            this.child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(if identity.expanded == Some(true) {
                        "▾"
                    } else {
                        "▸"
                    }),
            )
        })
        .child(
            div()
                .text_lg()
                .font_semibold()
                .truncate()
                .child(identity.name.to_string()),
        );

    div()
        .flex()
        .items_center()
        .gap_3()
        .min_w_0()
        .flex_1()
        .child(match group_icon_sized(identity.icon, GROUP_ICON_SIZE, cx) {
            Some(icon) => icon,
            // A group without an icon keeps the place of one, so the names of
            // the cards line up.
            None => div()
                .size(px(GROUP_ICON_SIZE))
                .flex_shrink_0()
                .into_any_element(),
        })
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .min_w_0()
                .flex_1()
                .child(name)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .flex_wrap()
                        .min_w_0()
                        .child(Tag::primary().outline().child(identity.kind.to_string()))
                        .child(
                            div()
                                .text_sm()
                                .text_color(cx.theme().muted_foreground)
                                .truncate()
                                .child(identity.picked.unwrap_or("未选择节点").to_string()),
                        )
                        .children(identity.tags),
                ),
        )
        .into_any_element()
}
