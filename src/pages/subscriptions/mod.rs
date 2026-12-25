use std::time::{SystemTime, UNIX_EPOCH};

use gpui_kit::assets::IconName;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::DialogEntrance;
use gpui_kit::component::empty::{Empty, EmptyDescription, EmptyHeader, EmptyTitle};
use gpui_kit::component::form::{field, Form};
use gpui_kit::component::hover_card::HoverCard;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenuItem};
use gpui_kit::component::progress::Progress;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, Size, WindowExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::TestSupportExt as _;
use gpui_kit::*;

use crate::app::App;
use crate::features::subscription_manager::download::{is_local, local_url, DEFAULT_USER_AGENT};
use crate::features::subscription_manager::model::{
    format_bytes, format_relative_time, PendingSubscription, Subscription,
    SubscriptionSettingsPatch,
};
use crate::features::subscription_manager::parser::format_unix_date;
use crate::pages::settings::app_entity;

/// Page ID: page.subscriptions
pub fn render(app: &App, window: &mut Window, cx: &mut Context<App>) -> Div {
    if app.subscriptions.add_dialog_open && !window.has_active_dialog(cx) {
        open_add_dialog(window, cx);
    }
    if app.subscriptions.edit_dialog_open && !window.has_active_dialog(cx) {
        open_edit_dialog(window, cx, app.subscriptions.edit_target.clone());
    }
    if app.subscriptions.delete_dialog_open && !window.has_active_dialog(cx) {
        open_delete_dialog(window, cx, app.subscriptions.delete_target.clone());
    }

    div()
        .size_full()
        .flex()
        .flex_col()
        .child(page_header(app, cx))
        .child(subscription_content(app, window, cx))
}

/// The head of the page: what the page is, and the button that adds a
/// subscription.
///
/// A problem that belongs to no subscription is marked here: the page has no
/// alert, so the head is where it is said.
fn page_header(app: &App, cx: &mut Context<App>) -> Div {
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
                .items_center()
                .gap_2()
                .child(div().text_lg().font_semibold().child("订阅"))
                .when_some(app.subscriptions.page_problem.clone(), |this, problem| {
                    this.child(problem_icon("page-problem", problem, cx))
                })
                .child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child("下载并管理订阅；支持 mihomo、通用分享链接、v2ray、URI 与 JSON，统一保存为明文 YAML。"),
                ),
        )
        .child(
            Button::new("add-subscription")
                .ghost()
                .icon(Icon::new(IconName::Plus))
                .tooltip("添加订阅")
                .on_click(|_, window: &mut Window, cx: &mut gpui_kit::App| {
                    if let Some(app) = app_entity(window, &*cx) {
                        app.update(cx, |app, cx| app.open_add_subscription_dialog(cx));
                    }
                }),
        )
}

/// The state of the dialog that adds a subscription.
struct AddSubscriptionDialogState {
    /// The link of a remote subscription.
    url: Entity<InputState>,
    /// The agent that asks for a remote subscription.
    user_agent: Entity<InputState>,
    /// The file on this computer that was picked.
    picked: Option<String>,
    /// Why the file chooser of the system could not be opened.
    pick_error: Option<String>,
    /// What is wrong with what was filled in.
    error: Option<String>,
    /// Which of the two ways of adding a subscription is shown: a remote link
    /// or a local file.
    tab: usize,
}

/// The two ways of adding a subscription.
const ADD_TABS: [&str; 2] = ["远程订阅", "本地订阅"];

