//! The editor of the built-in group 漏网之鱼.
//!
//! The group is the one the traffic that matches no rule goes through ✓. It
//! is not stored as one of the policy groups ✓ — it is built into the runtime
//! configuration ✓ — but the user picks its members ✓, so they are stored as
//! a group of their own ✓.

use gpui_kit::base::StyledExt as _;
use gpui_kit::component::alert::Alert;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, WindowExt as _};
use gpui_kit::*;

use crate::app::{App, RuntimeCheck};
use crate::features::node_groups::FALLBACK_EXIT_NAME;
use crate::features::policy_groups::{self, PolicyMember};
use crate::pages::settings::app_entity;

/// The state of the editor.
struct FallbackEditorState {
    /// The members the user picked ✓.
    members: Vec<PolicyMember>,
    /// Why the group could not be saved ✓.
    error: Option<String>,
    /// Whether the core is checking the group ✓.
    checking: bool,
}

/// The candidates the editor offers: the exit groups and the built-in policy
/// group ✓.
fn candidates(app: &App) -> Vec<(String, String)> {
    let mut candidates: Vec<(String, String)> = app
        .node_groups
        .groups
        .iter()
        .map(|group| (group.id.clone(), group.name.clone()))
        .collect();
    // The built-in policy group with the exit groups ✓.
    if let Some(group) = app
        .policy_groups
        .groups
        .iter()
        .find(|group| policy_groups::is_default_group(group))
    {
        candidates.insert(0, (group.id.clone(), group.name.clone()));
    }
    candidates
}

/// Opens the editor of the built-in group.
pub fn open_dialog(window: &mut Window, cx: &mut gpui_kit::App) {
    let key = SharedString::from("fallback-editor");
    window.open_dialog(cx, move |dialog, window, cx| {
        let state = window.use_keyed_state(key.clone(), cx, |window, cx| {
            let members = app_entity(window, cx)
                .and_then(|app| app.read(cx).policy_groups.fallback.clone())
                .map(|group| group.members)
                .unwrap_or_default();
            FallbackEditorState {
                members,
                error: None,
                checking: false,
            }
        });
        dialog
            .title(format!("编辑{FALLBACK_EXIT_NAME}"))
            .w(px(620.0))
            .centered()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .max_h(px(560.))
                    .overflow_y_scrollbar()
                    .child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(
                            "这个内置分组兜住没命中规则的流量：挑它要用的出口分组和「默认节点」。",
                        ),
                    )
                    .child(picked_members(&state, window, cx))
                    .child(candidate_rows(&state, window, cx)),
            )
            .children(state.read(cx).error.clone().map(|error| {
                let state = state.clone();
                Alert::error(SharedString::from("fallback-editor-error"), error)
                    .banner()
                    .on_close(move |_, _, cx| {
                        state.update(cx, |state, _| state.error = None);
                    })
            }))
            .footer(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("fallback-editor-cancel")
                            .label("取消")
                            .on_click(|_, window, cx| {
                                window.defer(cx, |window, cx| window.close_dialog(cx));
                            }),
                    )
                    .child(
                        Button::new("fallback-editor-save")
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
                                    let members = state.read(cx).members.clone();
                                    let Some(mut group) = app_entity(window, cx).and_then(|app| {
                                        app.read(cx).policy_groups.fallback.clone()
                                    }) else {
                                        return;
                                    };
                                    group.members = members;
                                    let state = state.clone();
                                    state.update(cx, |state, _| {
                                        state.checking = true;
                                        state.error = None;
                                    });
                                    // The dialog is closed when the core has
                                    // accepted the change ✓.
                                    let handle = window.window_handle();
                                    if let Some(app) = app_entity(window, cx) {
                                        app.update(cx, |app, cx| {
                                            app.save_fallback_group(
                                                group,
                                                move |cx, result| match result {
                                                    RuntimeCheck::Saved => {
                                                        let _ = handle
                                                            .update(cx, |_, window, cx| {
                                                                window.close_dialog(cx)
                                                            });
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
                            }),
                    ),
            )
    });
}

/// The members the user picked, each with a button that removes it.
fn picked_members(
    state: &Entity<FallbackEditorState>,
    window: &Window,
    cx: &mut gpui_kit::App,
) -> AnyElement {
    let members = state.read(cx).members.clone();
    // The name of every group that can be a member ✓, so the picked ones are
    // named ✓ and not shown by their id ✓.
    let names = app_entity(window, cx)
        .map(|app| candidates(app.read(cx)))
        .unwrap_or_default();
    let mut rows = Vec::new();
    for (index, member) in members.iter().enumerate() {
        let label = match member {
            PolicyMember::Group { id } => names
                .iter()
                .find(|(group_id, _)| group_id == id)
                .map(|(_, name)| name.clone())
                .unwrap_or_else(|| {
                    policy_groups::builtin_member_name(id)
                        .unwrap_or(id)
                        .to_string()
                }),
            PolicyMember::Node { id } => id.clone(),
        };
        let remove = {
            let state = state.clone();
            let member = member.clone();
            Button::new(SharedString::from(format!("fallback-remove-{index}")))
                .ghost()
                .small()
                .label("移除")
                .on_click(move |_, _, cx| {
                    state.update(cx, |state, _| {
                        state.members.retain(|picked| picked != &member);
                    });
                })
        };
        rows.push(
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
                .child(remove)
                .into_any_element(),
        );
    }
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(div().text_sm().font_semibold().child("已选成员"))
        .children(rows)
        .into_any_element()
}

/// The candidates, each with a button that adds it.
fn candidate_rows(
    state: &Entity<FallbackEditorState>,
    window: &mut Window,
    cx: &mut gpui_kit::App,
) -> AnyElement {
    let Some(app) = app_entity(window, cx) else {
        return div().into_any_element();
    };
    let candidates = candidates(app.read(cx));
    let picked = state.read(cx).members.clone();
    let mut rows = Vec::new();
    for (index, (id, name)) in candidates.iter().enumerate() {
        let member = PolicyMember::Group { id: id.clone() };
        let already = picked.contains(&member);
        let add = {
            let state = state.clone();
            let member = member.clone();
            Button::new(SharedString::from(format!("fallback-add-{index}")))
                .ghost()
                .small()
                .label(if already { "已添加" } else { "添加" })
                .disabled(already)
                .on_click(move |_, _, cx| {
                    state.update(cx, |state, _| {
                        if !state.members.contains(&member) {
                            state.members.push(member.clone());
                        }
                    });
                })
        };
        rows.push(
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
                .child(div().text_sm().truncate().child(name.clone()))
                .child(add)
                .into_any_element(),
        );
    }
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(div().text_sm().font_semibold().child("可以添加的分组"))
        .children(rows)
        .into_any_element()
}
