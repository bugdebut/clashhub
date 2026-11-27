use gpui_kit::assets::IconName;
use gpui_kit::base::ScrollbarMode;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::alert::Alert;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::{Dialog, DialogEntrance};
use gpui_kit::component::empty::{Empty, EmptyDescription, EmptyHeader, EmptyTitle};
use gpui_kit::component::form::{field, Form};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::table::{DataTable, TableState};
use gpui_kit::component::{
    ActiveTheme as _, Colorize as _, Disableable as _, Icon, Sizable as _, Size, WindowExt as _,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::App;
use crate::features::application_config::ApplicationSettings;
use crate::features::subscription_manager::nodes::{
    nodes_for_tab, source_subscriptions, NodeSort, NodeSource,
};
use crate::pages::components::data_table::TableControls;
use crate::pages::settings::app_entity;

pub mod table;

/// Page ID: page.nodes
/// Aliases: 节点, 节点列表
pub fn render(app: &App, window: &mut Window, cx: &mut Context<App>) -> Div {
    let source = &app.subscriptions.node_source;
    let problems = &app.subscriptions.node_problems;
    let missing = match source {
        NodeSource::Ready { missing, .. } => *missing,
        _ => 0,
    };

    div()
        .size_full()
        .flex()
        .flex_col()
        .child(page_header(source.nodes().len(), app, cx))
        .children(
            problems
                .iter()
                .enumerate()
                .filter(|(_, problem)| !app.dismissed_node_problems.contains(*problem))
                .map(|(index, problem)| {
                    let problem = problem.clone();
                    Alert::warning(
                        SharedString::from(format!("node-problem-{index}")),
                        problem.clone(),
                    )
                    .banner()
                    .on_close(move |_, window, cx| {
                        if let Some(app) = app_entity(window, cx) {
                            app.update(cx, |app, cx| app.dismiss_node_problem(problem.clone(), cx));
                        }
                    })
                }),
        )
        .when(missing > 0, |this| {
            this.child(warning_banner(
                "node-missing-from-core",
                format!(
                    "有 {missing} 个订阅节点未在内核中找到，可能需要重新生成运行时配置（重启内核或更新订阅）。"
                ),
                restart_core_button(app),
                cx,
            ))
        })
        .children(app.subscriptions.latency_error.iter().map(|error| {
            Alert::error(SharedString::from("node-latency-error"), error.clone())
                .banner()
                .on_close(|_, window, cx| {
                    if let Some(app) = app_entity(window, cx) {
                        app.update(cx, |app, _| app.subscriptions.latency_error = None);
                    }
                })
        }))
        .children(app.subscriptions.speed_test_error.iter().map(|error| {
            Alert::error(SharedString::from("node-speed-settings-error"), error.clone())
                .banner()
                .on_close(|_, window, cx| {
                    if let Some(app) = app_entity(window, cx) {
                        app.update(cx, |app, _| app.subscriptions.speed_test_error = None);
                    }
                })
        }))
        .when(matches!(source, NodeSource::Ready { .. }), |this| {
            this.child(node_toolbar(app, cx))
        })
        .child(node_content(app, window, cx))
}

fn page_header(count: usize, app: &App, cx: &mut Context<App>) -> Div {
    // Only the test of the whole groups waits for the button; testing a single
    // node does not.
    let testing = app.subscriptions.group_test_running;
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_3()
        .p_4()
        .border_b_1()
        .border_color(cx.theme().border)
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(div().text_lg().font_semibold().child("节点"))
                .child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(format!("参与使用的订阅的全部节点，共 {count} 个。")),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    Button::new("node-speed-test-settings")
                        .ghost()
                        .small()
                        .label("测速设置")
                        .on_click(|_, window: &mut Window, cx: &mut gpui_kit::App| {
                            window.open_dialog(cx, |dialog, window, cx| {
                                speed_test_dialog(dialog, window, cx)
                            });
                        }),
                )
                .child(
                    Button::new("node-latency-test")
                        .primary()
                        .small()
                        .label(if testing {
                            "测试中…"
                        } else {
                            "测试延迟"
                        })
                        .loading(testing)
                        .disabled(testing || count == 0)
                        .on_click(|_, window: &mut Window, cx: &mut gpui_kit::App| {
                            if let Some(app) = crate::pages::settings::app_entity(window, cx) {
                                app.update(cx, |app, cx| app.measure_providers_latency(cx));
                            }
                        }),
                ),
        )
}