fn open_add_dialog(window: &mut Window, cx: &mut Context<App>) {
    window.open_dialog(cx, move |dialog, window, cx| {
        let state = window.use_keyed_state(
            SharedString::from("add-subscription-dialog"),
            cx,
            |window, cx| AddSubscriptionDialogState {
                url: cx.new(|cx| InputState::new(window, cx).default_value("")),
                user_agent: cx.new(|cx| {
                    InputState::new(window, cx).default_value(DEFAULT_USER_AGENT.to_string())
                }),
                picked: None,
                pick_error: None,
                error: None,
                tab: 0,
            },
        );
        let state_for_tab = state.clone();
        let state_for_add = state.clone();
        let state_for_pick = state.clone();

        dialog
            .title("添加订阅")
            .w(px(560.0))
            .centered()
            .entrance(DialogEntrance::Fade)
            .on_close(|_, window, cx| {
                if let Some(app) = app_entity(window, &*cx) {
                    app.update(cx, |app, cx| app.close_add_subscription_dialog(cx));
                }
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(
                        TabBar::new("add-subscription-tabs")
                            .underline()
                            .selected_index(state.read(cx).tab)
                            .children(ADD_TABS.iter().map(|label| Tab::new().label(*label)))
                            .on_click(move |index, _window, cx| {
                                state_for_tab.update(cx, |state, _| {
                                    state.tab = *index;
                                });
                            }),
                    )
                    .when_some(state.read(cx).error.clone(), |this, error| {
                        this.child(div().text_sm().text_color(cx.theme().danger).child(error))
                    })
                    .child(match state.read(cx).tab {
                        1 => local_tab(&state_for_pick, cx),
                        _ => remote_tab(&state, cx),
                    }),
            )
            .footer(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("cancel-add-subscription")
                            .label("取消")
                            .on_click(|_, window, cx| {
                                if let Some(app) = app_entity(window, &*cx) {
                                    app.update(cx, |app, cx| {
                                        app.close_add_subscription_dialog(cx);
                                    });
                                }
                                window.defer(cx, |window, cx| window.close_dialog(cx));
                            }),
                    )
                    .child(
                        Button::new("save-add-subscription")
                            .primary()
                            .label("添加")
                            .on_click(move |_, window, cx| {
                                let snapshot = state_for_add.read(cx);
                                let local = snapshot.tab == 1;
                                let url = if local {
                                    let path = snapshot.picked.clone().unwrap_or_default();
                                    if path.trim().is_empty() {
                                        state_for_add.update(cx, |state, cx| {
                                            state.error =
                                                Some("还没有选择本地配置文件".to_string());
                                            cx.notify();
                                        });
                                        return;
                                    }
                                    local_url(path.trim())
                                } else {
                                    let url = snapshot.url.read(cx).value().to_string();
                                    if url.trim().is_empty() {
                                        state_for_add.update(cx, |state, cx| {
                                            state.error = Some("订阅链接不能为空".to_string());
                                            cx.notify();
                                        });
                                        return;
                                    }
                                    url.trim().to_string()
                                };
                                let user_agent = if local {
                                    None
                                } else {
                                    Some(snapshot.user_agent.read(cx).value().to_string())
                                };
                                if let Some(app) = app_entity(window, &*cx) {
                                    app.update(cx, |app, cx| {
                                        app.add_subscription(url, user_agent, cx)
                                    });
                                }
                                window.defer(cx, |window, cx| window.close_dialog(cx));
                            }),
                    ),
            )
    });
}

/// The form of a remote subscription: the link and the agent that asks for it.
fn remote_tab(state: &Entity<AddSubscriptionDialogState>, cx: &gpui_kit::App) -> Div {
    div().flex().flex_col().gap_3().child(
        Form::new()
            .label_layout(Axis::Horizontal)
            .label_width(px(96.0))
            .children([
                field()
                    .label("链接")
                    .child(Input::new(&state.read(cx).url).aria_label("订阅链接")),
                field()
                    .label("User-Agent")
                    .child(Input::new(&state.read(cx).user_agent).aria_label("订阅 User-Agent")),
            ]),
    )
}

/// The form of a local subscription: the file on this computer.
fn local_tab(state: &Entity<AddSubscriptionDialogState>, cx: &gpui_kit::App) -> Div {
    let picked = state.read(cx).picked.clone();
    let pick_error = state.read(cx).pick_error.clone();
    let state_for_pick = state.clone();
    div().flex().flex_col().gap_3().child(
        div()
            .flex()
            .items_center()
            .gap_3()
            .child(
                Button::new("add-local-pick-file")
                    .label("选择文件")
                    .on_click(move |_, _window, cx| {
                        // The chooser of the system answers later, so the
                        // result is waited for in a task and the path is
                        // written into the state of the dialog.
                        let receiver = cx.prompt_for_paths(PathPromptOptions {
                            files: true,
                            directories: false,
                            multiple: false,
                            prompt: Some("选择订阅配置文件".into()),
                        });
                        let state = state_for_pick.clone();
                        let task = cx.spawn(move |cx: &mut AsyncApp| {
                            let mut cx = cx.clone();
                            async move {
                                match receiver.await {
                                    Ok(Ok(Some(paths))) => {
                                        let Some(path) = paths.first() else {
                                            return;
                                        };
                                        let path = path.to_string_lossy().into_owned();
                                        state
                                            .downgrade()
                                            .update(&mut cx, |state, cx| {
                                                state.picked = Some(path);
                                                state.pick_error = None;
                                                cx.notify();
                                            })
                                            .ok();
                                    }
                                    Ok(Err(error)) => {
                                        // The chooser could not be opened;
                                        // the user is told why.
                                        let message = format!("打不开文件选择框：{error}");
                                        state
                                            .downgrade()
                                            .update(&mut cx, |state, cx| {
                                                state.pick_error = Some(message);
                                                cx.notify();
                                            })
                                            .ok();
                                    }
                                    // The chooser was cancelled: there is
                                    // nothing to report.
                                    Ok(Ok(None)) | Err(_) => {}
                                }
                            }
                        });
                        task.detach();
                    }),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(match picked {
                        Some(path) => path,
                        None => "还没有选择文件。".to_string(),
                    }),
            )
            .when_some(pick_error, |this, error| {
                this.child(div().text_sm().text_color(cx.theme().danger).child(error))
            }),
    )
}

