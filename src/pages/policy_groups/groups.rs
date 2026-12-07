//! The policy groups of the 分流策略 page: the routing groups of the core and
//! the members they hold.
//!
//! A policy group picks its members by hand: whole exit groups or single
//! nodes. The routing rules live in `rules.rs` and the exit groups in
//! `exits.rs`; the page puts the three together.

use gpui_kit::base::StyledExt as _;
use gpui_kit::component::alert::Alert;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::dialog::DialogEntrance;
use gpui_kit::component::empty::{Empty, EmptyDescription, EmptyHeader, EmptyTitle};
use gpui_kit::component::form::{field, Form};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::menu::{ContextMenuExt as _, DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, WindowExt as _};
use gpui_kit::prelude::{
    FluentBuilder as _, InteractiveElement as _, StatefulInteractiveElement as _,
};
use gpui_kit::*;

use crate::app::{App, RuntimeCheck};
use crate::features::node_groups::{
    GroupKind, GroupParams, LoadBalanceStrategy, NodeGroup, FALLBACK_EXIT_ICON, FALLBACK_EXIT_ID,
    FALLBACK_EXIT_NAME,
};
use crate::features::policy_groups::{
    self, PolicyGroup, PolicyMember, DIRECT, DIRECT_KIND, REJECT, REJECT_KIND,
};
use crate::pages::components::flip_card::FlipCard;
use crate::pages::components::icon_picker::icon_field;
use crate::pages::components::node_card::{
    builtin_card, card_columns, group_card as group_member_card, node_card, proxy_card, soft_tag,
    CardActions, CardId, Delay, NodeState, ProxyCard,
};
use crate::pages::policy_groups::identity::{identity, picked_node, GroupIdentity};
use crate::pages::policy_groups::preview::GroupDragPreview;
use crate::pages::settings::app_entity;

/// How many candidate members the picker shows at once.
const SHOWN_CANDIDATES: usize = 60;

/// How many members a card shows when it is expanded.
const SHOWN_MEMBERS: usize = 40;

/// How tall the members of an expanded card may be.
///
/// The members scroll inside the card ✓, so one group with many members does
/// not push the other groups off the page ✓.
const MEMBER_LIST_HEIGHT: f32 = 420.0;

/// The label of a member that is an exit group.
const KIND_EXIT: &str = "出口分组";

/// The label of a member that is a single node.
const KIND_NODE: &str = "节点";

/// The label of the built-in policy group with the exit groups.
const KIND_DEFAULT: &str = "默认节点";

/// The name of the built-in policy group with the exit groups.
fn default_name(app: &App) -> Option<String> {
    app.policy_groups
        .groups
        .iter()
        .find(|group| policy_groups::is_default_group(group))
        .map(|group| group.name.clone())
}

/// The drag payload of a policy group card.
struct PolicyDrag {
    id: String,
}

/// The policy groups tab: the groups and the button that starts a new one.
pub fn render(app: &App, window: &mut Window, cx: &mut Context<App>) -> Div {
    div()
        .size_full()
        .flex()
        .flex_col()
        .children(app.policy_groups.error.iter().map(|error| {
            Alert::error(SharedString::from("policy-group-error"), error.clone())
                .banner()
                .on_close(|_, window, cx| {
                    if let Some(app) = app_entity(window, cx) {
                        app.update(cx, |app, _| app.policy_groups.error = None);
                    }
                })
        }))
        .child(page_header(cx))
        .child(group_list(app, window, cx))
}

/// The header with the button that starts a new group.
fn page_header(cx: &mut Context<App>) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_3()
        .px_4()
        .py_3()
        .child(
            div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child("直接挑选要放进策略组的出口分组或节点，每个策略组都自带 DIRECT 和 REJECT。"),
        )
        .child(
            Button::new("policy-group-create")
                .primary()
                .small()
                .label("新建策略")
                .on_click(|_, window: &mut Window, cx: &mut gpui_kit::App| {
                    open_group_dialog(window, cx, None);
                }),
        )
}

/// The list of policy groups, or the empty state.
///
/// The groups are cards rather than an accordion, for the same reason as the
/// exit group tab: the accordion's title row is the item's trigger, so a drag
/// that starts there ends with the click that toggles the item.
fn group_list(app: &App, window: &mut Window, cx: &mut Context<App>) -> AnyElement {
    let groups = app.policy_groups.groups.clone();
    div()
        .flex_1()
        .min_h_0()
        .overflow_y_scrollbar()
        .p_4()
        .flex()
        .flex_col()
        .gap_3()
        .when(groups.is_empty(), |this| {
            this.child(
                Empty::new().header(
                    EmptyHeader::new()
                        .title(EmptyTitle::new().child("还没有分流策略"))
                        .description(
                            EmptyDescription::new()
                                .child("新建一个策略，挑选要放进去的出口分组或节点。"),
                        ),
                ),
            )
        })
        .children(
            groups
                .iter()
                .enumerate()
                .map(|(index, group)| group_card(app, group, index, window, cx)),
        )
        // The built-in group is a policy group as well: it holds every node,
        // so a rule always has somewhere to go.
        .child(builtin_group_card(app, window, cx))
        .into_any_element()
}