/// Tabs grouped by source subscription, plus the sort menu.
fn node_toolbar(app: &App, cx: &mut Context<App>) -> Div {
    let sources = source_subscriptions(app.subscriptions.node_source.nodes());
    let selected = effective_tab(app);

    let mut tabs = vec![Tab::new().label("全部")];
    tabs.extend(
        sources
            .iter()
            .map(|source| Tab::new().label(source.clone())),
    );
    let selected_index = match &selected {
        None => 0,
        Some(name) => sources
            .iter()
            .position(|source| source == name)
            .map_or(0, |i| i + 1),
    };
    let tab_sources: Vec<Option<String>> = std::iter::once(None)
        .chain(sources.iter().cloned().map(Some))
        .collect();

    let current_sort = app.subscriptions.node_sort;
    let current_label = sort_label(current_sort);

    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_3()
        .px_4()
        .py_2()
        .border_b_1()
        .border_color(cx.theme().border)
        .child(
            TabBar::new("node-source-tabs")
                .underline()
                .selected_index(selected_index)
                .children(tabs)
                .on_click(move |index, window, cx| {
                    let tab = tab_sources.get(*index).cloned().flatten();
                    if let Some(app) = crate::pages::settings::app_entity(window, cx) {
                        app.update(cx, |app, cx| app.select_node_tab(tab, cx));
                    }
                }),
        )
        .child(
            Button::new("node-sort-menu")
                .ghost()
                .small()
                .label(current_label)
                .dropdown_caret(true)
                .dropdown_menu(move |mut menu, _, _| {
                    for sort in [
                        NodeSort::NameAscending,
                        NodeSort::NameDescending,
                        NodeSort::LatencyAscending,
                        NodeSort::LatencyDescending,
                    ] {
                        let checked = sort == current_sort;
                        menu = menu.item(
                            PopupMenuItem::new(sort_label(sort))
                                .checked(checked)
                                .on_click(move |_, window, cx| {
                                    if let Some(app) =
                                        crate::pages::settings::app_entity(window, cx)
                                    {
                                        app.update(cx, |app, cx| app.set_node_sort(sort, cx));
                                    }
                                }),
                        );
                    }
                    menu
                }),
        )
}

fn sort_label(sort: NodeSort) -> &'static str {
    match sort {
        NodeSort::NameAscending => "名称 A→Z",
        NodeSort::NameDescending => "名称 Z→A",
        NodeSort::LatencyAscending => "延迟从低到高",
        NodeSort::LatencyDescending => "延迟从高到低",
    }
}

/// The tab the user chose, or "全部" if that subscription no longer has nodes.
fn effective_tab(app: &App) -> Option<String> {
    let sources = source_subscriptions(app.subscriptions.node_source.nodes());
    match &app.subscriptions.node_tab {
        Some(name) if sources.contains(name) => Some(name.clone()),
        _ => None,
    }
}

fn node_content(app: &App, window: &mut Window, cx: &mut Context<App>) -> AnyElement {
    let nodes = match &app.subscriptions.node_source {
        NodeSource::Idle | NodeSource::Loading => return loading_state(),
        NodeSource::NotRunning { nodes } => nodes,
        NodeSource::Failed(reason) => return failed_state(reason, cx),
        NodeSource::Ready { nodes, .. } => nodes,
    };
    if nodes.is_empty() && !app.subscriptions.node_source.core_is_down() {
        return div()
            .flex_1()
            .size_full()
            .child(
                Empty::new().header(
                    EmptyHeader::new()
                        .title(EmptyTitle::new().child("内核中没有订阅节点"))
                        .description(
                            EmptyDescription::new()
                                .child("请先在订阅页添加并启用订阅，然后启动内核。"),
                        ),
                ),
            )
            .into_any_element();
    }

    let shown = nodes_for_tab(
        nodes,
        effective_tab(app).as_deref(),
        app.subscriptions.node_sort,
        &app.subscriptions.latency,
    );

    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .gap_3()
        .p_4()
        .when(app.subscriptions.node_source.core_is_down(), |this| {
            this.child(warning_banner(
                "node-core-down",
                "内核未启动，下面显示的是上次测速的结果。".to_string(),
                start_core_button(cx),
                cx,
            ))
        })
        .child(node_table(app, window, cx, shown))
        .into_any_element()
}

