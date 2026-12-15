use gpui_kit::assets::IconName;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::alert::Alert;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::form::{field, Form};
use gpui_kit::component::group_box::GroupBoxVariant;
use gpui_kit::component::input::{
    InputEvent, InputGroup, InputGroupAddon, InputGroupAddonAlignment, InputGroupInput, InputState,
};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::searchable_list::{SearchableListDelegate, SearchableListItem};
use gpui_kit::component::select::{Select, SelectEvent, SelectState};
use gpui_kit::component::setting::{SettingGroup, SettingItem, SettingPage, Settings};
use gpui_kit::component::slider::{Slider, SliderEvent, SliderState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::theme::ThemeMode;
use gpui_kit::component::Disableable as _;
use gpui_kit::component::IndexPath;
use gpui_kit::component::{ActiveTheme as _, Icon};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::features::application_config::ApplicationSettings;
use crate::features::color_schemes;
use crate::features::panel;
use crate::pages::settings::app_entity;

pub fn render(window: &mut Window, cx: &mut Context<crate::app::App>) -> Div {
    let select = theme_select_state(window, cx);
    // The slider of the transparency: its state is kept by the window, so it
    // survives the frames the page is rendered in.
    let opacity = opacity_slider_state(window, cx);
    let current = ApplicationSettings::theme_value(cx);
    let page =
        SettingPage::new("程序配置")
            .default_open(true)
            .group(
                SettingGroup::new()
                    .title("应用")
                    .item(SettingItem::render(move |_, _, cx| {
                        Form::new()
                            .label_layout(Axis::Horizontal)
                            .label_width(px(112.0))
                            .children([
                                field()
                                    .label("配色主题")
                                    .description("配色方案里带着亮色和暗色两套配色。")
                                    .child(theme_field(select.clone(), current.clone())),
                                field()
                                    .label("明暗模式")
                                    .description("在当前的配色方案里切换明暗。")
                                    .child(theme_mode_field(cx)),
                                field()
                                    .label("开机自启动")
                                    .description(auto_launch_description())
                                    .child(auto_launch_field(cx)),
                                field()
                                    .label("静默启动")
                                    .description("打开之后，程序启动时不开窗口，菜单栏图标是唯一的入口。")
                                    .child(switch_field(
                                        "silent-launch",
                                        "静默启动",
                                        ApplicationSettings::silent_launch,
                                        ApplicationSettings::set_silent_launch,
                                        cx,
                                    )),
                                field()
                                    .label("菜单栏面板")
                                    .description("点菜单栏图标时弹出的面板里显示什么。")
                                    .child(panel_items_field(cx)),
                                field()
                                    .label("策略切换时断开全部连接")
                                    .description(
                                        "打开之后，在分流策略页手动切换策略组成员时，内核会断开全部连接；已经在用的连接不会自己换路，重连之后才按新成员匹配。",
                                    )
                                    .child(switch_field(
                                        "close-connections-on-policy-change",
                                        "策略切换时断开全部连接",
                                        ApplicationSettings::close_connections_on_policy_change,
                                        ApplicationSettings::set_close_connections_on_policy_change,
                                        cx,
                                    )),
                            ])
                    })),
            )
            .group(SettingGroup::new().title("订阅").item(SettingItem::render(
                move |_, window, cx| {
                    Form::new()
                        .label_layout(Axis::Horizontal)
                        .label_width(px(112.0))
                        .children([
                            field()
                                .label("定期更新")
                                .description(
                                    "开启后按固定间隔，把所有开启了自动更新的订阅一起更新一遍。",
                                )
                                .child(switch_field(
                                    "subscription-auto-update",
                                    "定期更新订阅",
                                    ApplicationSettings::subscription_auto_update,
                                    ApplicationSettings::set_subscription_auto_update,
                                    cx,
                                )),
                            field()
                                .label("更新间隔")
                                .description("单位：小时；最小值为 1。")
                                .child(subscription_interval_field(window, cx)),
                            field()
                                .label("更新后重载内核")
                                .description("打开之后，订阅更新完了内核会重读配置，不断开连接；和「更新后重启内核」不能同时打开。")
                                .child(switch_field(
                                    "subscription-reload-core",
                                    "更新后重载内核",
                                    ApplicationSettings::subscription_reload_core,
                                    ApplicationSettings::set_subscription_reload_core,
                                    cx,
                                )),
                            field()
                                .label("更新后重启内核")
                                .description("打开之后，订阅更新完了内核会自己重启，好让新节点生效；和「更新后重载内核」不能同时打开。")
                                .child(switch_field(
                                    "subscription-restart-core",
                                    "更新后重启内核",
                                    ApplicationSettings::subscription_restart_core,
                                    ApplicationSettings::set_subscription_restart_core,
                                    cx,
                                )),
                        ])
                },
            )))
            .group(
                SettingGroup::new()
                    .title("系统代理")
                    .item(SettingItem::render(move |_, window, cx| {
                        Form::new()
                            .label_layout(Axis::Horizontal)
                            .label_width(px(112.0))
                            .children([
                                field()
                                    .label("开启系统代理")
                                    .description("把系统的代理指向内核，程序里的流量就走内核。")
                                    .child(switch_field(
                                        "system-proxy",
                                        "开启系统代理",
                                        ApplicationSettings::system_proxy,
                                        set_system_proxy,
                                        cx,
                                    )),
                                field()
                                    .label("代理地址")
                                    .description("系统代理指向的地址，主机:端口；端口跟着内核的 mixed-port 走，内核没有这个端口时才用这里写的端口。")
                                    .child(text_field(
                                        window,
                                        cx,
                                        "system-proxy-address",
                                        "系统代理地址",
                                        ApplicationSettings::system_proxy_address,
                                        set_system_proxy_address,
                                    )),
                                field()
                                    .label("PAC 模式")
                                    .description("系统代理读 PAC 文件，由文件说每个地址去哪里。")
                                    .child(switch_field(
                                        "system-proxy-pac",
                                        "PAC 模式",
                                        ApplicationSettings::system_proxy_pac,
                                        set_system_proxy_pac,
                                        cx,
                                    )),
                                field()
                                    .label("PAC 文件")
                                    .description("PAC 模式时系统读到的文件。")
                                    .child(pac_field(cx)),
                                field()
                                    .label("代理守卫")
                                    .description("系统的代理设置被别的程序改动时，守卫改回来。")
                                    .child(switch_field(
                                        "system-proxy-guard",
                                        "系统代理守卫",
                                        ApplicationSettings::system_proxy_guard,
                                        set_system_proxy_guard,
                                        cx,
                                    )),
                                field()
                                    .label("守卫间隔")
                                    .description("守卫检查的间隔，单位：秒；最小值为 5。")
                                    .child(number_field(
                                        window,
                                        cx,
                                        "system-proxy-guard-interval",
                                        "代理守卫时间间隔（秒）",
                                        ApplicationSettings::system_proxy_guard_interval,
                                        set_system_proxy_guard_interval,
                                    )),
                                field()
                                    .label("外网 DNS")
                                    .description("TUN 模式开启时，把每个网络服务的 DNS 保持为这些地址，用逗号分开；留空则不动 DNS。macOS 上内核劫持不到发往局域网的 DNS 请求，所以要让系统问外网 DNS。")
                                    .child(text_field(
                                        window,
                                        cx,
                                        "system-dns-servers",
                                        "外网 DNS",
                                        ApplicationSettings::system_dns_servers,
                                        set_system_dns_servers,
                                    )),
                                field()
                                    .label("默认绕过")
                                    .description("这些地址不走代理，用逗号分开。")
                                    .child(text_field(
                                        window,
                                        cx,
                                        "system-proxy-bypass",
                                        "默认绕过",
                                        ApplicationSettings::system_proxy_bypass,
                                        set_system_proxy_bypass,
                                    )),
                            ])
                    })),
            )
            .group(
                SettingGroup::new().title("显示").item(SettingItem::render(
                    move |_, _, cx| {
                        Form::new()
                            .label_layout(Axis::Horizontal)
                            .label_width(px(112.0))
                            .children([
                                field()
                                    .label("状态浮窗")
                                    .description("桌面上那个小窗：IP 评分与上下行速度。可以拖动，拖完记住位置，双击打开主窗口。")
                                    .child(switch_field(
                                        "floating-window",
                                        "状态浮窗",
                                        ApplicationSettings::floating_window,
                                        set_floating_window,
                                        cx,
                                    )),
                                field()
                                    .label("浮窗透明度")
                                    .description("单位：%；范围 40–100，默认 85。")
                                    .child(opacity_field(opacity.clone(), cx)),
                                field()
                                    .label("菜单栏测速")
                                    .description("macOS：菜单栏图标上写上下行速度（上下两行）。Windows 的托盘没有位置，速度由状态浮窗显示。")
                                    .child(menu_bar_speed_field(cx)),
                            ])
                    },
                ))
            )
            .group(SettingGroup::new().title("日志").item(SettingItem::render(
                move |_, window, cx| {
                    Form::new()
                        .label_layout(Axis::Horizontal)
                        .label_width(px(112.0))
                        .children([
                            field()
                                .label("自动轮转")
                                .description("程序日志和内核日志都用这一套规则。")
                                .child(log_switch_field(
                                    "log-rotation",
                                    "自动轮转日志",
                                    ApplicationSettings::log_rotation,
                                    ApplicationSettings::set_log_rotation,
                                    cx,
                                )),
                            field()
                                .label("按日期轮转")
                                .description("本地时间跨天时换一个日志文件。")
                                .child(log_switch_field(
                                    "log-rotation-by-date",
                                    "按日期轮转日志",
                                    ApplicationSettings::log_rotation_by_date,
                                    ApplicationSettings::set_log_rotation_by_date,
                                    cx,
                                )),
                            field()
                                .label("按大小轮转")
                                .description("单个文件超过大小上限时换一个日志文件。")
                                .child(log_switch_field(
                                    "log-rotation-by-size",
                                    "按大小轮转日志",
                                    ApplicationSettings::log_rotation_by_size,
                                    ApplicationSettings::set_log_rotation_by_size,
                                    cx,
                                )),
                            field()
                                .label("大小上限")
                                .description("单个日志文件的大小上限，单位：MB；范围 1–1024。")
                                .child(log_number_field(
                                    window,
                                    cx,
                                    "log-rotation-max-size",
                                    "日志文件大小上限（MB）",
                                    ApplicationSettings::log_rotation_max_size_mb,
                                    ApplicationSettings::set_log_rotation_max_size_mb,
                                )),
                            field()
                                .label("保留数量")
                                .description("最多保留的日志文件数量，含当前文件；范围 1–100。")
                                .child(log_number_field(
                                    window,
                                    cx,
                                    "log-rotation-max-files",
                                    "保留的日志文件数量",
                                    ApplicationSettings::log_rotation_max_files,
                                    ApplicationSettings::set_log_rotation_max_files,
                                )),
                        ])
                },
            )));

    div()
        .size_full()
        .flex()
        .flex_col()
        .child(page_header(cx))
        .children(ApplicationSettings::persistence_error(cx).map(|error| {
            Alert::error("application-persistence-error", error)
                .banner()
                .on_close(|_, _, cx| ApplicationSettings::clear_persistence_error(cx))
        }))
        .child(
            div().flex_1().min_h_0().child(
                Settings::new("application-settings")
                    .with_group_variant(GroupBoxVariant::Outline)
                    .page(page),
            ),
        )
}

fn page_header(cx: &mut Context<crate::app::App>) -> Div {
    let reset = ApplicationSettings::is_modified(cx).then(|| {
        Button::new("reset-application-settings")
            .icon(Icon::new(IconName::Undo2))
            .ghost()
            .tooltip("恢复 YAML 默认值")
            .on_click(|_, _, cx| ApplicationSettings::reset(cx))
    });
    let open_directory = Button::new("open-application-directory")
        .label("打开程序目录")
        .ghost()
        .on_click(|_, _, cx| open_application_directory(cx));
    div()
        .flex()
        .flex_col()
        .gap_1()
        .p_4()
        .border_b_1()
        .border_color(cx.theme().border)
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(div().text_lg().font_semibold().child("程序配置"))
                        .child(
                            div()
                                .text_sm()
                                .text_color(cx.theme().muted_foreground)
                                .child("根据 src/config/default.yaml 的 application 段生成。"),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(open_directory)
                        .when_some(reset, |this, reset| this.child(reset)),
                ),
        )
}