/// The built-in group: it holds the exit groups and the built-in policy group,
/// so the traffic that matches no rule has a way out.
fn builtin_group_card(app: &App, window: &mut Window, cx: &mut Context<App>) -> AnyElement {
    // The members the built-in group holds ✓: the exit groups ✓ and the
    // built-in policy group ✓.
    let members: Vec<PolicyMember> = app
        .policy_groups
        .fallback
        .as_ref()
        .map(|group| group.members.clone())
        .unwrap_or_default();
    let exits = members
        .iter()
        .filter(|member| {
            matches!(member, PolicyMember::Group { id } if id != policy_groups::DEFAULT_GROUP_ID)
        })
        .count();
    // The line that shows where the dragged card goes ✓.
    let insertion = super::insertion_line(
        0,
        app.policy_groups.drag_target,
        app.policy_groups.drag_index,
    );
    // The built-in group is opened like the others ✓, so the reader sees the
    // members it holds ✓.
    let expanded = app
        .policy_groups
        .expanded
        .iter()
        .any(|item| item == FALLBACK_EXIT_ID);
    let header = identity(
        GroupIdentity {
            name: FALLBACK_EXIT_NAME,
            icon: Some(FALLBACK_EXIT_ICON),
            kind: GroupKind::Select.label(),
            picked: picked_node(app, FALLBACK_EXIT_NAME, GroupKind::Select).as_deref(),
            expanded: Some(expanded),
            tags: vec![
                Tag::secondary()
                    .child(format!("{exits} 个出口分组"))
                    .into_any_element(),
                soft_tag(cx.theme().muted_foreground)
                    .child("内置")
                    .into_any_element(),
            ],
        },
        cx,
    );
    div()
        .id(SharedString::from("policy-group-card-builtin"))
        .flex()
        .flex_col()
        .gap_2()
        .p_4()
        .rounded(cx.theme().radius)
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().background)
        .when_some(insertion, |this, insertion| {
            this.child(super::insertion_bar(insertion, cx))
        })
        .child(
            div()
                .id(SharedString::from("policy-group-toggle-builtin"))
                .flex()
                .items_center()
                .gap_2()
                .min_w_0()
                .flex_1()
                .cursor_pointer()
                .on_click(move |_, window, cx| {
                    if let Some(app) = app_entity(window, cx) {
                        app.update(cx, |app, cx| app.toggle_policy_group(FALLBACK_EXIT_ID, cx));
                    }
                })
                .child(header),
        )
        .child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child("兜住出口分组和默认节点。规则可以直接选它。"),
        )
        // The built-in group is edited like the other ones ✓.
        .context_menu(move |menu, _, _| {
            menu.item(PopupMenuItem::new("编辑分组").on_click({
                move |_, window, cx| {
                    super::fallback::open_dialog(window, cx);
                }
            }))
        })
        .when(expanded, |this| {
            this.child(fallback_member_cards(app, &members, window, cx))
        })
        .into_any_element()
}

/// The members of the built-in group: the built-in policy group with the exit
/// groups, the exit groups themselves, and the core's own entries.
fn fallback_member_cards(
    app: &App,
    members: &[PolicyMember],
    window: &mut Window,
    cx: &mut Context<App>,
) -> AnyElement {
    let scope = format!("fallback-{}", FALLBACK_EXIT_ID);
    let mut cards = div().grid().grid_cols(card_columns(window)).gap_3();
    for member in members {
        let PolicyMember::Group { id } = member else {
            continue;
        };
        // The built-in policy group with the exit groups ✓.
        if id == policy_groups::DEFAULT_GROUP_ID {
            let name = app
                .policy_groups
                .groups
                .iter()
                .find(|group| policy_groups::is_default_group(group))
                .map(|group| group.name.clone())
                .unwrap_or_else(|| policy_groups::DEFAULT_GROUP_NAME.to_string());
            cards = cards.child(proxy_card(
                &CardId::new(&scope, "default"),
                ProxyCard {
                    name,
                    icon: None,
                    subtitle: Some("内置策略组".to_string()),
                    tags: Vec::new(),
                    delay: None,
                    on_click: None,
                    active: false,
                },
                cx,
            ));
            continue;
        }
        // The exit groups ✓.
        let Some(exit) = app.exit_group(id) else {
            continue;
        };
        cards = cards.child(exit_group_card(app, &scope, &exit, None, None, cx));
    }
    // The core's own entries ✓: the group can point at them ✓.
    cards = cards.child(builtin_card(
        &CardId::new(&scope, "direct"),
        DIRECT,
        DIRECT_KIND,
        CardActions {
            on_click: super::pick_member(
                Some(FALLBACK_EXIT_NAME),
                DIRECT,
                GroupKind::Select,
                false,
            ),
            active: false,
        },
        cx,
    ));
    cards = cards.child(builtin_card(
        &CardId::new(&scope, "reject"),
        REJECT,
        REJECT_KIND,
        CardActions {
            on_click: super::pick_member(
                Some(FALLBACK_EXIT_NAME),
                REJECT,
                GroupKind::Select,
                false,
            ),
            active: false,
        },
        cx,
    ));
    div()
        .flex()
        .flex_col()
        .gap_2()
        .max_h(px(MEMBER_LIST_HEIGHT))
        .overflow_y_scrollbar()
        .child(cards)
        .into_any_element()
}