/// The table of the nodes.
///
/// The table keeps its own state — the scroll position, the order of the
/// columns and the widths of them — so it is kept in the window and not made
/// anew every frame.
fn node_table(
    app: &App,
    window: &mut Window,
    cx: &mut Context<App>,
    nodes: Vec<crate::features::subscription_manager::nodes::NodeEntry>,
) -> AnyElement {
    let table_state = node_table_state(window, cx);
    // The nodes come from the core, so the delegate is given the newest ones.
    // The table is not refreshed: the columns do not change, and refreshing
    // them would throw the widths the user dragged out away.
    table_state.update(cx, |table, cx| {
        table.delegate_mut().set_rows(
            &nodes,
            &app.subscriptions.latency,
            &app.subscriptions.node_caps,
            app.subscriptions.latency_target.as_deref(),
        );
        cx.notify();
    });
    let controls = window.use_keyed_state(
        SharedString::from("node-table-controls"),
        cx,
        |window, cx| TableControls::new(window, cx, table_state.clone(), "node-table", &[]),
    );

    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .gap_2()
        .rounded_lg()
        .border_1()
        .border_color(cx.theme().border)
        .p_3()
        .child(div().flex().items_center().justify_end().child(controls))
        .child(
            div()
                .id(SharedString::from("node-table-content"))
                .aria_label("节点内容")
                // The table takes the room that is left, so its last rows are
                // never covered by the status bar.
                .flex_1()
                .min_h_0()
                .rounded_md()
                .border_1()
                .border_color(cx.theme().border)
                .child(
                    DataTable::new(&table_state)
                        .stripe(true)
                        .bordered(true)
                        // The scrollbars are always there, so the reader sees
                        // there is more to scroll to.
                        .scrollbar_mode(ScrollbarMode::Always)
                        .with_size(Size::Small)
                        .accessibility_label("节点"),
                ),
        )
        .into_any_element()
}

/// The state of the table of the nodes.
fn node_table_state(
    window: &mut Window,
    cx: &mut Context<App>,
) -> Entity<TableState<table::NodeDelegate>> {
    window.use_keyed_state("node-table", cx, |window, cx| {
        TableState::new(table::NodeDelegate::new(), window, cx)
            // The columns of the name ✓ and of the delay ✓ can be sorted by
            // clicking them ✓.
            .sortable(true)
            .row_selectable(true)
            .col_selectable(false)
    })
}

/// Same responsive breakpoints as the subscriptions grid.
fn loading_state() -> AnyElement {
    div()
        .flex_1()
        .size_full()
        .child(
            Empty::new()
                .header(EmptyHeader::new().title(EmptyTitle::new().child("正在从内核读取节点…"))),
        )
        .into_any_element()
}

/// A warning banner with an action inside it.
///
/// The `Alert` of the component holds a message and nothing else, so a banner
/// that also carries a button is drawn here. The colours are the ones the
/// component uses for a warning, so the two look like the same kind of thing.
fn warning_banner(
    id: &'static str,
    message: String,
    action: impl IntoElement,
    cx: &mut Context<App>,
) -> Stateful<Div> {
    let warning = cx.theme().warning;
    div()
        .id(id)
        .role(Role::Alert)
        .flex()
        .items_center()
        .gap_3()
        .w_full()
        .text_sm()
        .text_color(warning)
        .bg(warning.mix_oklab(transparent_white(), 0.04))
        .border_1()
        .border_color(warning.mix_oklab(transparent_white(), 0.3))
        .px_4()
        .py_3()
        .child(Icon::new(IconName::TriangleAlert))
        .child(div().flex_1().min_w_0().child(message))
        .child(action)
}

/// Shown instead of any node list when the core is stopped. It offers the same
/// start action as the core page.
/// The button that starts the core, shown while it is not running.
fn start_core_button(_cx: &mut Context<App>) -> AnyElement {
    Button::new("node-start-core")
        .primary()
        .small()
        .label("启动内核")
        .on_click(|_, window: &mut Window, cx: &mut gpui_kit::App| {
            if let Some(app) = crate::pages::settings::app_entity(window, cx) {
                app.update(cx, |app, cx| app.start_core(cx));
            }
        })
        .into_any_element()
}