fn open_application_directory(cx: &mut gpui_kit::App) {
    match crate::features::core_manager::app_data_dir() {
        Ok(path) => cx.open_with_system(&path),
        Err(error) => {
            crate::features::application_config::ApplicationSettings::set_persistence_error(
                cx,
                format!("无法确定程序目录：{error}"),
            );
        }
    }
}

/// One color scheme of the picker.
#[derive(Clone, Debug)]
struct SchemeOption {
    /// The key of the scheme: the name of its file.
    key: String,
    /// The name shown.
    label: String,
    /// The colors of the scheme in the current mode, as the preview shows them.
    preview: Vec<Hsla>,
}

impl SearchableListItem for SchemeOption {
    type Value = String;

    fn title(&self) -> SharedString {
        SharedString::from(self.label.clone())
    }

    fn value(&self) -> &Self::Value {
        &self.key
    }

    fn matches(&self, query: &str) -> bool {
        let query = query.trim().to_lowercase();
        query.is_empty()
            || self.label.to_lowercase().contains(&query)
            || self.key.to_lowercase().contains(&query)
    }
}

/// The color schemes of the picker.
struct SchemeDelegate {
    items: Vec<SchemeOption>,
}

/// The schemes of the picker for the given mode.
///
/// A scheme with only a light theme is of no use in dark mode, and the other
/// way around, so the list holds the schemes of the mode in use.
fn scheme_delegate(mode: ThemeMode) -> SchemeDelegate {
    let items = color_schemes::bundled_for(mode)
        .into_iter()
        .map(|scheme| SchemeOption {
            label: scheme.name.to_string(),
            preview: scheme.preview(mode),
            key: scheme.key.clone(),
        })
        .collect();
    SchemeDelegate { items }
}