/// One policy group: its name, its members, its actions.
fn group_card(
    app: &App,
    group: &PolicyGroup,
    index: usize,
    window: &mut Window,
    cx: &mut Context<App>,
) -> AnyElement {
    let expanded = group.enabled && app.policy_groups.expanded.contains(&group.id);
    // How many groups there are ✓, so the card knows how far it can go ✓.
    let count = app.policy_groups.groups.len();
    let edit_group = group.clone();
    let delete_id = group.id.clone();
    let toggle_id = group.id.clone();
    let expand_id = group.id.clone();
    let drag_id = group.id.clone();
    let drag_name = group.name.clone();
    let drag_icon = group.icon.clone();
    let drag_kind = group.kind.label().to_string();
    let drag_picked = picked_node(app, &group.name, group.kind);
    let drag_count = app
        .policy_group_members(group)
        .iter()
        .filter(|member| matches!(member, PolicyMember::Group { .. }))
        .count();
    let group_enabled = group.enabled;
    let picked = member_labels(app, group);
    let header = identity(
        GroupIdentity {
            name: &group.name,
            icon: group.icon.as_deref(),
            kind: group.kind.label(),
            picked: picked_node(app, &group.name, group.kind).as_deref(),
            expanded: Some(expanded),
            tags: vec![if group_enabled {
                soft_tag(cx.theme().success)
                    .child("已启用")
                    .into_any_element()
            } else {
                soft_tag(cx.theme().muted_foreground)
                    .child("已禁用")
                    .into_any_element()
            }],
        },
        cx,
    );

    // The built-in group is always the first one ✓, so it is not dragged ✓.
    let built_in = policy_groups::is_default_group(group);
    // The line that shows where the dragged card goes ✓.
    let insertion = super::insertion_line(
        index,
        app.policy_groups.drag_target,
        app.policy_groups.drag_index,
    );
    let card = div()
        .id(SharedString::from(format!(
            "policy-group-card-{}",
            group.id
        )))
        .flex()
        .flex_col()
        .gap_2()
        .p_4()
        .rounded(cx.theme().radius)
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().background)
        .when_some(insertion, |this, insertion| {
            this.child(super::insertion_bar(insertion, cx))
        })
        .when(!built_in, |this| {
            this.on_drag(
                PolicyDrag {
                    id: drag_id.clone(),
                },
                move |_drag, _offset, _window, cx| {
                    cx.new(|_| GroupDragPreview {
                        name: drag_name.clone(),
                        icon: drag_icon.clone(),
                        kind: drag_kind.clone(),
                        picked: drag_picked.clone(),
                        count: Some(drag_count),
                    })
                },
            )
        })
        .on_drag_move(move |event: &DragMoveEvent<PolicyDrag>, window, cx| {
            let position = event.event.position;
            let bounds = event.bounds;
            // Only the card under the pointer says where the drop goes ✓:
            // the kernel tells every card about the move ✓. The gap around
            // the card belongs to it ✓, so the pointer can be in the gap ✓.
            let top = bounds.origin.y - px(super::CARD_GAP);
            let bottom = bounds.origin.y + bounds.size.height + px(super::CARD_GAP);
            if position.y < top || position.y >= bottom {
                return;
            }
            let Some(drag) = event.dragged_item().downcast_ref::<PolicyDrag>() else {
                return;
            };
            if let Some(app) = app_entity(window, &*cx) {
                app.update(cx, |app, _| {
                    let Some(dragged) = app
                        .policy_groups
                        .groups
                        .iter()
                        .position(|group| group.id == drag.id)
                    else {
                        return;
                    };
                    // The dragged card itself ✓: dropping it where it is
                    // changes nothing ✓.
                    if drag.id == drag_id {
                        app.policy_groups.drag_target = Some(dragged);
                        app.policy_groups.drag_index = Some(dragged);
                        return;
                    }
                    // The pointer in the upper half of the card means the
                    // dragged card goes before it ✓, in the lower half after
                    // it ✓.
                    let before = position.y < bounds.origin.y + bounds.size.height / 2.0;
                    let target = super::drop_index(index, dragged, before, count);
                    app.policy_groups.drag_target = Some(target);
                    app.policy_groups.drag_index = Some(dragged);
                });
            }
        })
        .on_drop(move |drag: &PolicyDrag, window, cx| {
            let target =
                app_entity(window, &*cx).and_then(|app| app.read(cx).policy_groups.drag_target);
            if let Some(app) = app_entity(window, &*cx) {
                app.update(cx, |app, cx| {
                    if let Some(target) = target {
                        app.move_policy_group(&drag.id, target, cx);
                    }
                    app.policy_groups.drag_target = None;
                    app.policy_groups.drag_index = None;
                });
            }
        })
        .context_menu(move |menu, _, _| {
            menu.item(PopupMenuItem::new("编辑策略").on_click({
                let edit_group = edit_group.clone();
                move |_, window, cx| {
                    open_group_dialog(window, cx, Some(edit_group.clone()));
                }
            }))
            .item(
                PopupMenuItem::new(if group_enabled {
                    "禁用策略"
                } else {
                    "启用策略"
                })
                .on_click({
                    let toggle_id = toggle_id.clone();
                    let enabled = !group_enabled;
                    move |_, window, cx| {
                        if let Some(app) = app_entity(window, &*cx) {
                            app.update(cx, |app, cx| {
                                app.set_policy_group_enabled(&toggle_id, enabled, cx);
                            });
                        }
                    }
                }),
            )
            .item(PopupMenuItem::separator())
            // The built-in group is in every policy group ✓, so it cannot be
            // deleted ✓.
            .when(!built_in, |this| {
                this.item(PopupMenuItem::new("删除策略").on_click({
                    let delete_id = delete_id.clone();
                    move |_, window, cx| {
                        if let Some(app) = app_entity(window, &*cx) {
                            app.update(cx, |app, cx| app.delete_policy_group(&delete_id, cx));
                        }
                    }
                }))
            })
        })
        .child(
            div().flex().items_center().justify_between().gap_2().child(
                div()
                    .id(SharedString::from(format!(
                        "policy-group-toggle-{}",
                        group.id
                    )))
                    .flex()
                    .items_center()
                    .gap_2()
                    .min_w_0()
                    .flex_1()
                    .cursor_pointer()
                    .on_click({
                        let expand_id = expand_id.clone();
                        let enabled = group_enabled;
                        move |_, window, cx| {
                            if !enabled {
                                return;
                            }
                            if let Some(app) = app_entity(window, &*cx) {
                                app.update(cx, |app, cx| app.toggle_policy_group(&expand_id, cx));
                            }
                        }
                    })
                    .child(header),
            ),
        )
        .child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(if built_in {
                    // The built-in group is in every policy group ✓.
                    "每个策略都有它：先挑这里的出口分组，再挑自己的。".to_string()
                } else {
                    group.summary(
                        picked.iter().filter(|(kind, _)| kind == KIND_EXIT).count(),
                        picked.iter().filter(|(kind, _)| kind == KIND_NODE).count(),
                    )
                }),
        )
        .when(expanded, |this| {
            this.child(member_names(app, group, window, cx))
        })
        .into_any_element();

    // The card slides to its place when the order changes ✓, so the change is
    // seen and not a jump ✓.
    FlipCard::new(group.id.clone(), card).into_any_element()
}

