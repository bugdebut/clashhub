//! The card that shows one proxy.
//!
//! The node page, the policy groups and the exit groups all show their
//! members as cards, so the card lives here and is used by all of them. The
//! layout follows the one the proxy clients use: the name on the first line
//! with the delay on the right, and the details of the card on the second
//! line.
//!
//! A proxy does not always have all of them: a node has a protocol and a
//! delay, an exit group has a type and the node it has picked, and the core's
//! own entries (`DIRECT`, `REJECT`) have only their name. What a proxy does
//! not have is left out.

use gpui_kit::base::StyledExt as _;
use gpui_kit::component::hover_card::HoverCard;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, Size};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::App;
use crate::features::node_latency::{band, Band, Latency};
use crate::features::subscription_manager::nodes::{protocol_label, NodeCaps, NodeEntry};
use crate::pages::components::icon_picker::{group_icon_sized, GROUP_ICON_SIZE};
use crate::pages::settings::app_entity;

/// The delay of a proxy, with the node it belongs to.
///
/// The delay belongs to a node: clicking it runs the speed test for that
/// node, so the card needs to know which node it is.
#[derive(Clone)]
pub struct Delay {
    /// The measured delay.
    pub latency: Latency,
    /// The name of the node the delay belongs to, as the core knows it.
    pub node: String,
    /// The subscription the node belongs to; the core addresses it by it.
    pub provider: String,
    /// Whether the node is being tested right now.
    pub testing: bool,
}

/// What happens when a card is clicked.
///
/// `None` means the card is only there to look at ✓.
pub type ClickAction = Option<Box<dyn Fn(&mut Window, &mut gpui_kit::App)>>;

/// What a card does when it is clicked ✓ and whether it is the one the group
/// points at ✓.
pub struct CardActions {
    /// What happens when the card is clicked ✓.
    pub on_click: ClickAction,
    /// Whether the card is the one the group has picked ✓.
    pub active: bool,
}

/// The identity of a card: the prefix of its element ids and the key that
/// tells it apart from the other cards.
#[derive(Clone, Debug)]
pub struct CardId {
    /// The prefix of the element ids ✓.
    pub scope: String,
    /// The key that tells the card apart from the others ✓.
    pub key: String,
}

impl CardId {
    /// The identity of a card ✓.
    pub fn new(scope: impl Into<String>, key: impl Into<String>) -> Self {
        Self {
            scope: scope.into(),
            key: key.into(),
        }
    }
}

/// What the program knows about a node: what it can do, the delay that was
/// measured and whether it is being tested right now.
pub struct NodeState<'a> {
    /// What the node can do (UDP ✓, XUDP ✓).
    pub caps: NodeCaps,
    /// The delay that was measured ✓.
    pub latency: &'a Latency,
    /// Whether the node is being tested right now ✓.
    pub testing: bool,
    /// Whether the group points at this node right now ✓.
    pub active: bool,
}

/// The card of one proxy.
pub struct ProxyCard {
    /// The name of the proxy.
    pub name: String,
    /// The icon of the proxy, when it has one.
    pub icon: Option<String>,
    /// The line under the name: the subscription of a node, the node a group
    /// has picked.
    pub subtitle: Option<String>,
    /// The tags on the line under the name.
    pub tags: Vec<Tag>,
    /// The delay of the proxy, when it has one.
    pub delay: Option<Delay>,
    /// What happens when the card is clicked ✓.
    pub on_click: ClickAction,
    /// Whether the card is the one the group has picked ✓.
    ///
    /// The core says which member every group points at ✓, so the member it
    /// uses is told apart from the others ✓.
    pub active: bool,
}

/// The card of one proxy.
///
/// Clicking the delay runs the speed test for the node it belongs to. While the
/// test runs the delay reads "测试中…". Hovering the name shows the full name,
/// hovering the delay shows which core answered, or why the test failed.
///
/// The key tells the card apart from the other cards. It has to stay the same
/// for the same card: a key that follows the place of the card would move the
/// hover of the card to another card whenever the order changes.
pub fn proxy_card(id: &CardId, card: ProxyCard, cx: &mut Context<App>) -> AnyElement {
    let full_name = card.name.clone();
    let title = div()
        .min_w_0()
        .font_semibold()
        .truncate()
        .child(full_name.clone());

    let title = HoverCard::new(SharedString::from(format!(
        "{}-node-name-{}",
        id.scope, id.key
    )))
    .trigger(title)
    .trigger_style(StyleRefinement::default().min_w_0().w_full())
    .content(move |_, _, cx| {
        div()
            .p_2()
            .max_w(px(360.0))
            .text_sm()
            .child(full_name.clone())
            .text_color(cx.theme().foreground)
    });

    let icon = group_icon_sized(card.icon.as_deref(), GROUP_ICON_SIZE, cx);
    let delay = card
        .delay
        .as_ref()
        .map(|delay| delay_element(id, delay, cx));
    let subtitle = card.subtitle.clone();
    let tags = card.tags;
    let on_click = card.on_click;
    let active = card.active;

    div()
        .id(SharedString::from(format!(
            "{}-node-card-{}",
            id.scope, id.key
        )))
        .flex()
        .flex_col()
        .gap_2()
        .p_4()
        .min_w_0()
        // The card fills the box it is in, so that it is as big as the place
        // the grid gives it.
        .flex_grow_1()
        .rounded(cx.theme().radius)
        .border_1()
        // The member the group uses is told apart ✓.
        .border_color(if active {
            cx.theme().primary
        } else {
            cx.theme().border
        })
        .bg(cx.theme().background)
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .min_w_0()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .min_w_0()
                        .flex_1()
                        .children(icon)
                        .child(title),
                )
                .children(delay),
        )
        .when(subtitle.is_some() || !tags.is_empty(), |this| {
            this.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .flex_wrap()
                    .min_w_0()
                    .children(subtitle.map(|subtitle| {
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .truncate()
                            .child(subtitle)
                            .into_any_element()
                    }))
                    .children(tags),
            )
        })
        // A card that can be clicked says so ✓.
        .when_some(on_click, |this, on_click| {
            this.cursor_pointer()
                .on_click(move |_, window, cx| on_click(window, cx))
        })
        .into_any_element()
}