impl SearchableListDelegate for SchemeDelegate {
    type Item = SchemeOption;

    fn items_count(&self, _section: usize) -> usize {
        self.items.len()
    }

    fn item(&self, ix: IndexPath) -> Option<&Self::Item> {
        self.items.get(ix.row)
    }

    fn position<V>(&self, value: &V) -> Option<IndexPath>
    where
        Self::Item: SearchableListItem<Value = V>,
        V: PartialEq,
    {
        self.items
            .iter()
            .position(|item| item.value() == value)
            .map(|index| IndexPath::default().row(index))
    }

    fn render_item(
        &self,
        _ix: IndexPath,
        item: &Self::Item,
        _checked: bool,
        _window: &mut Window,
        cx: &mut gpui_kit::App,
    ) -> Option<AnyElement> {
        Some(
            div()
                // The mouse handlers need a hitbox, and a row of its own.
                .id(SharedString::from(format!("scheme-option-{}", item.key)))
                // The whole row is the target of the hover, so the preview
                // follows the option that is highlighted and not only the
                // name of it.
                .w_full()
                .flex()
                .items_center()
                .justify_between()
                .gap_3()
                .child(div().text_sm().child(item.label.clone()))
                .child(scheme_swatches(&item.preview, cx.theme().border))
                // Hovering a scheme shows it right away, so the choice can be
                // made by looking at it.
                .on_hover({
                    let key = item.key.clone();
                    move |hovered, window, cx| {
                        let Some(app) = app_entity(window, cx) else {
                            return;
                        };
                        app.update(cx, |app, cx| {
                            if *hovered {
                                app.preview_theme(&key, cx);
                            } else {
                                app.restore_theme(&key, cx);
                            }
                        });
                    }
                })
                .into_any_element(),
        )
    }
}