/// The members of a group, as cards.
///
/// Every member is one card in the same grid: a node with the card the node
/// page uses (its protocol and its delay), an exit group with the card that
/// shows the node it has picked, and `DIRECT` and `REJECT` — which every
/// policy group holds — with the card of the core's own entries. A member
/// that does not exist any more says so in a card of its own.
fn member_names(
    app: &App,
    group: &PolicyGroup,
    window: &mut Window,
    cx: &mut Context<App>,
) -> AnyElement {
    let members = app.policy_group_members(group);
    // The core says which member the group points at ✓, so that one is
    // told apart from the others ✓.
    let picked = app.policy_groups.selections.get(&group.name).cloned();
    let total = members.len();
    let shown = members
        .iter()
        .take(SHOWN_MEMBERS)
        .enumerate()
        .collect::<Vec<_>>();

    let mut cards = div().grid().grid_cols(card_columns(window)).gap_3();
    for (index, member) in shown {
        let scope = format!("policy-{}-{}", group.id, index);
        let card = match member {
            PolicyMember::Node { id } => match app.node_entry_by_id(id) {
                // The node is gone: the core does not know it either, so it is
                // left out of the runtime configuration.
                None => missing_member_card("已删除的节点", &scope, cx),
                Some(node) => {
                    let latency = app
                        .subscriptions
                        .latency
                        .get(&node.runtime_name)
                        .cloned()
                        .unwrap_or(crate::features::node_latency::Latency::Pending);
                    let testing = app.subscriptions.latency_target.as_deref()
                        == Some(node.runtime_name.as_str());
                    let caps = app
                        .subscriptions
                        .node_caps
                        .get(&node.runtime_name)
                        .copied()
                        .unwrap_or_default();
                    node_card(
                        &CardId::new(&scope, &node.runtime_name),
                        node,
                        NodeState {
                            caps,
                            latency: &latency,
                            testing,
                            active: picked.as_deref() == Some(&node.runtime_name),
                        },
                        super::pick_member(
                            Some(&group.name),
                            &node.runtime_name,
                            group.kind,
                            false,
                        ),
                        cx,
                    )
                }
            },
            PolicyMember::Group { id } if id == policy_groups::DEFAULT_GROUP_ID => {
                // The built-in group is a policy group ✓, not an exit group ✓:
                // it holds the exit groups ✓, so every policy group holds it
                // ✓ as its first member ✓.
                builtin_card(
                    &CardId::new(&scope, "default-nodes"),
                    policy_groups::DEFAULT_GROUP_NAME,
                    "内置分组",
                    CardActions {
                        on_click: super::pick_member(
                            Some(&group.name),
                            policy_groups::DEFAULT_GROUP_NAME,
                            group.kind,
                            false,
                        ),
                        active: picked.as_deref() == Some(policy_groups::DEFAULT_GROUP_NAME),
                    },
                    cx,
                )
            }
            PolicyMember::Group { id } => match app.exit_group(id) {
                // The exit group is gone, so it contributes nothing.
                None => missing_member_card("已删除的出口分组", &scope, cx),
                Some(exit) => {
                    exit_group_card(app, &scope, &exit, Some(&group.name), picked.as_deref(), cx)
                }
            },
        };
        cards = cards.child(card);
    }

    // The core's own entries are in every policy group, so they get a card too.
    // The group can point at them ✓, so the cards can be clicked ✓.
    let builtin = format!("policy-{}-builtin", group.id);
    cards = cards.child(builtin_card(
        &CardId::new(&builtin, "direct"),
        DIRECT,
        DIRECT_KIND,
        CardActions {
            on_click: super::pick_member(Some(&group.name), DIRECT, group.kind, false),
            active: picked.as_deref() == Some(DIRECT),
        },
        cx,
    ));
    cards = cards.child(builtin_card(
        &CardId::new(&builtin, "reject"),
        REJECT,
        REJECT_KIND,
        CardActions {
            on_click: super::pick_member(Some(&group.name), REJECT, group.kind, false),
            active: picked.as_deref() == Some(REJECT),
        },
        cx,
    ));

    div()
        .flex()
        .flex_col()
        .gap_2()
        // The members have a height of their own ✓, so an expanded card does
        // not push the rest of the page away ✓ and the members that do not fit
        // can be scrolled to ✓.
        .max_h(px(MEMBER_LIST_HEIGHT))
        .overflow_y_scrollbar()
        .child(cards)
        .when(total > SHOWN_MEMBERS, |this| {
            this.child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(format!("等 {total} 个成员，DIRECT 和 REJECT 始终在内")),
            )
        })
        // The members can be picked by hand ✓, so the user knows it ✓.
        .when(group.kind == GroupKind::Select, |this| {
            this.child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child("点一个成员，这个组的流量就走它。"),
            )
        })
        .into_any_element()
}

/// The action that makes a group use a member.
///
/// The core is told which member the group should point at ✓, so the traffic
/// of that group goes through it ✓ from then on ✓.
/// The card of a member that does not exist any more.
///
/// The member is left out of the runtime configuration, so the core does not
/// get a name it cannot resolve. The card says so, so the user knows why the
/// member is not there.
fn missing_member_card(label: &'static str, scope: &str, cx: &mut Context<App>) -> AnyElement {
    proxy_card(
        &CardId::new(scope, "missing"),
        ProxyCard {
            name: label.to_string(),
            icon: None,
            subtitle: Some("已从运行时配置中排除".to_string()),
            on_click: None,
            tags: Vec::new(),
            delay: None,
            active: false,
        },
        cx,
    )
}

