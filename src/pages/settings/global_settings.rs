use gpui_kit::assets::IconName;
use gpui_kit::component::alert::Alert;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::form::{field, Field, Form};
use gpui_kit::component::group_box::GroupBoxVariant;
use gpui_kit::component::input::{
    Input, InputEvent, InputGroup, InputGroupAddon, InputGroupAddonAlignment, InputGroupButton,
    InputGroupInput, InputGroupTextarea, InputState, TextareaState,
};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::setting::{SettingGroup, SettingItem, SettingPage, Settings};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme as _, Icon, StyledExt as _};
use gpui_kit::{prelude::FluentBuilder as _, *};

use crate::features::mihomo_config::{
    ConfigCategory, ConfigField, ConfigFieldKind, MihomoSettings,
};
use crate::features::network_interfaces::{self, NetworkInterface, NetworkInterfaces};

/// The choice that lets the core pick the interface itself.
const AUTO: &str = "自动选择";

/// Page ID: page.mihomo
pub fn render(window: &mut Window, cx: &mut Context<crate::app::App>) -> Div {
    let columns = if window.viewport_size().width >= px(1200.0) {
        2
    } else {
        1
    };
    let pages = ConfigCategory::ALL
        .into_iter()
        .map(|category| {
            let groups = cx.global::<MihomoSettings>().groups_for(category);
            SettingPage::new(category.title())
                .default_open(category == ConfigCategory::Global)
                .groups(
                    groups
                        .into_iter()
                        .map(|group| settings_group(group.title, group.fields, columns)),
                )
        })
        .collect::<Vec<_>>();

    div()
        .size_full()
        .flex()
        .flex_col()
        .child(page_header(cx))
        .children(
            MihomoSettings::persistence_error(cx)
                .map(|error| Alert::error("mihomo-persistence-error", error).banner()),
        )
        .child(
            div().flex_1().min_h_0().child(
                Settings::new("mihomo-settings")
                    .with_group_variant(GroupBoxVariant::Outline)
                    .pages(pages),
            ),
        )
}

fn page_header(cx: &mut Context<crate::app::App>) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .p_4()
        .border_b_1()
        .border_color(cx.theme().border)
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(div().text_lg().font_semibold().child("Mihomo 配置"))
                .child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child("修改自动保存到 settings.yaml；默认配置与自定义配置深度合并。"),
                ),
        )
        .when(MihomoSettings::is_modified(cx), |this| {
            this.child(
                Button::new("reset-mihomo-settings")
                    .icon(Icon::new(IconName::Undo2))
                    .ghost()
                    .tooltip("恢复 YAML 默认值")
                    .on_click(|_, _, cx| MihomoSettings::reset(cx)),
            )
        })
}

fn settings_group(title: String, fields: Vec<ConfigField>, columns: usize) -> SettingGroup {
    let keywords = fields
        .iter()
        .map(|field| field.path.clone())
        .collect::<Vec<_>>();
    SettingGroup::new().title(title).item(
        SettingItem::render(move |_, window, cx| {
            Form::new()
                .label_layout(Axis::Horizontal)
                .label_width(px(156.0))
                .columns(columns)
                .children(
                    fields
                        .iter()
                        .cloned()
                        .map(|field| form_field(field, columns, window, cx)),
                )
                .into_any_element()
        })
        .layout(Axis::Vertical)
        .keywords(keywords),
    )
}