/// The swatches of a scheme: the colors the preview shows.
fn scheme_swatches(colors: &[Hsla], border: Hsla) -> impl IntoElement {
    let mut row = div().flex().items_center().gap_1();
    for color in colors {
        row = row.child(
            div()
                .size_3()
                .rounded_full()
                .border_1()
                .border_color(border)
                .bg(*color),
        );
    }
    row
}

/// The state of the scheme picker.
struct SchemeSelectState {
    select: Entity<SelectState<SchemeDelegate>>,
    /// The mode the list of schemes was built for.
    mode: ThemeMode,
    _subscription: gpui_kit::Subscription,
    _dismiss_subscription: gpui_kit::Subscription,
}

/// The picker of the color scheme.
///
/// The state is built once and kept by the window, so the picker survives the
/// frames the settings page is rendered in.
fn theme_select_state(
    window: &mut Window,
    cx: &mut Context<crate::app::App>,
) -> Entity<SelectState<SchemeDelegate>> {
    let current = ApplicationSettings::theme_value(cx);
    let mode = ApplicationSettings::current_mode(cx);
    // The application itself, so the picker can change the theme.
    let weak_app = cx.entity().downgrade();
    let state = window.use_keyed_state(
        SharedString::from("application-theme-select"),
        cx,
        |window, cx| {
            let delegate = scheme_delegate(mode);
            let selected = delegate.position(&current);
            let select = cx.new(|cx| SelectState::new(delegate, selected, window, cx));
            // Picking a scheme applies it and keeps it.
            let weak = weak_app.clone();
            let subscription = cx.subscribe(
                &select,
                move |_state: &mut SchemeSelectState,
                      _,
                      event: &SelectEvent<SchemeDelegate>,
                      cx: &mut gpui_kit::Context<SchemeSelectState>| {
                    let SelectEvent::Confirm(Some(key)) = event else {
                        return;
                    };
                    let Some(app) = weak.upgrade() else {
                        return;
                    };
                    app.update(cx, |app, cx| {
                        app.theme_preview = None;
                        ApplicationSettings::set_theme_value(cx, key);
                    });
                },
            );
            // The list of schemes closes, so the scheme that was hovered is
            // gone and its preview ends with it.
            let weak = weak_app.clone();
            let dismiss_subscription = cx.subscribe(
                &select,
                move |_state: &mut SchemeSelectState,
                      _,
                      _event: &DismissEvent,
                      cx: &mut gpui_kit::Context<SchemeSelectState>| {
                    let Some(app) = weak.upgrade() else {
                        return;
                    };
                    app.update(cx, |app, cx| app.restore_previewed_theme(cx));
                },
            );
            SchemeSelectState {
                select,
                mode,
                _subscription: subscription,
                _dismiss_subscription: dismiss_subscription,
            }
        },
    );
    // The list holds the schemes of the mode in use; another mode means
    // another list.
    let outdated = state.read(cx).mode != mode;
    if outdated {
        let delegate = scheme_delegate(mode);
        let select = state.read(cx).select.clone();
        select.update(cx, |select, cx| select.set_items(delegate, window, cx));
        state.update(cx, |state, _cx| state.mode = mode);
    }
    state.read(cx).select.clone()
}