fn subscription_content(app: &App, window: &mut Window, cx: &mut Context<App>) -> AnyElement {
    if app.subscriptions.items.is_empty()
        && app.subscriptions.pending.is_empty()
        && !app.subscriptions.loading
    {
        return div()
            .flex_1()
            .size_full()
            .child(
                Empty::new().header(
                    EmptyHeader::new()
                        .title(EmptyTitle::new().child("暂无订阅"))
                        .description(
                            EmptyDescription::new()
                                .child("在上方输入订阅链接，快速下载订阅配置（支持 mihomo YAML、分享链接与常见 JSON）。"),
                        ),
                ),
            )
            .into_any_element();
    }

    let columns = if window.viewport_size().width >= px(1180.0) {
        3
    } else if window.viewport_size().width >= px(820.0) {
        2
    } else {
        1
    };
    let items = app.subscriptions.items.clone();
    div()
        .flex_1()
        .min_h_0()
        .overflow_y_scrollbar()
        .p_4()
        .child(
            div()
                .grid()
                .grid_cols(columns)
                .gap_4()
                // The subscriptions that are being downloaded come first.
                .children(
                    app.subscriptions
                        .pending
                        .iter()
                        .map(|pending| pending_card(pending, cx)),
                )
                .children(items.iter().map(|subscription| {
                    subscription_card(
                        subscription,
                        app.subscriptions.is_busy(&subscription.id),
                        app.subscriptions.problems.get(&subscription.id).cloned(),
                        cx,
                    )
                })),
        )
        .into_any_element()
}

/// The card of a subscription that is being downloaded.
///
/// It has the shape of a subscription card, the name of the link and a
/// spinner; nothing can be done with it until the subscription is there.
fn pending_card(pending: &PendingSubscription, cx: &mut Context<App>) -> impl IntoElement {
    div()
        .id(SharedString::from(format!(
            "pending-subscription-{}",
            pending.id
        )))
        .w_full()
        .rounded_lg()
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().secondary)
        .p_4()
        .flex()
        .flex_col()
        .gap_3()
        .child(
            div()
                .id(SharedString::from(format!(
                    "pending-subscription-name-{}",
                    pending.id
                )))
                .aria_label(pending.display_name())
                .font_semibold()
                .truncate()
                .child(pending.display_name())
                .test_support(),
        )
        .child(
            div()
                .id(SharedString::from("pending-subscription-status"))
                .aria_label("下载中")
                .flex()
                .items_center()
                .gap_2()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(Spinner::new().with_size(Size::Small))
                .child("下载中…")
                .test_support(),
        )
}