fn form_field(
    field_config: ConfigField,
    columns: usize,
    window: &mut Window,
    cx: &mut App,
) -> Field {
    let ConfigField {
        path,
        title,
        description,
        kind,
        default: _,
    } = field_config;
    let span_all = matches!(kind, ConfigFieldKind::Textarea);
    let control = match kind {
        ConfigFieldKind::Switch => switch_field(path, title.clone(), cx).into_any_element(),
        ConfigFieldKind::Input => text_field(path, title.clone(), window, cx).into_any_element(),
        ConfigFieldKind::Textarea => {
            textarea_field(path, title.clone(), window, cx).into_any_element()
        }
        ConfigFieldKind::Dropdown(options) => {
            dropdown_field(path, title.clone(), options, cx).into_any_element()
        }
        ConfigFieldKind::NumberInput { min } => {
            number_field(path, title.clone(), min, window, cx).into_any_element()
        }
        // The interfaces of the computer can only be picked where they can be
        // read; elsewhere the name is written by hand.
        ConfigFieldKind::Interface if network_interfaces::SUPPORTED => {
            interface_field(path, title.clone(), false, cx).into_any_element()
        }
        ConfigFieldKind::InterfaceList if network_interfaces::SUPPORTED => {
            interface_field(path, title.clone(), true, cx).into_any_element()
        }
        ConfigFieldKind::Interface => {
            text_field(path, title.clone(), window, cx).into_any_element()
        }
        ConfigFieldKind::InterfaceList => {
            textarea_field(path, title.clone(), window, cx).into_any_element()
        }
    };
    let item = field()
        .label(title)
        .items_center()
        .when(span_all, |this| this.col_span(columns as u16))
        .child(control);

    if let Some(description) = description {
        item.description(description)
    } else {
        item
    }
}

fn switch_field(path: String, title: String, cx: &App) -> Switch {
    let checked = MihomoSettings::bool_value(cx, &path);
    Switch::new(SharedString::from(format!("mihomo-switch-{path}")))
        .accessibility_label(title)
        .checked(checked)
        .on_click(move |checked, _, cx| {
            MihomoSettings::set_bool(cx, &path, *checked);
        })
}

struct TextState {
    input: Entity<InputState>,
    _subscription: Subscription,
}

fn text_field(path: String, title: String, window: &mut Window, cx: &mut App) -> Input {
    let value = MihomoSettings::text_value(cx, &path);
    let state = window.use_keyed_state(SharedString::from(format!("mihomo-text-{path}")), cx, {
        let path = path.clone();
        let value = value.clone();
        move |window, cx| {
            let input = cx.new(|cx| InputState::new(window, cx).default_value(value));
            let _subscription = cx.subscribe(&input, move |_, input, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    let value = input.read(cx).value().to_string();
                    MihomoSettings::set_text(cx, &path, value);
                }
            });
            TextState {
                input,
                _subscription,
            }
        }
    });
    state.update(cx, |state, cx| {
        if state.input.read(cx).value() != value {
            state.input.update(cx, |input, cx| {
                input.set_value(value.clone(), window, cx);
            });
        }
    });
    Input::new(&state.read(cx).input).aria_label(title).w_full()
}

struct TextareaFieldState {
    input: Entity<TextareaState>,
    value: String,
    _subscription: Subscription,
}

fn textarea_field(path: String, title: String, window: &mut Window, cx: &mut App) -> InputGroup {
    let is_list = cx.global::<MihomoSettings>().is_list(&path);
    let value = textarea_value(cx, &path, is_list);
    let state =
        window.use_keyed_state(SharedString::from(format!("mihomo-textarea-{path}")), cx, {
            let path = path.clone();
            let value = value.clone();
            move |window, cx| {
                let input = cx.new(|cx| {
                    TextareaState::new(window, cx)
                        .default_value(value.clone())
                        .auto_grow(3, 10)
                });
                let _subscription = cx.subscribe(&input, {
                    let path = path.clone();
                    move |state: &mut TextareaFieldState,
                          input: Entity<TextareaState>,
                          event: &InputEvent,
                          cx| {
                        if matches!(event, InputEvent::Change) {
                            let text = input.read(cx).value().to_string();
                            if is_list {
                                MihomoSettings::set_list(cx, &path, text);
                                state.value = MihomoSettings::list_value(cx, &path);
                            } else {
                                MihomoSettings::set_text(cx, &path, text);
                                state.value = MihomoSettings::text_value(cx, &path);
                            }
                        }
                    }
                });
                TextareaFieldState {
                    input,
                    value,
                    _subscription,
                }
            }
        });
    state.update(cx, |state, cx| {
        if state.value != value {
            state.value = value.clone();
            state.input.update(cx, |input, cx| {
                input.set_value(value.clone(), window, cx);
            });
        }
    });
    InputGroup::new(SharedString::from(format!("mihomo-list-{path}"))).input(
        InputGroupTextarea::new(&state.read(cx).input)
            .aria_label(title)
            .w_full(),
    )
}

