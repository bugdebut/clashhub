//! The picker of a network interface for the settings of the core.
//!
//! The core goes out through one of the interfaces of the computer, so the
//! settings of the core let the user pick one. The interfaces the core cannot
//! go out through (the ones without an IPv4 address and the loopback) are not
//! offered; the list can be searched by the name of an interface or by its
//! address.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::combobox::{Combobox, ComboboxEvent, ComboboxState};
use gpui_kit::component::searchable_list::{SearchableListItem, SearchableVec};
use gpui_kit::component::{ActiveTheme as _, Icon};
use gpui_kit::*;

use crate::features::mihomo_config::MihomoSettings;
use crate::features::network_interfaces::{NetworkInterface, NetworkInterfaces};

/// The choice that lets the core pick the interface itself.
pub const AUTO: &str = "自动选择";

/// One network interface in the picker.
#[derive(Clone, Debug, PartialEq, Eq)]
struct InterfaceOption {
    /// The name of the interface, as the system calls it (`en1`).
    name: String,
    /// The addresses of the interface, as they are shown next to the name.
    addresses: Vec<String>,
    /// Whether the core can go out through the interface.
    ///
    /// An interface without an IPv4 address answers every node with 503, and
    /// the loopback never leaves the computer.
    usable: bool,
}

impl SearchableListItem for InterfaceOption {
    type Value = String;

    fn title(&self) -> SharedString {
        SharedString::from(self.name.clone())
    }

    fn value(&self) -> &Self::Value {
        &self.name
    }

    /// Whether the interface is found by the name of it or by its address.
    fn matches(&self, query: &str) -> bool {
        let query = query.trim().to_lowercase();
        query.is_empty()
            || self.name.to_lowercase().contains(&query)
            || self
                .addresses
                .iter()
                .any(|address| address.to_lowercase().contains(&query))
    }

    /// The row of the interface: the name on the left, the address on the right.
    fn render(&self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        div()
            .flex()
            .w_full()
            .items_center()
            .justify_between()
            .gap_3()
            .child(div().text_sm().child(self.name.clone()))
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.addresses.join("、")),
            )
    }
}

/// The state of the picker.
struct InterfacePickerState {
    /// The picker itself.
    combobox: Entity<ComboboxState<SearchableVec<InterfaceOption>>>,
    /// The interfaces the picker holds, so a change of them is noticed.
    options: Vec<InterfaceOption>,
    _subscription: Subscription,
}

/// The field that picks a network interface of the computer.
///
/// The dropdown holds the interfaces the core can go out through; the list can
/// be searched by the name of an interface or by its address, and the
/// interfaces of the computer can be read again (the user plugged in a cable, a
/// VPN came up).
pub fn interface_field(
    path: String,
    list: bool,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let value = if list {
        MihomoSettings::list_value(cx, &path)
    } else {
        MihomoSettings::text_value(cx, &path)
    };
    let chosen: Vec<String> = value
        .lines()
        .map(|line| line.trim().to_string())
        .filter(|line| !line.is_empty())
        .collect();
    let interfaces = cx.global::<NetworkInterfaces>().items.clone();
    let options = interface_options(&interfaces, &chosen);
    let initial = options.clone();
    let state = window.use_keyed_state(
        SharedString::from(format!("mihomo-interface-{path}")),
        cx,
        {
            let path = path.clone();
            move |window, cx| {
                let items = SearchableVec::new(initial.clone());
                let combobox = cx.new(|cx| {
                    ComboboxState::new(items, vec![], window, cx)
                        .searchable(true)
                        .multiple(list)
                });
                // Every change of the picker is written to the settings of the
                // core: one interface for the outgoing one, several for the
                // lists of the TUN.
                let subscription = cx.subscribe(
                    &combobox,
                    move |_state: &mut InterfacePickerState,
                          _,
                          event: &ComboboxEvent<SearchableVec<InterfaceOption>>,
                          cx: &mut Context<InterfacePickerState>| {
                        let ComboboxEvent::Change(values) = event else {
                            return;
                        };
                        if list {
                            MihomoSettings::set_list(cx, &path, values.join("\n"));
                        } else {
                            MihomoSettings::set_text(
                                cx,
                                &path,
                                values.first().cloned().unwrap_or_default(),
                            );
                        }
                    },
                );
                InterfacePickerState {
                    combobox,
                    options: initial.clone(),
                    _subscription: subscription,
                }
            }
        },
    );
    // The interfaces of the computer were read again, so the list of the
    // picker is a new one.
    if state.read(cx).options != options {
        let combobox = state.read(cx).combobox.clone();
        let items = SearchableVec::new(options.clone());
        combobox.update(cx, |combobox, cx| {
            combobox.set_items(items, window, cx);
        });
        let options = options.clone();
        state.update(cx, |state, _cx| state.options = options);
    }
    // The settings of the core are the truth: the picker shows what they say,
    // also when the value was changed somewhere else (the page was reset).
    let known: Vec<String> = chosen
        .iter()
        .filter(|name| options.iter().any(|option| &option.name == *name))
        .cloned()
        .collect();
    let selected = state.read(cx).combobox.read(cx).selected_values();
    if !same_interfaces(&selected, &known) {
        let combobox = state.read(cx).combobox.clone();
        combobox.update(cx, |combobox, cx| {
            combobox.set_selected_values(&known, window, cx);
        });
    }
    // The interfaces of the computer are read again.
    div()
        .flex()
        .items_center()
        .gap_2()
        .child(
            Combobox::new(&state.read(cx).combobox)
                .placeholder(AUTO)
                .search_placeholder("搜索网卡或地址")
                // What the user typed is highlighted in the list ✓.
                .highlight_matches(true)
                .menu_width(px(320.))
                .cleanable(true)
                .w_full(),
        )
        .child(
            Button::new(SharedString::from(format!(
                "mihomo-interface-refresh-{path}"
            )))
            .icon(Icon::new(IconName::RefreshCw))
            .ghost()
            .tooltip("重新读取网卡")
            .on_click(|_, _, cx| NetworkInterfaces::refresh(cx)),
        )
}

