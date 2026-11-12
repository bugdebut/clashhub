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
pub fn proxy_card(scope: &str, key: &str, card: ProxyCard, cx: &mut Context<App>) -> AnyElement {
    let full_name = card.name.clone();
    let title = div()
        .min_w_0()
        .font_semibold()
        .truncate()
        .child(full_name.clone());

    let title = HoverCard::new(SharedString::from(format!("{scope}-node-name-{key}")))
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
        .map(|delay| delay_element(scope, key, delay, cx));
    let subtitle = card.subtitle.clone();
    let tags = card.tags;

    div()
        .id(SharedString::from(format!("{scope}-node-card-{key}")))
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
        .border_color(cx.theme().border)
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
        .into_any_element()
}

/// The card of one node: its name, its protocol, what it can carry and its delay.
pub fn node_card(
    scope: &str,
    key: &str,
    node: &NodeEntry,
    caps: NodeCaps,
    latency: &Latency,
    testing: bool,
    cx: &mut Context<App>,
) -> AnyElement {
    let mut tags = vec![Tag::secondary().outline().child(protocol_label(&node.kind))];
    if caps.udp {
        tags.push(Tag::secondary().outline().child("UDP"));
    }
    if caps.xudp {
        tags.push(Tag::secondary().outline().child("XUDP"));
    }
    proxy_card(
        scope,
        key,
        ProxyCard {
            name: node.runtime_name.clone(),
            icon: None,
            subtitle: Some(node.subscription.clone()),
            tags,
            delay: Some(Delay {
                latency: latency.clone(),
                node: node.runtime_name.clone(),
                provider: node.subscription.clone(),
                testing,
            }),
        },
        cx,
    )
}

/// The card of one exit group: its name, the node it has picked and its type.
///
/// The delay belongs to the node the group has picked, so clicking it tests
/// that node.
pub fn group_card(
    scope: &str,
    key: &str,
    name: &str,
    icon: Option<&str>,
    kind_label: &str,
    picked: Option<&Delay>,
    cx: &mut Context<App>,
) -> AnyElement {
    proxy_card(
        scope,
        key,
        ProxyCard {
            name: name.to_string(),
            icon: icon.map(str::to_string),
            subtitle: picked.map(|picked| picked.node.clone()),
            tags: vec![Tag::primary().outline().child(kind_label.to_string())],
            delay: picked.cloned(),
        },
        cx,
    )
}

/// The card of one of the core's own entries, `DIRECT` or `REJECT`.
///
/// The core's entries are not nodes: they have no subscription, no protocol
/// and no delay, so the card shows only their name and their type.
pub fn builtin_card(
    scope: &str,
    key: &str,
    name: &str,
    kind_label: &str,
    cx: &mut Context<App>,
) -> AnyElement {
    proxy_card(
        scope,
        key,
        ProxyCard {
            name: name.to_string(),
            icon: None,
            subtitle: None,
            tags: vec![Tag::secondary().outline().child(kind_label.to_string())],
            delay: None,
        },
        cx,
    )
}

/// The delay of the card, as coloured text.
///
/// Clicking it tests the node it belongs to again: the core is asked for the
/// delay of that one node, not of the whole subscription. While the test runs
/// a small spinner says so. Hovering shows which core answered, or why the
/// test failed.
fn delay_element(scope: &str, key: &str, delay: &Delay, cx: &mut Context<App>) -> AnyElement {
    let element = if delay.testing {
        // The spinner takes the place of the delay, so the card does not
        // change size while the node is being tested.
        div()
            .id(SharedString::from(format!("{scope}-node-speed-{key}")))
            .flex()
            .items_center()
            .justify_end()
            .w(px(64.))
            .child(Spinner::new().with_size(Size::Small))
    } else {
        let (text, color) = delay_text(&delay.latency, cx);
        div()
            .id(SharedString::from(format!("{scope}-node-speed-{key}")))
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
    let Some(detail) = latency_detail(&delay.latency) else {
        return clickable.into_any_element();
    };
    HoverCard::new(SharedString::from(format!("{scope}-node-latency-{key}")))
        .trigger(clickable)
        .content(move |_, _, cx| {
            div()
                .p_2()
                .max_w(px(360.0))
                .text_sm()
                .text_color(cx.theme().foreground)
                .child(detail.clone())
        })
        .into_any_element()
}

/// The delay as text and the colour it is shown in.
fn delay_text(latency: &Latency, cx: &mut Context<App>) -> (String, Hsla) {
    match latency {
        Latency::Measured { rtt, .. } => {
            let text = format!("{} ms", rtt.as_millis());
            let color = match band(*rtt) {
                Band::Fast => cx.theme().success,
                Band::Medium => cx.theme().warning,
                Band::Slow => cx.theme().danger,
            };
            (text, color)
        }
        Latency::Failed(_) => ("error".to_string(), cx.theme().danger),
        Latency::Pending => ("未测试".to_string(), cx.theme().muted_foreground),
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

/// The text shown on hover: which core answered, or why the test failed.
fn latency_detail(latency: &Latency) -> Option<String> {
    match latency {
        Latency::Measured { via, .. } => Some(via.clone()),
        Latency::Failed(reason) => Some(reason.clone()),
        Latency::Pending => None,
    }
}