/// The picker of the color scheme, as the settings page shows it.
fn theme_field(select: Entity<SelectState<SchemeDelegate>>, current: String) -> AnyElement {
    let label = color_schemes::find(&current)
        .map(|scheme| scheme.name.to_string())
        .unwrap_or(current);
    Select::new(&select)
        .w_full()
        .placeholder(label)
        .accessibility_label("配色主题")
        .into_any_element()
}

/// The mode inside the color scheme: 跟随系统 / 浅色 / 深色.
///
/// The mode is switched inside the scheme in use, so a scheme with only one
/// of the two modes has no mode to choose.
fn theme_mode_field(cx: &App) -> impl IntoElement {
    let value = ApplicationSettings::theme_mode_value(cx);
    let options = [
        ("system".to_string(), "跟随系统".to_string()),
        ("light".to_string(), "浅色".to_string()),
        ("dark".to_string(), "深色".to_string()),
    ];
    let label = options
        .iter()
        .find(|(option, _)| option == &value)
        .map(|(_, label)| label.clone())
        .unwrap_or(value);
    Button::new("application-theme-mode")
        .label(label)
        .accessibility_label("明暗模式")
        .dropdown_caret(true)
        .w_full()
        .disabled(!ApplicationSettings::can_switch_mode(cx))
        .dropdown_menu(move |mut menu, _, _| {
            for (value, label) in &options {
                let value = value.clone();
                menu = menu.item(PopupMenuItem::new(label.clone()).on_click(move |_, _, cx| {
                    ApplicationSettings::set_theme_mode_value(cx, &value);
                }));
            }
            menu
        })
}

struct SubscriptionIntervalState {
    input: Entity<InputState>,
    value: f64,
    _subscription: gpui_kit::Subscription,
}

fn subscription_interval_field(window: &mut Window, cx: &mut App) -> InputGroup {
    let value = ApplicationSettings::subscription_update_interval(cx);
    let state = window.use_keyed_state(
        SharedString::from("application-subscription-update-interval"),
        cx,
        |window, cx| {
            let input =
                cx.new(|cx| InputState::new(window, cx).default_value(format_interval(value)));
            let _subscription = cx.subscribe_in(&input, window, {
                move |state: &mut SubscriptionIntervalState, input, event: &InputEvent, _, cx| {
                    if matches!(event, InputEvent::Change) {
                        if let Ok(parsed) = input.read(cx).value().parse::<f64>() {
                            if parsed.is_finite() {
                                let value = parsed.max(1.0);
                                ApplicationSettings::set_subscription_update_interval(cx, value);
                                state.value = value;
                            }
                        }
                    }
                }
            });
            SubscriptionIntervalState {
                input,
                value,
                _subscription,
            }
        },
    );
    state.update(cx, |state, cx| {
        if state.value != value {
            state.value = value;
            state.input.update(cx, |input, cx| {
                input.set_value(format_interval(value), window, cx);
            });
        }
    });
    let input = state.read(cx).input.clone();
    InputGroup::new("application-subscription-update-interval-group")
        .aria_label("订阅更新间隔")
        .input(InputGroupInput::new(&input).aria_label("订阅更新间隔（小时）"))
        .addon(
            InputGroupAddon::new("application-subscription-update-interval-unit")
                .align(InputGroupAddonAlignment::InlineEnd)
                .child(
                    div()
                        .px_2()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child("小时"),
                ),
        )
}

fn format_interval(value: f64) -> String {
    if value.fract() == 0.0 {
        format!("{}", value as i64)
    } else {
        value.to_string()
    }
}

fn switch_field(
    id: &'static str,
    title: &'static str,
    value: fn(&App) -> bool,
    set_value: fn(&mut App, bool),
    cx: &App,
) -> Switch {
    Switch::new(SharedString::from(format!("application-switch-{id}")))
        .accessibility_label(title)
        .checked(value(cx))
        .on_click(move |checked, _, cx| set_value(cx, *checked))
}

/// What the switch of the auto-launch says.
///
/// The login item belongs to the user, so writing it needs no rights of an
/// administrator; Windows and macOS have such an item.
fn auto_launch_description() -> &'static str {
    if cfg!(target_os = "windows") {
        "打开之后，用户登录时程序自己启动；写的是登录项，不需要管理员权限。"
    } else if cfg!(target_os = "macos") {
        "打开之后，用户登录时程序自己启动；写的是当前用户的登录项（~/Library/LaunchAgents），不需要管理员权限。"
    } else {
        "还没有做：只有 Windows 和 macOS 上能写登录项。"
    }
}

/// The switch of the auto-launch.
///
/// On Windows and macOS the program writes a login item, so the switch works;
/// on the other systems there is nothing to write, so it is greyed out.
fn auto_launch_field(cx: &mut App) -> Switch {
    if cfg!(any(target_os = "windows", target_os = "macos")) {
        switch_field(
            "auto-launch",
            "开机自启动",
            ApplicationSettings::auto_launch,
            set_auto_launch,
            cx,
        )
    } else {
        disabled_switch_field(
            "auto-launch",
            "开机自启动",
            ApplicationSettings::auto_launch,
            cx,
        )
    }
}