fn subscription_card(
    subscription: &Subscription,
    busy: bool,
    problem: Option<String>,
    cx: &mut Context<App>,
) -> impl IntoElement {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or_default();
    let usage = &subscription.usage;
    let used = usage.upload.saturating_add(usage.download);
    let card_id = format!("subscription-card-{}", subscription.id);
    let update_id = subscription.id.clone();
    let edit_id = subscription.id.clone();
    let toggle_id = subscription.id.clone();
    let delete_id = subscription.id.clone();
    let enabled = subscription.enabled;
    // The icon is built before the chain, so the context is not borrowed twice.
    let auto_update_off =
        (!subscription.auto_update).then(|| auto_update_off_icon(&subscription.id, cx));
    // A subscription that comes from a file on this computer says so.
    let local = is_local(&subscription.url).then(|| {
        badge_icon(
            format!("local-{}", subscription.id),
            IconName::FileText,
            "本地订阅",
            cx.theme().muted_foreground,
        )
    });
    // A subscription whose traffic is used up or whose time is over does not
    // bring its nodes along, so it says why.
    let exhausted = subscription.usage.exhausted().then(|| {
        badge_icon(
            format!("exhausted-{}", subscription.id),
            IconName::Ban,
            "已用完",
            cx.theme().warning,
        )
    });
    let expired = subscription.usage.expired(now).then(|| {
        badge_icon(
            format!("expired-{}", subscription.id),
            IconName::TriangleAlert,
            "已过期",
            cx.theme().warning,
        )
    });
    // The problem of the subscription is marked on the card: the error of the
    // last update, or what happened in the last action. Hovering says what
    // it was.
    let problem = problem
        .or_else(|| subscription.last_error.clone())
        .map(|problem| problem_icon(&format!("problem-{}", subscription.id), problem, cx));

    div()
        .id(SharedString::from(card_id.clone()))
        .context_menu(move |menu, _, _| {
            menu.item(PopupMenuItem::new("更新订阅").disabled(busy).on_click({
                let update_id = update_id.clone();
                move |_, window, cx| {
                    if let Some(app) = app_entity(window, &*cx) {
                        app.update(cx, |app, cx| {
                            app.update_subscription(update_id.clone(), cx);
                        });
                    }
                }
            }))
            .item(PopupMenuItem::new("编辑订阅").on_click({
                let edit_id = edit_id.clone();
                move |_, window, cx| {
                    if let Some(app) = app_entity(window, &*cx) {
                        app.update(cx, |app, cx| {
                            app.open_subscription_editor(edit_id.clone(), cx);
                        });
                    }
                }
            }))
            .item(
                PopupMenuItem::new(if enabled {
                    "停用订阅"
                } else {
                    "启用订阅"
                })
                .on_click({
                    let toggle_id = toggle_id.clone();
                    move |_, window, cx| {
                        if let Some(app) = app_entity(window, &*cx) {
                            app.update(cx, |app, cx| {
                                app.toggle_subscription(toggle_id.clone(), cx);
                            });
                        }
                    }
                }),
            )
            .item(PopupMenuItem::separator())
            .item(PopupMenuItem::new("删除订阅").on_click({
                let delete_id = delete_id.clone();
                move |_, window, cx| {
                    if let Some(app) = app_entity(window, &*cx) {
                        app.update(cx, |app, cx| {
                            app.request_delete_subscription(delete_id.clone(), cx);
                        });
                    }
                }
            }))
        })
        .w_full()
        .rounded_lg()
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().secondary)
        .p_4()
        .flex()
        .flex_col()
        .gap_3()
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .min_w_0()
                .child(enabled_dot(enabled, cx))
                .child(
                    div()
                        .id(SharedString::from(format!(
                            "subscription-name-{}",
                            subscription.id
                        )))
                        .font_semibold()
                        .truncate()
                        .child(subscription.name.clone())
                        .test_support(),
                )
                // A subscription that is about to end says so right after its
                // name, so the reminder is where the name is read.
                .children(expiry_badge(subscription, now, cx))
                // A subscription that keeps out of the automatic update says
                // so with a crossed out refresh right after its name.
                .children(auto_update_off)
                .children(local)
                .children(exhausted)
                .children(expired)
                .children(problem)
                .when(busy, |this| {
                    this.child(Spinner::new().with_size(Size::Small))
                }),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_3()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(Icon::new(IconName::Network).with_size(Size::Small))
                        .child(format!("{} 个节点", subscription.node_count)),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(Icon::new(IconName::RefreshCw).with_size(Size::Small))
                        .child(format_relative_time(subscription.updated_at, now)),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(Icon::new(IconName::Calendar).with_size(Size::Small))
                        .child(match subscription.usage.expire {
                            Some(expire) => format_unix_date(expire),
                            None => "无到期信息".to_string(),
                        }),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1p5()
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .text_sm()
                        .child(if usage.total == 0 {
                            "未提供用量信息".to_string()
                        } else {
                            format!(
                                "{} / {}（{:.1}%）",
                                format_bytes(used),
                                format_bytes(usage.total),
                                usage.percent()
                            )
                        }),
                )
                .child(
                    Progress::new(SharedString::from(format!(
                        "subscription-usage-{}",
                        subscription.id
                    )))
                    .accessibility_label("订阅用量")
                    .value(usage.percent()),
                ),
        )
}