/// The card of one node: its name, its protocol, what it can carry and its delay.
pub fn node_card(
    id: &CardId,
    node: &NodeEntry,
    state: NodeState<'_>,
    on_click: ClickAction,
    cx: &mut Context<App>,
) -> AnyElement {
    let mut tags = vec![Tag::secondary().outline().child(protocol_label(&node.kind))];
    if state.caps.udp {
        tags.push(Tag::secondary().outline().child("UDP"));
    }
    if state.caps.xudp {
        tags.push(Tag::secondary().outline().child("XUDP"));
    }
    proxy_card(
        id,
        ProxyCard {
            name: node.runtime_name.clone(),
            icon: None,
            subtitle: Some(node.subscription.clone()),
            tags,
            delay: Some(Delay {
                latency: state.latency.clone(),
                node: node.runtime_name.clone(),
                provider: node.subscription.clone(),
                testing: state.testing,
            }),
            on_click,
            active: state.active,
        },
        cx,
    )
}

/// The card of one exit group: its name, the node it has picked and its type.
///
/// The delay belongs to the node the group has picked, so clicking it tests
/// that node.
pub fn group_card(
    id: &CardId,
    name: &str,
    icon: Option<&str>,
    kind_label: &str,
    picked: Option<&Delay>,
    actions: CardActions,
    cx: &mut Context<App>,
) -> AnyElement {
    proxy_card(
        id,
        ProxyCard {
            name: name.to_string(),
            icon: icon.map(str::to_string),
            subtitle: picked.map(|picked| picked.node.clone()),
            tags: vec![Tag::primary().outline().child(kind_label.to_string())],
            delay: picked.cloned(),
            on_click: actions.on_click,
            active: actions.active,
        },
        cx,
    )
}

/// The card of one of the core's own entries, `DIRECT` or `REJECT`.
///
/// The core's entries are not nodes: they have no subscription, no protocol
/// and no delay, so the card shows only their name and their type. A group
/// that picks by hand can point at them ✓, so the card can be clicked ✓.
pub fn builtin_card(
    id: &CardId,
    name: &str,
    kind_label: &str,
    actions: CardActions,
    cx: &mut Context<App>,
) -> AnyElement {
    proxy_card(
        id,
        ProxyCard {
            name: name.to_string(),
            icon: None,
            subtitle: None,
            tags: vec![Tag::secondary().outline().child(kind_label.to_string())],
            delay: None,
            on_click: actions.on_click,
            active: actions.active,
        },
        cx,
    )
}

/// The delay of the card, as coloured text.
///
/// Clicking it tests the node it belongs to again: the core is asked for the
/// delay of that one node, not of the whole subscription. While the test runs
/// a small spinner says so. There is no tip on hover: the number says it all.
fn delay_element(id: &CardId, delay: &Delay, cx: &mut Context<App>) -> AnyElement {
    let element = if delay.testing {
        // The spinner takes the place of the delay, so the card does not
        // change size while the node is being tested.
        div()
            .id(SharedString::from(format!(
                "{}-node-speed-{}",
                id.scope, id.key
            )))
            .flex()
            .items_center()
            .justify_end()
            .w(px(64.))
            .child(Spinner::new().with_size(Size::Small))
    } else {
        let (text, color) = delay_text(&delay.latency, cx.theme());
        div()
            .id(SharedString::from(format!(
                "{}-node-speed-{}",
                id.scope, id.key
            )))
            .text_sm()
            .font_semibold()
            .text_color(color)
            .child(text)
    };
    let provider = delay.provider.clone();
    let node = delay.node.clone();
    let clickable = element.cursor_pointer().on_click(move |_, window, cx| {
        if let Some(app) = app_entity(window, cx) {
            let provider = provider.clone();
            let node = node.clone();
            app.update(cx, |app, cx| {
                app.measure_node_speed(provider, node, cx);
            });
        }
    });
    clickable.into_any_element()
}

/// The delay as text and the colour it is shown in.
///
/// The node page shows the delay in a card ✓ and the table of the nodes shows
/// it in a cell ✓, so both use this ✓.
pub fn delay_text(latency: &Latency, theme: &gpui_kit::component::Theme) -> (String, Hsla) {
    match latency {
        Latency::Measured { rtt, .. } => {
            let text = format!("{} ms", rtt.as_millis());
            let color = match band(*rtt) {
                Band::Fast => theme.success,
                Band::Medium => theme.warning,
                Band::Slow => theme.danger,
            };
            (text, color)
        }
        Latency::Failed(_) => ("error".to_string(), theme.danger),
        Latency::Pending => ("未测试".to_string(), theme.muted_foreground),
    }
}

/// A tag in the soft style: the status colour as text on a faint tint of it.
///
/// The background is translucent, so it mixes with whatever is behind the tag
/// and the saturated text stays readable in both themes.
pub fn soft_tag(color: Hsla) -> Tag {
    Tag::custom(color.opacity(0.16), color, color.opacity(0.36))
}

/// How many node cards fit in a row.
///
/// The same breakpoints as the subscription cards.
pub fn card_columns(window: &Window) -> u16 {
    let width = window.viewport_size().width;
    if width >= px(1180.0) {
        3
    } else if width >= px(820.0) {
        2
    } else {
        1
    }
}