/// The button that restarts the core, shown next to the warning about nodes
/// that the core does not know.
///
/// The core is restarted because that regenerates the runtime configuration
/// from the subscriptions, which is what puts the missing nodes into it.
fn restart_core_button(app: &App) -> AnyElement {
    let busy = app.core_run.is_busy();
    Button::new("node-restart-core")
        .warning()
        .small()
        .label("重启内核")
        // The core is stopped and started again, so the button waits. The
        // icon becomes a spinner while it does.
        .icon(Icon::new(IconName::RefreshCw))
        .loading(busy)
        .on_click(|_, window: &mut Window, cx: &mut gpui_kit::App| {
            if let Some(app) = crate::pages::settings::app_entity(window, cx) {
                app.update(cx, |app, cx| app.restart_core(cx));
            }
        })
        .into_any_element()
}

fn failed_state(reason: &str, cx: &mut Context<App>) -> AnyElement {
    div()
        .flex_1()
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_3()
        .child(
            Empty::new().header(
                EmptyHeader::new()
                    .title(EmptyTitle::new().child("无法读取内核中的节点"))
                    .description(EmptyDescription::new().child(reason.to_string())),
            ),
        )
        .child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child("请检查内核的 controller 地址与密钥，然后切换到其他页面再返回。"),
        )
        .into_any_element()
}

/// Holds the two speed-test inputs across renders. The values are only written to
/// the program config when 保存 is pressed.
struct SpeedTestInputState {
    url: Entity<InputState>,
    timeout: Entity<InputState>,
}

/// The dialog that sets the speed test: the URL that is tested and the timeout
/// in ms.
fn speed_test_dialog(dialog: Dialog, window: &mut Window, cx: &mut gpui_kit::App) -> Dialog {
    let inputs = window.use_keyed_state(
        SharedString::from("speed-test-settings-dialog"),
        cx,
        |window, cx| {
            let url = ApplicationSettings::speed_test_url(cx);
            let timeout = ApplicationSettings::speed_test_timeout(cx);
            SpeedTestInputState {
                url: cx.new(|cx| InputState::new(window, cx).default_value(url)),
                timeout: cx
                    .new(|cx| InputState::new(window, cx).default_value(timeout.to_string())),
            }
        },
    );
    let inputs_for_save = inputs.clone();

    dialog
        .title("测速设置")
        .w(px(480.0))
        .centered()
        .entrance(DialogEntrance::Fade)
        .child(
            div().flex().flex_col().gap_4().child(
                Form::new()
                    .label_layout(Axis::Horizontal)
                    .label_width(px(96.0))
                    .children([
                        field()
                            .label("测速链接")
                            .description("节点测试时访问的地址。")
                            .child(Input::new(&inputs.read(cx).url).aria_label("测速 URL")),
                        field()
                            .label("超时")
                            .description("单位：毫秒；1000-32767。")
                            .child(
                                Input::new(&inputs.read(cx).timeout).aria_label("测速超时（毫秒）"),
                            ),
                    ]),
            ),
        )
        .footer(
            div()
                .flex()
                .justify_end()
                .gap_2()
                .child(
                    Button::new("cancel-speed-test")
                        .label("取消")
                        .on_click(|_, window, cx| {
                            window.defer(cx, |window, cx| window.close_dialog(cx));
                        }),
                )
                .child(
                    Button::new("save-speed-test")
                        .primary()
                        .label("保存")
                        .on_click(move |_, window, cx| {
                            let snapshot = inputs_for_save.read(cx);
                            let url = snapshot.url.read(cx).value().to_string();
                            let timeout = snapshot.timeout.read(cx).value().to_string();
                            if let Some(app) = crate::pages::settings::app_entity(window, &*cx) {
                                app.update(cx, |app, cx| {
                                    app.save_speed_test_settings(&url, &timeout, cx)
                                });
                            }
                            window.defer(cx, |window, cx| window.close_dialog(cx));
                        }),
                ),
        )
}