/// The interfaces the picker offers.
///
/// The interfaces the core cannot go out through are not offered; the one that
/// is picked right now is always in the list, so the user sees what is set,
/// even when that interface cannot be used.
fn interface_options(interfaces: &[NetworkInterface], chosen: &[String]) -> Vec<InterfaceOption> {
    let mut options: Vec<InterfaceOption> = interfaces
        .iter()
        .filter(|interface| interface.can_be_used() || chosen.contains(&interface.name))
        .map(|interface| InterfaceOption {
            name: interface.name.clone(),
            addresses: shown_addresses(interface),
            usable: interface.can_be_used(),
        })
        .collect();
    // A name that is set but is not a network card of the computer (the card
    // was unplugged) is still shown, so the user sees what is set.
    for name in chosen {
        if !options.iter().any(|option| &option.name == name) {
            options.push(InterfaceOption {
                name: name.clone(),
                addresses: vec!["没有这张网卡".to_string()],
                usable: false,
            });
        }
    }
    // The interfaces the core can use come first; the rest is by name.
    options.sort_by(|left, right| {
        right
            .usable
            .cmp(&left.usable)
            .then_with(|| left.name.cmp(&right.name))
    });
    options
}

/// The addresses of an interface, as they are shown next to its name.
fn shown_addresses(interface: &NetworkInterface) -> Vec<String> {
    if !interface.ipv4.is_empty() {
        return interface.ipv4.clone();
    }
    if !interface.ipv6.is_empty() {
        return interface.ipv6.clone();
    }
    if interface.is_loopback {
        vec!["回环网卡".to_string()]
    } else {
        vec!["没有 IP 地址".to_string()]
    }
}

/// Whether two lists hold the same interfaces, in any order.
fn same_interfaces(left: &[String], right: &[String]) -> bool {
    let mut left = left.to_vec();
    let mut right = right.to_vec();
    left.sort();
    right.sort();
    left == right
}

#[cfg(test)]
mod tests {
    use super::{interface_options, InterfaceOption};
    use crate::features::network_interfaces::NetworkInterface;

    /// An interface with an address, as the system reads it.
    fn usable(name: &str, address: &str) -> NetworkInterface {
        NetworkInterface {
            name: name.to_string(),
            ipv4: vec![address.to_string()],
            ipv6: Vec::new(),
            is_loopback: false,
        }
    }

    /// An interface without an address, as the system reads it.
    fn without_address(name: &str) -> NetworkInterface {
        NetworkInterface {
            name: name.to_string(),
            ipv4: Vec::new(),
            ipv6: Vec::new(),
            is_loopback: false,
        }
    }

    /// The names of the interfaces in the list.
    fn names(options: &[InterfaceOption]) -> Vec<String> {
        options.iter().map(|option| option.name.clone()).collect()
    }

    #[test]
    fn the_interfaces_the_core_cannot_use_are_not_offered() {
        let interfaces = vec![
            usable("en1", "192.168.1.5"),
            without_address("en7"),
            NetworkInterface {
                name: "lo0".to_string(),
                ipv4: vec!["127.0.0.1".to_string()],
                ipv6: Vec::new(),
                is_loopback: true,
            },
        ];
        let options = interface_options(&interfaces, &[]);
        assert_eq!(names(&options), vec!["en1"]);
    }

    #[test]
    fn the_interface_that_is_picked_is_offered_even_when_it_cannot_be_used() {
        let interfaces = vec![usable("en1", "192.168.1.5"), without_address("en7")];
        let options = interface_options(&interfaces, &["en7".to_string()]);
        assert_eq!(names(&options), vec!["en1", "en7"]);
    }

    #[test]
    fn a_name_that_is_not_a_network_card_is_offered_too() {
        let interfaces = vec![usable("en1", "192.168.1.5")];
        let options = interface_options(&interfaces, &["en9".to_string()]);
        assert_eq!(names(&options), vec!["en1", "en9"]);
        assert_eq!(options[1].addresses, vec!["没有这张网卡"]);
    }

    #[test]
    fn the_address_of_an_interface_is_shown_next_to_its_name() {
        let interfaces = vec![usable("en1", "192.168.1.5")];
        let options = interface_options(&interfaces, &[]);
        assert_eq!(options[0].addresses, vec!["192.168.1.5"]);
    }
}