/// The card of an exit group that is a member of a policy group.
///
/// The card is the one of a node: the group is the title, and the node the
/// group has picked is the line under it, with that node's delay.
fn exit_group_card(
    app: &App,
    scope: &str,
    exit: &NodeGroup,
    group: Option<&str>,
    active_member: Option<&str>,
    cx: &mut Context<App>,
) -> AnyElement {
    // The core says which member the group has picked.
    let picked = app
        .policy_groups
        .selections
        .get(&exit.name)
        .cloned()
        .unwrap_or_default();
    let node = app.node_entry(&picked);
    let latency = node
        .map(|node| {
            app.subscriptions
                .latency
                .get(&node.runtime_name)
                .cloned()
                .unwrap_or(crate::features::node_latency::Latency::Pending)
        })
        .unwrap_or(crate::features::node_latency::Latency::Pending);
    let testing = node.as_ref().is_some_and(|node| {
        app.subscriptions.latency_target.as_deref() == Some(&node.runtime_name)
    });
    let picked = node.map(|node| Delay {
        node: node.runtime_name.clone(),
        provider: node.subscription.clone(),
        latency,
        testing,
    });
    let card = group_member_card(
        &CardId::new(scope, &exit.name),
        &exit.name,
        exit.icon.as_deref(),
        exit.kind.label(),
        picked.as_ref(),
        CardActions {
            on_click: super::pick_member(
                group,
                &exit.name,
                crate::features::node_groups::GroupKind::Select,
                false,
            ),
            active: active_member == Some(&exit.name),
        },
        cx,
    );
    div()
        .id(SharedString::from(format!("policy-exit-member-{scope}")))
        .child(card)
        .into_any_element()
}

/// The labels of the picked members: what kind each one is and what it is
/// called.
fn member_labels(app: &App, group: &PolicyGroup) -> Vec<(String, String)> {
    let group_names: std::collections::HashMap<&str, &str> = app
        .node_groups
        .groups
        .iter()
        .map(|node_group| (node_group.id.as_str(), node_group.name.as_str()))
        .collect();
    let node_names: std::collections::HashMap<&str, &str> = app
        .nodes
        .iter()
        .map(|node| (node.id.as_str(), node.runtime_name.as_str()))
        .collect();
    group
        .members
        .iter()
        .map(|member| match member {
            PolicyMember::Group { id } => (
                if id == policy_groups::DEFAULT_GROUP_ID {
                    // The built-in policy group with the exit groups ✓.
                    KIND_DEFAULT.to_string()
                } else {
                    KIND_EXIT.to_string()
                },
                if id == FALLBACK_EXIT_ID {
                    FALLBACK_EXIT_NAME.to_string()
                } else if id == policy_groups::DEFAULT_GROUP_ID {
                    default_name(app)
                        .unwrap_or_else(|| policy_groups::DEFAULT_GROUP_NAME.to_string())
                } else {
                    group_names
                        .get(id.as_str())
                        .copied()
                        .unwrap_or(id.as_str())
                        .to_string()
                },
            ),
            PolicyMember::Node { id } => (
                KIND_NODE.to_string(),
                node_names
                    .get(id.as_str())
                    .copied()
                    .unwrap_or(id.as_str())
                    .to_string(),
            ),
        })
        .collect()
}

/// Where the picker looks for the next member.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MemberSource {
    /// The exit groups that can be picked.
    Group,
    /// The nodes that can be picked.
    Node,
}

impl MemberSource {
    const fn label(self) -> &'static str {
        match self {
            Self::Group => "出口分组",
            Self::Node => "节点",
        }
    }
}

/// The exit groups and the nodes the picker offers.
#[derive(Clone, Debug, Default)]
struct Candidates {
    /// The exit groups, by id.
    groups: Vec<(String, String)>,
    /// The nodes, by id.
    nodes: Vec<(String, String)>,
}

/// The state of the policy group editor dialog.
struct PolicyEditorState {
    /// The group being edited; a new group has an empty name.
    id: String,
    name: Entity<InputState>,
    /// The strategy of the proxy group the core builds.
    kind: GroupKind,
    /// The health check URL of the proxy group.
    url: Entity<InputState>,
    /// The health check interval in seconds.
    interval: Entity<InputState>,
    /// The delay a node must beat before the group switches.
    tolerance: Entity<InputState>,
    /// Whether the health check waits until the group is used.
    lazy: bool,
    /// How a load balancing group spreads the traffic.
    strategy: LoadBalanceStrategy,
    /// The picked members, in the order the user arranged them.
    members: Vec<PolicyMember>,
    /// The candidates that are ticked for the batch add ✓.
    selected: Vec<PolicyMember>,
    /// Where the picker looks for the next member.
    source: MemberSource,
    /// The address of the icon of the group, if it has one.
    icon: Option<String>,
    /// The text the candidate list is filtered by.
    search: Entity<InputState>,
    /// The groups and the nodes the picker offers.
    candidates: Candidates,
    /// Why the group could not be saved.
    error: Option<String>,
    /// Whether the core is checking the group.
    checking: bool,
}