/// Turns the login item of the program on or off.
///
/// The login item is written first: when the system says no, the setting stays
/// as it was and the reason goes into the log.
fn set_auto_launch(cx: &mut App, value: bool) {
    if let Err(error) = crate::features::auto_launch::set_enabled(value) {
        crate::features::logging::error("app", &format!("设置开机自启动失败：{error}"));
        return;
    }
    ApplicationSettings::set_auto_launch(cx, value);
}

/// Turns the floating window on or off, and opens or closes it right away.
///
/// The floating window belongs to the host: the setting is saved here and the
/// host opens or closes the window when it reads the configuration again.
fn set_floating_window(cx: &mut App, value: bool) {
    ApplicationSettings::set_floating_window(cx, value);
    crate::floating_window::sync_with_setting(cx);
}

/// The transparency of the floating window, in percent: the least and the
/// most there are.
const OPACITY_MIN: f32 = 40.;
const OPACITY_MAX: f32 = 100.;

/// The slider of the transparency, and the listener of it.
///
/// The listener has to live as long as the slider, or the slider stops
/// telling what the user does with it.
struct OpacitySliderState {
    /// The slider itself.
    slider: Entity<SliderState>,
    /// The listener of the slider.
    _subscription: gpui_kit::Subscription,
}

/// The state of the slider of the transparency.
///
/// It is built once and kept by the window, so the slider survives the frames
/// the settings page is rendered in.
fn opacity_slider_state(
    window: &mut Window,
    cx: &mut Context<crate::app::App>,
) -> Entity<SliderState> {
    // The application itself, so the page can be drawn again while the slider
    // is being dragged.
    let weak_app = cx.entity().downgrade();
    let state = window.use_keyed_state("application-floating-opacity-slider", cx, |window, cx| {
        let value = ApplicationSettings::floating_window_opacity(cx) as f32;
        let slider = cx.new(|_| {
            SliderState::new()
                .min(OPACITY_MIN)
                .max(OPACITY_MAX)
                .step(1.)
                .default_value(value)
        });
        // Dragging the slider changes the transparency, but the value is
        // only written down when the slider is let go: the file is not
        // written on every step of the drag.
        let subscription = cx.subscribe_in(&slider, window, {
            move |_state: &mut OpacitySliderState,
                  _slider,
                  event: &SliderEvent,
                  _window,
                  cx: &mut gpui_kit::Context<OpacitySliderState>| {
                let value = match event {
                    SliderEvent::Change(value) => value.start(),
                    SliderEvent::Release(value) => value.start(),
                };
                let value = value.round().clamp(OPACITY_MIN, OPACITY_MAX) as u64;
                let Some(app) = weak_app.upgrade() else {
                    return;
                };
                app.update(cx, |_app, cx| {
                    // The page is drawn again, so the number beside
                    // the slider keeps up with the thumb.
                    cx.notify();
                    if matches!(event, SliderEvent::Release(_)) {
                        ApplicationSettings::set_floating_window_opacity(cx, value);
                    }
                });
            }
        });
        OpacitySliderState {
            slider,
            _subscription: subscription,
        }
    });
    state.read(cx).slider.clone()
}

/// The slider of the transparency of the floating window.
///
/// The number beside the slider is the transparency in percent, so the user
/// sees the value while dragging.
fn opacity_field(slider: Entity<SliderState>, cx: &mut App) -> AnyElement {
    let value = slider.read(cx).value().start().round() as u64;
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .w_full()
        .child(
            Slider::new(&slider)
                .flex_1()
                .accessibility_label("浮窗透明度"),
        )
        .child(
            div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .w(px(44.))
                .text_right()
                .child(format!("{value}%")),
        )
        .into_any_element()
}

/// The switch of the speed on the icon of the menu bar.
///
/// Only macOS has a menu bar with room for the speed: the tray of Windows
/// has no place for it, so the switch is greyed out there.
fn menu_bar_speed_field(cx: &mut App) -> Switch {
    if cfg!(target_os = "macos") {
        switch_field(
            "menu-bar-speed",
            "菜单栏显示速度",
            ApplicationSettings::menu_bar_speed,
            set_menu_bar_speed,
            cx,
        )
    } else {
        disabled_switch_field(
            "menu-bar-speed",
            "菜单栏显示速度",
            ApplicationSettings::menu_bar_speed,
            cx,
        )
    }
}