fn textarea_value(cx: &App, path: &str, is_list: bool) -> String {
    if is_list {
        MihomoSettings::list_value(cx, path)
    } else {
        MihomoSettings::text_value(cx, path)
    }
}

fn dropdown_field(
    path: String,
    title: String,
    options: Vec<(String, String)>,
    cx: &App,
) -> impl IntoElement {
    let value = MihomoSettings::text_value(cx, &path);
    let label = options
        .iter()
        .find(|(option, _)| option == &value)
        .map(|(_, label)| label.clone())
        .unwrap_or(value);
    Button::new(SharedString::from(format!("mihomo-dropdown-{path}")))
        .label(label)
        .accessibility_label(title)
        .dropdown_caret(true)
        .w_full()
        .dropdown_menu(move |mut menu, _, _| {
            for (value, label) in &options {
                let path = path.clone();
                let value = value.clone();
                menu = menu.item(PopupMenuItem::new(label.clone()).on_click(move |_, _, cx| {
                    MihomoSettings::set_text(cx, &path, value.clone());
                }));
            }
            menu
        })
}

/// The field that picks a network interface of the computer.
///
/// The dropdown holds the automatic choice and every interface the computer
/// has; the list can be read again (the user plugged in a cable, a VPN came up).
fn interface_field(path: String, title: String, list: bool, cx: &App) -> impl IntoElement {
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
    // The chosen interfaces are shown by name; nothing chosen means the core
    // picks the interface itself.
    let label = if chosen.is_empty() {
        AUTO.to_string()
    } else {
        chosen.join("、")
    };
    let interfaces = cx.global::<NetworkInterfaces>().items.clone();
    // The path is used by the menu and by the name of the refresh button, so
    // the menu gets a copy of it.
    let menu_path = path.clone();
    div()
        .flex()
        .items_center()
        .gap_2()
        .child(
            Button::new(SharedString::from(format!("mihomo-interface-{path}")))
                .label(label)
                .accessibility_label(title)
                .dropdown_caret(true)
                .flex_1()
                .dropdown_menu(move |mut menu, _, _| {
                    // The automatic choice: the core picks the interface itself.
                    menu = menu.item(
                        PopupMenuItem::new(AUTO)
                            .checked(chosen.is_empty())
                            .on_click({
                                let path = menu_path.clone();
                                move |_, _, cx| {
                                    if list {
                                        MihomoSettings::set_list(cx, &path, String::new());
                                    } else {
                                        MihomoSettings::set_text(cx, &path, String::new());
                                    }
                                }
                            }),
                    );
                    for interface in &interfaces {
                        let name = interface.name.clone();
                        let hint = interface_hint(interface);
                        let checked = chosen.contains(&name);
                        menu = menu.item(
                            PopupMenuItem::new(format!("{name}{hint}"))
                                .checked(checked)
                                .on_click({
                                    let path = menu_path.clone();
                                    let name = name.clone();
                                    move |_, _, cx| {
                                        if list {
                                            // The list holds several
                                            // interfaces: picking one adds
                                            // it or takes it away.
                                            let mut values: Vec<String> =
                                                MihomoSettings::list_value(cx, &path)
                                                    .lines()
                                                    .map(|line| line.trim().to_string())
                                                    .filter(|line| !line.is_empty())
                                                    .collect();
                                            match values.iter().position(|value| *value == name) {
                                                Some(at) => {
                                                    values.remove(at);
                                                }
                                                None => values.push(name.clone()),
                                            }
                                            MihomoSettings::set_list(cx, &path, values.join("\n"));
                                        } else {
                                            MihomoSettings::set_text(cx, &path, name.clone());
                                        }
                                    }
                                }),
                        );
                    }
                    menu
                }),
        )
        // The interfaces of the computer are read again.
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

/// What is written after the name of an interface in the dropdown.
///
/// The core cannot go out through an interface without an IPv4 address, and it
/// cannot go out through the loopback at all, so both are said here.
fn interface_hint(interface: &NetworkInterface) -> String {
    if interface.is_loopback {
        "（回环网卡）".to_string()
    } else if interface.has_ipv4 {
        String::new()
    } else if interface.has_ipv6 {
        "（只有 IPv6 地址）".to_string()
    } else {
        "（没有 IP 地址）".to_string()
    }
}

struct NumberState {
    input: Entity<InputState>,
    value: f64,
    _subscription: Subscription,
}

fn number_field(
    path: String,
    title: String,
    min: f64,
    window: &mut Window,
    cx: &mut App,
) -> InputGroup {
    let value = MihomoSettings::number_value(cx, &path);
    let state = window.use_keyed_state(SharedString::from(format!("mihomo-number-{path}")), cx, {
        let path = path.clone();
        move |window, cx| {
            let input = cx.new(|cx| {
                InputState::new(window, cx)
                    .default_value(value.to_string())
                    .min(min)
                    .step(1.0)
            });
            let _subscription = cx.subscribe_in(&input, window, {
                let path = path.clone();
                move |state: &mut NumberState, input, event: &InputEvent, _, cx| {
                    if matches!(event, InputEvent::Change) {
                        input.update(cx, |input, cx| {
                            if let Ok(parsed) = input.value().parse::<f64>() {
                                if parsed.is_finite() {
                                    let value = parsed.max(min);
                                    MihomoSettings::set_number(cx, &path, value);
                                    state.value = value;
                                }
                            }
                        });
                    }
                }
            });
            NumberState {
                input,
                value,
                _subscription,
            }
        }
    });
    state.update(cx, |state, cx| {
        if state.value != value {
            state.value = value;
            state.input.update(cx, |input, cx| {
                input.set_value(value.to_string(), window, cx);
            });
        }
    });
    let input = state.read(cx).input.clone();
    InputGroup::new(SharedString::from(format!("mihomo-number-group-{path}")))
        .aria_label(title.clone())
        .input(InputGroupInput::new(&input).aria_label(title))
        .addon(
            InputGroupAddon::new(SharedString::from(format!("mihomo-number-minus-{path}"))).child(
                number_step_button(
                    "minus",
                    IconName::Minus,
                    state.clone(),
                    path.clone(),
                    min,
                    -1.0,
                ),
            ),
        )
        .addon(
            InputGroupAddon::new(SharedString::from(format!("mihomo-number-plus-{path}")))
                .align(InputGroupAddonAlignment::InlineEnd)
                .child(number_step_button(
                    "plus",
                    IconName::Plus,
                    state,
                    path,
                    min,
                    1.0,
                )),
        )
}

fn number_step_button(
    action: &str,
    icon: IconName,
    state: Entity<NumberState>,
    path: String,
    min: f64,
    delta: f64,
) -> InputGroupButton {
    InputGroupButton::new(SharedString::from(format!("mihomo-number-{action}-{path}")))
        .icon(Icon::new(icon))
        .accessibility_label(if delta < 0.0 { "减少" } else { "增加" })
        .on_click(move |_, window, cx| {
            let value = (MihomoSettings::number_value(cx, &path) + delta).max(min);
            MihomoSettings::set_number(cx, &path, value);
            state.update(cx, |state, cx| {
                state.value = value;
                state.input.update(cx, |input, cx| {
                    input.set_value(value.to_string(), window, cx);
                });
            });
        })
}