impl PolicyEditorState {
    /// The group the dialog describes.
    fn group(&self, cx: &gpui_kit::App) -> PolicyGroup {
        let number = |input: &Entity<InputState>, fallback: u64| {
            input
                .read(cx)
                .value()
                .trim()
                .parse::<u64>()
                .unwrap_or(fallback)
        };
        PolicyGroup {
            id: self.id.clone(),
            name: self.name.read(cx).value().to_string(),
            kind: self.kind,
            params: GroupParams {
                url: self.url.read(cx).value().trim().to_string(),
                interval: number(&self.interval, 300),
                tolerance: number(&self.tolerance, 50),
                lazy: self.lazy,
                strategy: self.strategy,
            },
            members: self.members.clone(),
            enabled: true,
            position: 0,
            icon: self.icon.clone(),
        }
    }

    /// Whether the member is already picked.
    fn has_member(&self, member: &PolicyMember) -> bool {
        self.members.iter().any(|picked| picked == member)
    }

    /// The name of a member, as the user knows it.
    ///
    /// A member that is gone keeps its id, so it is still recognisable.
    fn member_label(&self, member: &PolicyMember) -> String {
        // The built-in groups are members of every group ✓, and they are not
        // among the exit groups ✓, so they are named here ✓.
        if let PolicyMember::Group { id } = member {
            if let Some(name) = policy_groups::builtin_member_name(id) {
                return format!("{name} · 内置分组");
            }
        }
        let name = match member {
            PolicyMember::Group { id } => self
                .candidates
                .groups
                .iter()
                .find(|(group_id, _)| group_id == id)
                .map(|(_, name)| name.clone()),
            PolicyMember::Node { id } => self
                .candidates
                .nodes
                .iter()
                .find(|(node_id, _)| node_id == id)
                .map(|(_, name)| name.clone()),
        };
        match (member, name) {
            (PolicyMember::Group { .. }, Some(name)) => format!("出口分组 · {name}"),
            (PolicyMember::Node { .. }, Some(name)) => format!("节点 · {name}"),
            (_, None) => format!("已删除的成员 · {}", member.reference()),
        }
    }
}

/// Opens the policy group editor. `group` is `None` for a new group.
fn open_group_dialog(window: &mut Window, cx: &mut gpui_kit::App, group: Option<PolicyGroup>) {
    // A new group has no id of its own yet, so the dialog knows it is new.
    let is_new = group.is_none();
    let target = group.unwrap_or_else(|| PolicyGroup::new(String::new()));
    let key = SharedString::from(format!("policy-group-editor-{}", target.id));
    let id = target.id.clone();
    let name = target.name.clone();
    let kind = target.kind;
    let params = target.params.clone();
    // Every policy group holds the built-in group first ✓.
    let members = policy_groups::with_default_member(target.members.clone());
    let icon = target.icon.clone();

    // The picker offers the node groups and the nodes that exist right now.
    let candidates = read_candidates(window, cx);

    window.open_dialog(cx, move |dialog, window, cx| {
        let state = window.use_keyed_state(key.clone(), cx, |window, cx| {
            let name = name.clone();
            let url = params.url.clone();
            let interval = params.interval.to_string();
            let tolerance = params.tolerance.to_string();
            PolicyEditorState {
                id: id.clone(),
                name: cx.new(|cx| InputState::new(window, cx).default_value(name)),
                kind,
                url: cx.new(|cx| InputState::new(window, cx).default_value(url)),
                interval: cx.new(|cx| InputState::new(window, cx).default_value(interval)),
                tolerance: cx.new(|cx| InputState::new(window, cx).default_value(tolerance)),
                lazy: params.lazy,
                strategy: params.strategy,
                members: members.clone(),
                selected: Vec::new(),
                source: MemberSource::Group,
                search: cx.new(|cx| InputState::new(window, cx).default_value("")),
                candidates: candidates.clone(),
                icon: icon.clone(),
                error: None,
                checking: false,
            }
        });

        let error = state.read(cx).error.clone();
        // The state for the close button of the alert ✓, so the alert can be
        // closed without taking the state of the dialog away ✓.
        let close_state = state.clone();
        let name_input = state.read(cx).name.clone();
        let kind_button = kind_picker(&state, cx);
        let kind = state.read(cx).kind;
        let icon_button = icon_button(&state, cx);
        let strategy_button = strategy_picker(&state, cx);
        let url_input = state.read(cx).url.clone();
        let interval_input = state.read(cx).interval.clone();
        let tolerance_input = state.read(cx).tolerance.clone();
        let lazy = state.read(cx).lazy;
        let source_button = source_picker(&state, cx);
        let search_input = state.read(cx).search.clone();
        let picked = picked_members(&state, cx);
        let selected_count = state.read(cx).selected.len();
        let candidates = candidate_rows(&state, cx);

        dialog
            .title(if is_new {
                "新建策略"
            } else {
                "编辑策略"
            })
            .w(px(720.0))
            .centered()
            .entrance(DialogEntrance::Fade)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    // The dialog is taller than the window on a small screen ✓,
                    // so the members can be reached by scrolling ✓.
                    .max_h(px(560.))
                    .overflow_y_scrollbar()
                    .child(
                        Form::new()
                            .label_layout(Axis::Horizontal)
                            .label_width(px(96.0))
                            .children([
                                field()
                                    .label("策略名称")
                                    .child(Input::new(&name_input).aria_label("策略名称")),
                                field().label("策略组类型").child(kind_button),
                                field().label("图标").child(icon_button),
                            ]),
                    )
                    .when(kind.needs_url(), |this| {
                        this.child(
                            Form::new()
                                .label_layout(Axis::Horizontal)
                                .label_width(px(96.0))
                                .children([
                                    field()
                                        .label("测速地址")
                                        .child(Input::new(&url_input).aria_label("测速地址")),
                                    field().label("测速间隔").child(
                                        Input::new(&interval_input).aria_label("测速间隔（秒）"),
                                    ),
                                    field().label("切换容差").child(
                                        Input::new(&tolerance_input).aria_label("切换容差（毫秒）"),
                                    ),
                                    field().label("懒惰模式").child(
                                        Switch::new(SharedString::from("policy-group-lazy"))
                                            .accessibility_label("懒惰模式")
                                            .checked(lazy)
                                            .on_click({
                                                let state = state.clone();
                                                move |checked, _, cx| {
                                                    state.update(cx, |state, _| {
                                                        state.lazy = *checked;
                                                    });
                                                }
                                            }),
                                    ),
                                ]),
                        )
                    })
                    .when(kind == GroupKind::LoadBalance, |this| {
                        this.child(
                            Form::new()
                                .label_layout(Axis::Horizontal)
                                .label_width(px(96.0))
                                .children([field().label("负载策略").child(strategy_button)]),
                        )
                    })
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(div().text_sm().font_semibold().child("已选成员"))
                            .children(picked)
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child("每个策略都自带 DIRECT 和 REJECT，无需手动添加。"),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(div().text_sm().font_semibold().child("添加成员"))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(source_button)
                                    .flex_1()
                                    .min_w_0()
                                    .child(
                                        Input::new(&search_input).aria_label("搜索要添加的成员"),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(format!("已勾选 {selected_count} 个")),
                                    )
                                    .child(
                                        Button::new("policy-group-add-selected")
                                            .small()
                                            .label(format!("添加所选（{selected_count}）"))
                                            .disabled(selected_count == 0)
                                            .on_click({
                                                let state = state.clone();
                                                move |_, _, cx| {
                                                    state.update(cx, |state, _| {
                                                        let selected = state.selected.clone();
                                                        state.members = policy_groups::add_members(
                                                            &state.members,
                                                            &selected,
                                                        );
                                                        state.selected.clear();
                                                    });
                                                }
                                            }),
                                    ),
                            )
                            .children(candidates),
                    )
                    .children(error.map(|error| {
                        Alert::error(SharedString::from("policy-group-editor-error"), error)
                            .banner()
                            .on_close(move |_, _, cx| {
                                close_state.update(cx, |state, _| state.error = None);
                            })
                    })),
            )
            .footer(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("policy-group-editor-cancel")
                            .label("取消")
                            .on_click(|_, window, cx| {
                                window.defer(cx, |window, cx| window.close_dialog(cx));
                            }),
                    )
                    .child(
                        Button::new("policy-group-editor-save")
                            .primary()
                            .label(if state.read(cx).checking {
                                "校验中…"
                            } else {
                                "保存"
                            })
                            .disabled(state.read(cx).checking)
                            .on_click({
                                let state = state.clone();
                                move |_, window, cx| {
                                    let group = state.read(cx).group(cx);
                                    match policy_groups::validate(&group) {
                                        Ok(()) => {
                                            let state = state.clone();
                                            // The core checks the change before it
                                            // is written, so the dialog waits.
                                            state.update(cx, |state, _| {
                                                state.checking = true;
                                                state.error = None;
                                            });
                                            // The dialog is closed when the check
                                            // passed, so the window is needed
                                            // after the check is done.
                                            let handle = window.window_handle();
                                            if let Some(app) = app_entity(window, cx) {
                                                app.update(cx, |app, cx| {
                                                    app.save_policy_group(
                                                        group,
                                                        move |cx, result| match result {
                                                            RuntimeCheck::Saved => {
                                                                let _ = handle.update(
                                                                    cx,
                                                                    |_, window, cx| {
                                                                        window.close_dialog(cx)
                                                                    },
                                                                );
                                                            }
                                                            RuntimeCheck::Refused(reason) => {
                                                                state.update(cx, |state, _| {
                                                                    state.checking = false;
                                                                    state.error = Some(reason);
                                                                });
                                                            }
                                                        },
                                                        cx,
                                                    )
                                                });
                                            }
                                        }
                                        Err(reason) => {
                                            state.update(cx, |state, _| {
                                                state.error = Some(reason);
                                            });
                                        }
                                    }
                                }
                            }),
                    ),
            )
    });
}

