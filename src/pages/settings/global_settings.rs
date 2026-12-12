use gpui_kit::assets::IconName;
use gpui_kit::component::alert::Alert;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::form::{field, Field, Form};
use gpui_kit::component::group_box::GroupBoxVariant;
use gpui_kit::component::input::{
    Input, InputEvent, InputGroup, InputGroupTextarea, InputState, TextareaState,
};
use gpui_kit::component::label::Label;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::setting::{SettingGroup, SettingItem, SettingPage, Settings};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme as _, Icon, StyledExt as _};
use gpui_kit::{prelude::FluentBuilder as _, *};

use crate::features::mihomo_config::fields::{Platform, PlatformScope};
use crate::features::mihomo_config::{
    ConfigCategory, ConfigField, ConfigFieldKind, MihomoSettings,
};
use crate::features::network_interfaces;

use super::interface_picker;

/// Page ID: page.mihomo
pub fn render(_window: &mut Window, cx: &mut Context<crate::app::App>) -> Div {
    // One column ✓: the page of the settings has a sidebar of its own ✓, so
    // there is not enough room for two ✓, and two columns let the long texts
    // run past the edge of the page ✓.
    let columns = 1;
    let pages = ConfigCategory::ALL
        .into_iter()
        .map(|category| {
            // Only the options the kernel reads on this machine are shown ✓.
            let groups = cx
                .global::<MihomoSettings>()
                .groups_for_platform(category, Platform::current());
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
        .children(MihomoSettings::persistence_error(cx).map(|error| {
            Alert::error("mihomo-persistence-error", error)
                .banner()
                .on_close(|_, _, cx| MihomoSettings::clear_persistence_error(cx))
        }))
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
    // The search finds an option by its Chinese name and by the key it has in the file.
    let keywords = fields
        .iter()
        .flat_map(|field| [field.path.clone(), field.title.clone(), field.key.clone()])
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
        key,
        description,
        scope,
        kind,
        default: _,
    } = field_config;
    let span_all = matches!(kind, ConfigFieldKind::Textarea);
    let control = match kind {
        ConfigFieldKind::Switch => switch_field(path, title.clone(), cx).into_any_element(),
        ConfigFieldKind::Input => text_field(path, title.clone(), window, cx).into_any_element(),
        // A value the program writes itself is shown, but it cannot be changed.
        ConfigFieldKind::Readonly => {
            readonly_field(path, title.clone(), window, cx).into_any_element()
        }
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
            interface_picker::interface_field(path, false, window, cx).into_any_element()
        }
        ConfigFieldKind::InterfaceList if network_interfaces::SUPPORTED => {
            interface_picker::interface_field(path, true, window, cx).into_any_element()
        }
        ConfigFieldKind::Interface => {
            text_field(path, title.clone(), window, cx).into_any_element()
        }
        ConfigFieldKind::InterfaceList => {
            textarea_field(path, title.clone(), window, cx).into_any_element()
        }
    };
    // The text under the option sits under the control ✓, so it has the width of
    // the control ✓ and a long one wraps ✓ instead of running past the page ✓.
    let description = field_description(&key, description.as_deref(), scope);
    let description_id = SharedString::from(format!("mihomo-description-{key}"));
    let control = div()
        .w_full()
        .min_w_0()
        .flex_col()
        .gap_1()
        // A single line ✓ does not need the whole width ✓, so the fields
        // stay readable ✓.
        .when(!span_all, |this| this.max_w(px(420.)))
        .child(control)
        .when_some(description, |this, description| {
            this.child(
                Label::new(description)
                    .id(description_id.clone())
                    .w_full()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground),
            )
        });
    field()
        .label(title)
        .items_center()
        .when(span_all, |this| this.col_span(columns as u16))
        .child(control)
}

/// The text under an option: its key in the file, what it does and where it does not apply.
fn field_description(key: &str, description: Option<&str>, scope: PlatformScope) -> Option<String> {
    let mut parts = vec![key.to_string()];
    if let Some(description) = description {
        parts.push(description.to_string());
    }
    if let PlatformScope::Except(platform) = scope {
        parts.push(format!("{} 上不生效", platform.label()));
    }
    Some(parts.join(" · "))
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

/// A value the program writes itself.
///
/// The control shows where the core listens ✓ and does not let the user change
/// it ✓: the program writes it into the runtime configuration ✓.
fn readonly_field(path: String, title: String, window: &mut Window, cx: &mut App) -> Input {
    let value = MihomoSettings::program_owned_value(&path).unwrap_or_default();
    let state =
        window.use_keyed_state(SharedString::from(format!("mihomo-readonly-{path}")), cx, {
            let value = value.clone();
            move |window, cx| {
                let input = cx.new(|cx| InputState::new(window, cx).default_value(value));
                ReadonlyState { input }
            }
        });
    state.update(cx, |state, cx| {
        if state.input.read(cx).value() != value {
            state.input.update(cx, |input, cx| {
                input.set_value(value.clone(), window, cx);
            });
        }
    });
    Input::new(&state.read(cx).input)
        .aria_label(title)
        .readonly(true)
        .w_full()
}

struct ReadonlyState {
    input: Entity<InputState>,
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

struct NumberState {
    input: Entity<InputState>,
    value: f64,
    _subscription: Subscription,
}

/// An option that holds a number.
///
/// The input only takes the characters a number is made of. There are no step buttons: the values
/// the kernel reads are seconds, indexes and sizes, where stepping by one is of no use.
fn number_field(path: String, title: String, min: f64, window: &mut Window, cx: &mut App) -> Input {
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
                move |state: &mut NumberState, input, event: &InputEvent, window, cx| {
                    if matches!(event, InputEvent::Change) {
                        input.update(cx, |input, cx| {
                            let raw = input.value().to_string();
                            let number = keep_number(&raw);
                            if number != raw {
                                input.set_value(number.clone(), window, cx);
                            }
                            if let Ok(parsed) = number.parse::<f64>() {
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
    Input::new(&state.read(cx).input).aria_label(title).w_full()
}

/// Keeps the characters a number can be made of.
fn keep_number(raw: &str) -> String {
    let mut kept = String::with_capacity(raw.len());
    for (index, character) in raw.chars().enumerate() {
        let keep = character.is_ascii_digit()
            || (character == '-' && index == 0)
            || (character == '.' && !kept.contains('.'));
        if keep {
            kept.push(character);
        }
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::keep_number;

    /// The input of a number option only takes the characters a number is made of.
    #[test]
    fn the_input_of_a_number_only_takes_numbers() {
        assert_eq!(keep_number("9000"), "9000");
        assert_eq!(keep_number("1.5"), "1.5");
        assert_eq!(keep_number("-1"), "-1");
        assert_eq!(keep_number("12a34"), "1234");
        assert_eq!(keep_number("1.2.3"), "1.23");
        assert_eq!(keep_number("a-1"), "1");
        assert_eq!(keep_number(""), "");
    }
}