/// Turns the speed on the icon of the menu bar on or off.
///
/// The icon of the menu bar is drawn again right away, so the user sees the
/// speed (or the plain icon) without waiting for a second.
fn set_menu_bar_speed(cx: &mut App, value: bool) {
    ApplicationSettings::set_menu_bar_speed(cx, value);
    // The speed is read for as long as it is shown.
    crate::app::sync_core_stats(cx);
    // The tray belongs to the host, which redraws it when it reads the
    // configuration again; the call does nothing in the window process.
    crate::tray::apply_settings(cx);
}

/// A switch that cannot be moved.
///
/// It is for the settings that are not in the program yet ✓: the switch is
/// greyed out ✓, so nobody turns it on ✓ and waits for something that does
/// not happen ✓.
fn disabled_switch_field(
    id: &'static str,
    title: &'static str,
    value: fn(&App) -> bool,
    cx: &App,
) -> Switch {
    Switch::new(SharedString::from(format!("application-switch-{id}")))
        .accessibility_label(title)
        .checked(value(cx))
        .disabled(true)
}

/// The switches of the items the panel of the menu bar icon shows.
///
/// Every item has a switch of its own, so the user picks what the panel holds.
fn panel_items_field(cx: &mut App) -> Div {
    let enabled = panel::enabled_items(cx);
    div()
        .flex()
        .items_center()
        .gap_4()
        .children(panel::ALL.iter().map(|item| {
            let item = *item;
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    Switch::new(SharedString::from(format!("panel-item-{}", item.key())))
                        .accessibility_label(item.label())
                        .checked(enabled.contains(&item))
                        .on_click(move |checked, _, cx| {
                            panel::set_item_enabled(cx, item, *checked);
                        }),
                )
                .child(div().text_sm().child(item.label()))
        }))
}

/// A switch of the log settings.
///
/// The rules of the log are used the next time a line is written, so they are
/// handed to the log right away.
fn log_switch_field(
    id: &'static str,
    title: &'static str,
    value: fn(&App) -> bool,
    set_value: fn(&mut App, bool),
    cx: &App,
) -> Switch {
    Switch::new(SharedString::from(format!("application-switch-{id}")))
        .accessibility_label(title)
        .checked(value(cx))
        .on_click(move |checked, _, cx| {
            set_value(cx, *checked);
            crate::features::logging::apply_policy(cx);
        })
}

/// Turns the system proxy on or off and puts it on the system right away.
fn set_system_proxy(cx: &mut App, value: bool) {
    ApplicationSettings::set_system_proxy(cx, value);
    apply_system_proxy(cx);
}

/// Sets the address the system proxy points at and puts it on the system.
fn set_system_proxy_address(cx: &mut App, value: String) {
    ApplicationSettings::set_system_proxy_address(cx, value);
    apply_system_proxy(cx);
}

/// Sets the PAC mode and puts the system proxy on the system.
fn set_system_proxy_pac(cx: &mut App, value: bool) {
    ApplicationSettings::set_system_proxy_pac(cx, value);
    apply_system_proxy(cx);
}

/// Turns the guard on or off.
fn set_system_proxy_guard(cx: &mut App, value: bool) {
    ApplicationSettings::set_system_proxy_guard(cx, value);
    // The guard looks at the system right away, so the user sees the effect
    // without waiting for the system to say that something changed.
    crate::features::system_proxy::check_now(cx);
}

/// Sets the DNS servers the program keeps on every network service while the
/// TUN is on.
fn set_system_dns_servers(cx: &mut App, value: String) {
    ApplicationSettings::set_system_dns_servers(cx, value);
}

/// Sets how often the guard looks at the system.
fn set_system_proxy_guard_interval(cx: &mut App, value: u64) {
    ApplicationSettings::set_system_proxy_guard_interval(cx, value);
}

/// Sets the addresses that go out directly.
fn set_system_proxy_bypass(cx: &mut App, value: String) {
    ApplicationSettings::set_system_proxy_bypass(cx, value);
    apply_system_proxy(cx);
}

/// Puts the system proxy on the system, the way the settings say.
///
/// The system may say no ✓, so the reason is written to the log ✓.
fn apply_system_proxy(cx: &mut App) {
    // The core is not looked at here: the page only knows the settings. The
    // guard of the app turns the proxy off when the core is not running.
    if let Err(error) = crate::features::system_proxy::apply_from_settings(cx, true) {
        crate::features::logging::error("system-proxy", &format!("设置系统代理失败：{error}"));
    }
}

/// The state of a text setting.
struct TextSettingState {
    input: Entity<InputState>,
    value: String,
    _subscription: gpui_kit::Subscription,
}