/// The exit groups and the nodes the picker offers.
///
/// The built-in group 漏网之鱼 is offered as well: it is an exit group that holds
/// every node, so a policy group can pick it as its way out.
fn read_candidates(window: &mut Window, cx: &mut gpui_kit::App) -> Candidates {
    let Some(app) = app_entity(window, cx) else {
        return Candidates::default();
    };
    let app = app.read(cx);
    let mut groups: Vec<(String, String)> = app
        .node_groups
        .groups
        .iter()
        .map(|group| (group.id.clone(), group.name.clone()))
        .collect();
    groups.push((FALLBACK_EXIT_ID.to_string(), FALLBACK_EXIT_NAME.to_string()));
    // The built-in group is in every policy group ✓, so it is not offered as
    // a member ✓.
    groups.retain(|(id, _)| id != policy_groups::DEFAULT_GROUP_ID);
    Candidates {
        groups,
        nodes: app
            .nodes
            .iter()
            .map(|node| (node.id.clone(), node.runtime_name.clone()))
            .collect(),
    }
}

/// The picker for the strategy of the proxy group.
fn kind_picker(state: &Entity<PolicyEditorState>, cx: &mut gpui_kit::App) -> impl IntoElement {
    let current = state.read(cx).kind;
    Button::new("policy-group-kind")
        .label(current.label())
        .dropdown_caret(true)
        .dropdown_menu({
            let state = state.clone();
            move |mut menu, _, _| {
                for kind in GroupKind::ALL {
                    let checked = kind == current;
                    let state = state.clone();
                    menu = menu.item(PopupMenuItem::new(kind.label()).checked(checked).on_click(
                        move |_, _, cx| {
                            state.update(cx, |state, _| state.kind = kind);
                        },
                    ));
                }
                menu
            }
        })
}