/// A small icon that says a state of the subscription, with a tip.
///
/// The icon says it faster than a word, and the tip says what it means.
/// The mark of a problem: an icon, and a card that says what the problem is
/// when the mouse comes over it.
fn problem_icon(id: &str, problem: String, cx: &mut Context<App>) -> impl IntoElement {
    HoverCard::new(SharedString::from(format!("subscription-{id}")))
        .trigger(
            div().flex_shrink_0().child(
                Icon::new(IconName::CircleAlert)
                    .with_size(Size::Small)
                    .text_color(cx.theme().danger),
            ),
        )
        .content(move |_, _, cx| {
            div()
                .p_2()
                .max_w(px(360.))
                .text_sm()
                .text_color(cx.theme().foreground)
                .child(problem.clone())
        })
        .into_any_element()
}

fn badge_icon(id: String, icon: IconName, tip: &'static str, color: Hsla) -> impl IntoElement {
    div()
        .id(SharedString::from(format!("subscription-{id}")))
        .flex_shrink_0()
        .tooltip(move |window, cx| Tooltip::new(tip).build(window, cx))
        .child(Icon::new(icon).with_size(Size::Small).text_color(color))
}

fn enabled_dot(enabled: bool, cx: &mut Context<App>) -> Div {
    div().size(px(8.0)).rounded_full().bg(if enabled {
        cx.theme().success
    } else {
        cx.theme().muted
    })
}

/// The mark that says the subscription is left out of the automatic update.
///
/// It is the crossed out refresh of the program, so the state reads at a
/// glance; hovering says what it means.
fn auto_update_off_icon(id: &str, cx: &mut Context<App>) -> impl IntoElement {
    // The secondary text colour of the theme, not the muted one: the muted
    // colour is so dim that the icon cannot be seen at all. The secondary
    // *background* colour would be worse still — the card is drawn in it.
    let color = cx.theme().secondary_foreground;
    div()
        .id(SharedString::from(format!(
            "subscription-auto-update-off-{id}"
        )))
        .flex_shrink_0()
        .tooltip(move |window, cx| Tooltip::new("不自动更新").build(window, cx))
        .child(
            Icon::new(IconName::RefreshCwOff)
                .with_size(Size::Small)
                .text_color(color),
        )
}

/// The reminder that a subscription is about to end.
///
/// It sits right after the name of the subscription, so the reader meets it
/// where the name is read. A subscription that is not about to end has no
/// reminder, and no empty space is kept for one.
fn expiry_badge(
    subscription: &Subscription,
    now: u64,
    cx: &mut Context<App>,
) -> Option<gpui_kit::base::ObservedElement<Stateful<Div>>> {
    subscription.usage.expiring_soon(now).then(|| {
        div()
            .id(SharedString::from(format!(
                "subscription-expiry-{}",
                subscription.id
            )))
            .flex_shrink_0()
            .rounded_full()
            .px_2()
            .py_0p5()
            .text_xs()
            .font_medium()
            .bg(cx.theme().warning.opacity(0.14))
            .text_color(cx.theme().warning)
            .child("即将过期")
            .test_support()
    })
}

struct EditSubscriptionDialogState {
    name: Entity<InputState>,
    name_prefix: Entity<InputState>,
    url: Entity<InputState>,
    user_agent: Entity<InputState>,
    enabled: bool,
    auto_update: bool,
}