/// A text setting, as the settings page shows it.
fn text_field(
    window: &mut Window,
    cx: &mut App,
    id: &'static str,
    label: &'static str,
    value: fn(&App) -> String,
    set_value: fn(&mut App, String),
) -> InputGroup {
    let current = value(cx);
    let initial = current.clone();
    let state = window.use_keyed_state(SharedString::from(id), cx, |window, cx| {
        let input = cx.new(|cx| InputState::new(window, cx).default_value(initial.clone()));
        let _subscription = cx.subscribe_in(&input, window, {
            move |state: &mut TextSettingState, input, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change) {
                    let value = input.read(cx).value().to_string();
                    set_value(cx, value.clone());
                    state.value = value;
                }
            }
        });
        TextSettingState {
            input,
            value: initial,
            _subscription,
        }
    });
    state.update(cx, |state, cx| {
        if state.value != current {
            state.value = current.clone();
            state.input.update(cx, |input, cx| {
                input.set_value(current, window, cx);
            });
        }
    });
    let input = state.read(cx).input.clone();
    InputGroup::new(SharedString::from(format!("application-{id}-group")))
        .aria_label(label)
        .input(InputGroupInput::new(&input).aria_label(label))
}

/// A number setting, as the settings page shows it.
fn number_field(
    window: &mut Window,
    cx: &mut App,
    id: &'static str,
    label: &'static str,
    value: fn(&App) -> u64,
    set_value: fn(&mut App, u64),
) -> InputGroup {
    let current = value(cx);
    let state = window.use_keyed_state(SharedString::from(id), cx, |window, cx| {
        let input = cx.new(|cx| InputState::new(window, cx).default_value(current.to_string()));
        let _subscription = cx.subscribe_in(&input, window, {
            move |state: &mut TextSettingState, input, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change) {
                    if let Ok(parsed) = input.read(cx).value().parse::<f64>() {
                        if parsed.is_finite() {
                            let value = parsed.round().max(1.0) as u64;
                            set_value(cx, value);
                            state.value = value.to_string();
                        }
                    }
                }
            }
        });
        TextSettingState {
            input,
            value: current.to_string(),
            _subscription,
        }
    });
    state.update(cx, |state, cx| {
        if state.value != current.to_string() {
            state.value = current.to_string();
            state.input.update(cx, |input, cx| {
                input.set_value(current.to_string(), window, cx);
            });
        }
    });
    let input = state.read(cx).input.clone();
    InputGroup::new(SharedString::from(format!("application-{id}-group")))
        .aria_label(label)
        .input(InputGroupInput::new(&input).aria_label(label))
}

/// The PAC file the system reads: where it is, and a button that opens it.
///
/// The file is opened in the editor of the system ✓, so the user can change
/// it ✓.
fn pac_field(cx: &mut App) -> impl IntoElement {
    let path = crate::features::system_proxy::pac_path()
        .map(|path| path.display().to_string())
        .unwrap_or_default();
    div()
        .flex()
        .items_center()
        .gap_2()
        .child(
            div()
                .id(SharedString::from("application-system-proxy-pac"))
                .flex_1()
                .min_w_0()
                .rounded_md()
                .border_1()
                .border_color(cx.theme().border)
                .bg(cx.theme().secondary)
                .px_2()
                .py_1()
                .font_family(cx.theme().mono_font_family.clone())
                .text_xs()
                .truncate()
                .child(path),
        )
        .child(
            Button::new("system-proxy-open-pac")
                .label("打开 PAC 文件")
                .on_click(|_, window, cx| {
                    if let Some(app) = app_entity(window, cx) {
                        app.update(cx, |app, cx| app.open_system_proxy_pac(cx));
                    }
                }),
        )
}

/// The state of a number of the log settings.
struct LogNumberState {
    input: Entity<InputState>,
    value: u64,
    _subscription: gpui_kit::Subscription,
}

/// A number of the log settings, as the settings page shows it.
fn log_number_field(
    window: &mut Window,
    cx: &mut App,
    id: &'static str,
    label: &'static str,
    value: fn(&App) -> u64,
    set_value: fn(&mut App, u64),
) -> InputGroup {
    let current = value(cx);
    let state = window.use_keyed_state(SharedString::from(id), cx, |window, cx| {
        let input = cx.new(|cx| InputState::new(window, cx).default_value(current.to_string()));
        let _subscription = cx.subscribe_in(&input, window, {
            move |state: &mut LogNumberState, input, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change) {
                    if let Ok(parsed) = input.read(cx).value().parse::<f64>() {
                        if parsed.is_finite() {
                            let value = parsed.round().max(1.0) as u64;
                            set_value(cx, value);
                            state.value = value;
                            crate::features::logging::apply_policy(cx);
                        }
                    }
                }
            }
        });
        LogNumberState {
            input,
            value: current,
            _subscription,
        }
    });
    state.update(cx, |state, cx| {
        if state.value != current {
            state.value = current;
            state.input.update(cx, |input, cx| {
                input.set_value(current.to_string(), window, cx);
            });
        }
    });
    let input = state.read(cx).input.clone();
    InputGroup::new(SharedString::from(format!("application-{id}-group")))
        .aria_label(label)
        .input(InputGroupInput::new(&input).aria_label(label))
}