/// The field that shows the icon of the group and opens the icon picker.
fn icon_button(state: &Entity<PolicyEditorState>, cx: &mut gpui_kit::App) -> impl IntoElement {
    let icon = state.read(cx).icon.clone();
    icon_field(SharedString::from("policy-group-icon"), icon, cx, {
        let target = state.clone();
        move |picked, cx| {
            target.update(cx, |state, cx| {
                state.icon = picked;
                cx.notify();
            });
        }
    })
}

/// The picker for the load balancing strategy.
fn strategy_picker(state: &Entity<PolicyEditorState>, cx: &mut gpui_kit::App) -> impl IntoElement {
    let current = state.read(cx).strategy;
    Button::new("policy-group-strategy")
        .label(current.label())
        .dropdown_caret(true)
        .dropdown_menu({
            let state = state.clone();
            move |mut menu, _, _| {
                for strategy in LoadBalanceStrategy::ALL {
                    let checked = strategy == current;
                    let state = state.clone();
                    menu = menu.item(
                        PopupMenuItem::new(strategy.label())
                            .checked(checked)
                            .on_click(move |_, _, cx| {
                                state.update(cx, |state, _| state.strategy = strategy);
                            }),
                    );
                }
                menu
            }
        })
}

/// The picker for where the next member comes from.
fn source_picker(state: &Entity<PolicyEditorState>, cx: &mut gpui_kit::App) -> impl IntoElement {
    let current = state.read(cx).source;
    Button::new("policy-group-source")
        .label(current.label())
        .dropdown_caret(true)
        .dropdown_menu({
            let state = state.clone();
            move |mut menu, _, _| {
                for source in [MemberSource::Group, MemberSource::Node] {
                    let checked = source == current;
                    let state = state.clone();
                    menu = menu.item(
                        PopupMenuItem::new(source.label())
                            .checked(checked)
                            .on_click(move |_, _, cx| {
                                state.update(cx, |state, _| state.source = source);
                            }),
                    );
                }
                menu
            }
        })
}

/// The rows of the picked members, each with a button that removes it.
fn picked_members(state: &Entity<PolicyEditorState>, cx: &mut gpui_kit::App) -> Vec<AnyElement> {
    let members = state.read(cx).members.clone();
    if members.is_empty() {
        return vec![div()
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child("还没有选择成员")
            .into_any_element()];
    }
    members
        .iter()
        .enumerate()
        .map(|(index, member)| {
            let label_member = member.clone();
            // The built-in group is in every policy group ✓, so it cannot be
            // removed ✓.
            let remove = if index == 0 {
                None
            } else {
                let state = state.clone();
                Some(
                    Button::new(SharedString::from(format!("policy-group-remove-{index}")))
                        .ghost()
                        .small()
                        .label("移除")
                        .on_click(move |_, _, cx| {
                            state.update(cx, |state, _| {
                                state.members.retain(|picked| picked != &label_member);
                            });
                        }),
                )
            };
            let label = state.read(cx).member_label(member);
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .px_3()
                .py_2()
                .rounded(cx.theme().radius)
                .border_1()
                .border_color(cx.theme().border)
                .child(div().text_sm().truncate().child(label))
                .when_some(remove, |this, remove| this.child(remove))
                .into_any_element()
        })
        .collect()
}

/// The rows of the candidates that can be added, filtered by the search text.
fn candidate_rows(state: &Entity<PolicyEditorState>, cx: &mut gpui_kit::App) -> Vec<AnyElement> {
    let source = state.read(cx).source;
    let search = state.read(cx).search.clone();
    let query = search.read(cx).value().to_lowercase();
    let picked = state.read(cx).members.clone();

    let list: Vec<(String, String)> = match source {
        MemberSource::Group => state.read(cx).candidates.groups.clone(),
        MemberSource::Node => state.read(cx).candidates.nodes.clone(),
    };
    let filtered: Vec<(String, String)> = list
        .into_iter()
        .filter(|(_, name)| query.is_empty() || name.to_lowercase().contains(&query))
        .take(SHOWN_CANDIDATES)
        .collect();
    if filtered.is_empty() {
        return vec![div()
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child("没有可添加的成员")
            .into_any_element()];
    }
    filtered
        .into_iter()
        .enumerate()
        .map(|(index, (id, name))| {
            let member = match source {
                MemberSource::Group => PolicyMember::Group { id: id.clone() },
                MemberSource::Node => PolicyMember::Node { id: id.clone() },
            };
            let already = picked.contains(&member);
            let ticked = state.read(cx).selected.contains(&member);
            let tick = {
                let state = state.clone();
                let member = member.clone();
                Checkbox::new(SharedString::from(format!("policy-group-pick-{index}")))
                    .checked(ticked)
                    .disabled(already)
                    .accessibility_label(format!("选中 {name}"))
                    .on_click(move |_, _, cx| {
                        state.update(cx, |state, _| {
                            if let Some(place) =
                                state.selected.iter().position(|picked| *picked == member)
                            {
                                state.selected.remove(place);
                            } else {
                                state.selected.push(member.clone());
                            }
                        });
                    })
            };
            let add = {
                let state = state.clone();
                Button::new(SharedString::from(format!("policy-group-add-{index}")))
                    .ghost()
                    .small()
                    .label(if already { "已添加" } else { "添加" })
                    .disabled(already)
                    .on_click(move |_, _, cx| {
                        state.update(cx, |state, _| {
                            if !state.has_member(&member) {
                                state.members.push(member.clone());
                            }
                        });
                    })
            };
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .px_3()
                .py_1()
                .rounded(cx.theme().radius)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .min_w_0()
                        .flex_1()
                        .child(tick)
                        .child(div().text_sm().truncate().child(name)),
                )
                .child(add)
                .into_any_element()
        })
        .collect()
}