fn open_edit_dialog(window: &mut Window, cx: &mut Context<App>, target: Option<Subscription>) {
    let Some(target) = target else {
        return;
    };

    window.open_dialog(cx, move |dialog, window, cx| {
        let state = window.use_keyed_state(
            SharedString::from(format!("edit-subscription-{}", target.id)),
            cx,
            |window, cx| EditSubscriptionDialogState {
                name: cx.new(|cx| InputState::new(window, cx).default_value(target.name.clone())),
                name_prefix: cx.new(|cx| {
                    InputState::new(window, cx).default_value(target.name_prefix.clone())
                }),
                url: cx.new(|cx| InputState::new(window, cx).default_value(target.url.clone())),
                user_agent: cx
                    .new(|cx| InputState::new(window, cx).default_value(target.user_agent.clone())),
                enabled: target.enabled,
                auto_update: target.auto_update,
            },
        );
        let state_for_switch = state.clone();
        let state_for_auto_update = state.clone();
        let state_for_save = state.clone();
        let save_id = target.id.clone();
        let cancel_id = target.id.clone();

        dialog
            .title("编辑订阅")
            .w(px(560.0))
            .centered()
            .entrance(DialogEntrance::Fade)
            .on_close(|_, window, cx| {
                if let Some(app) = app_entity(window, &*cx) {
                    app.update(cx, |app, _| app.close_subscription_editor());
                }
            })
            .child(
                div().flex().flex_col().gap_4().child(
                    Form::new()
                        .label_layout(Axis::Horizontal)
                        .label_width(px(96.0))
                        .children([
                            field()
                                .label("名称")
                                .child(Input::new(&state.read(cx).name).aria_label("订阅名称")),
                            field().label("节点前缀").child(
                                Input::new(&state.read(cx).name_prefix).aria_label("节点前缀"),
                            ),
                            field()
                                .label("链接")
                                .child(Input::new(&state.read(cx).url).aria_label("订阅链接")),
                            field().label("User-Agent").child(
                                Input::new(&state.read(cx).user_agent)
                                    .aria_label("订阅 User-Agent"),
                            ),
                            field().label("启用").child(
                                Switch::new(SharedString::from(format!(
                                    "edit-subscription-enabled-{}",
                                    target.id
                                )))
                                .accessibility_label("启用订阅")
                                .checked(state.read(cx).enabled)
                                .on_click(
                                    move |checked, _, cx| {
                                        state_for_switch.update(cx, |state, _| {
                                            state.enabled = *checked;
                                        });
                                    },
                                ),
                            ),
                            field()
                                .label("自动更新")
                                .description("关闭后不参加整体的定期更新。")
                                .child(
                                    Switch::new(SharedString::from(format!(
                                        "edit-subscription-auto-update-{}",
                                        target.id
                                    )))
                                    .accessibility_label("自动更新订阅")
                                    .checked(state.read(cx).auto_update)
                                    .on_click(
                                        move |checked, _, cx| {
                                            state_for_auto_update.update(cx, |state, _| {
                                                state.auto_update = *checked;
                                            });
                                        },
                                    ),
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
                        Button::new("cancel-subscription-edit")
                            .label("取消")
                            .on_click(move |_, window, cx| {
                                if let Some(app) = app_entity(window, &*cx) {
                                    app.update(cx, |app, _| {
                                        app.close_subscription_editor();
                                    });
                                }
                                let _ = cancel_id;
                                window.defer(cx, |window, cx| window.close_dialog(cx));
                            }),
                    )
                    .child(
                        Button::new("save-subscription-edit")
                            .primary()
                            .label("保存")
                            .on_click(move |_, window, cx| {
                                let snapshot = state_for_save.read(cx);
                                let patch = SubscriptionSettingsPatch {
                                    name: Some(snapshot.name.read(cx).value().to_string()),
                                    url: Some(snapshot.url.read(cx).value().to_string()),
                                    user_agent: Some(
                                        snapshot.user_agent.read(cx).value().to_string(),
                                    ),
                                    enabled: Some(snapshot.enabled),
                                    auto_update: Some(snapshot.auto_update),
                                    name_prefix: Some(
                                        snapshot.name_prefix.read(cx).value().to_string(),
                                    ),
                                };
                                if let Some(app) = app_entity(window, &*cx) {
                                    app.update(cx, |app, cx| {
                                        app.save_subscription_settings(save_id.clone(), patch, cx);
                                    });
                                }
                                window.defer(cx, |window, cx| window.close_dialog(cx));
                            }),
                    ),
            )
    });
}

fn open_delete_dialog(window: &mut Window, cx: &mut Context<App>, target: Option<Subscription>) {
    let Some(target) = target else {
        return;
    };

    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .title("删除订阅")
            .w(px(420.0))
            .centered()
            .entrance(DialogEntrance::Fade)
            .on_close(|_, window, cx| {
                if let Some(app) = app_entity(window, &*cx) {
                    app.update(cx, |app, cx| app.close_delete_subscription_dialog(cx));
                }
            })
            .child(div().text_sm().child(format!(
                "确定删除订阅“{}”吗？本地配置文件也会被删除。",
                target.name
            )))
            .footer(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("cancel-delete-subscription")
                            .label("取消")
                            .on_click(|_, window, cx| {
                                window.defer(cx, |window, cx| window.close_dialog(cx));
                            }),
                    )
                    .child(
                        Button::new("confirm-delete-subscription")
                            .primary()
                            .label("删除")
                            .on_click(move |_, window, cx| {
                                if let Some(app) = app_entity(window, &*cx) {
                                    app.update(cx, |app, cx| {
                                        app.confirm_delete_subscription(cx);
                                    });
                                }
                                window.defer(cx, |window, cx| window.close_dialog(cx));
                            }),
                    ),
            )
    });
}
