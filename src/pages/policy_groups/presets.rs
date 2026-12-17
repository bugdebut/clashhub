//! The dialogs of the 策略视图 tab: importing a configuration, exporting one
//! and the policy management.
//!
//! Importing keeps the configuration in the policy management; applying it is
//! what changes what the core routes through. So the import dialog ends with a
//! question when the geo settings of the file differ from the current ones.

use std::path::Path;

use gpui_kit::base::StyledExt as _;
use gpui_kit::component::alert::Alert;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::DialogEntrance;
use gpui_kit::component::diff::Diff;
use gpui_kit::component::form::{field, Form};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, WindowExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::App;
use crate::features::policy_presets::{self, PolicyConfig};
use crate::pages::components::node_card::soft_tag;
use crate::pages::settings::app_entity;

/// The name a configuration starts with.
const DEFAULT_NAME: &str = "我的策略";

/// What the file that was read holds.
#[derive(Clone, Debug)]
struct Preview {
    /// How many rules, policy groups and exit groups it holds.
    counts: (usize, usize, usize),
    /// How its geo settings differ from the current ones.
    differences: Vec<policy_presets::GeoDifference>,
    /// How its DNS options differ from the current ones.
    dns_differences: Vec<policy_presets::DnsDifference>,
}

/// The state of the import dialog.
struct ImportState {
    /// The name the configuration is kept under.
    name: Entity<InputState>,
    /// The file it is read from.
    path: Entity<InputState>,
    /// What the file holds, once it was read.
    preview: Option<Preview>,
    /// Why the file could not be read.
    error: Option<String>,
}

/// Where the exported configuration comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
enum ExportSource {
    /// The configuration that is saved right now.
    Current,
    /// A configuration that was saved before.
    Preset(String),
}

impl ExportSource {
    /// The label the source is shown with.
    fn label(&self) -> String {
        match self {
            Self::Current => "当前配置".to_string(),
            Self::Preset(name) => name.clone(),
        }
    }
}

/// The state of the export dialog.
struct ExportState {
    /// The configuration that is exported.
    source: ExportSource,
    /// The name the configuration goes by.
    name: Entity<InputState>,
    /// The file it is written to.
    path: Entity<InputState>,
}

/// The state of the policy management dialog.
struct ManagementState {
    /// The name a new configuration is kept under.
    name: Entity<InputState>,
}

/// Opens the import dialog.
pub fn open_import_dialog(window: &mut Window, cx: &mut gpui_kit::App) {
    let key = SharedString::from("policy-import-dialog");
    let default_path = default_path(DEFAULT_NAME);
    window.open_dialog(cx, move |dialog, window, cx| {
        let state = window.use_keyed_state(key.clone(), cx, |window, cx| ImportState {
            // The name is left to the user; without one the name of the file
            // and the time of the import are used.
            name: cx.new(|cx| InputState::new(window, cx).default_value("")),
            path: cx.new(|cx| InputState::new(window, cx).default_value(default_path.clone())),
            preview: None,
            error: None,
        });
        let preview = state.read(cx).preview.clone();
        let error = state.read(cx).error.clone();
        // The state for the close button of the alert ✓, so the alert can be
        // closed without taking the state of the dialog away ✓.
        let close_state = state.clone();
        let name_input = state.read(cx).name.clone();
        let path_input = state.read(cx).path.clone();
        // The import asks before it goes on when the geo settings of the file
        // differ from the current ones.
        let pending = app_pending(window, cx);

        dialog
            .title("导入分流策略")
            .w(px(640.0))
            .centered()
            .entrance(DialogEntrance::Fade)
            .child(match &pending {
                // The file asks to go on: the answer comes first.
                Some(pending) => confirmation_view(pending, cx),
                None => div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(
                        Form::new()
                            .label_layout(Axis::Horizontal)
                            .label_width(px(96.0))
                            .children([
                                field()
                                    .label("配置名称")
                                    .child(Input::new(&name_input).aria_label("配置名称")),
                                field()
                                    .label("文件路径")
                                    .child(Input::new(&path_input).aria_label("文件路径")),
                            ]),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child("配置名称留空时，用文件名加上导入的时间作为名字。"),
                    )
                    .child(
                        div().flex().items_center().gap_2().child(
                            Button::new("policy-import-read")
                                .small()
                                .label("读取文件")
                                .on_click({
                                    let state = state.clone();
                                    move |_, _window, cx| {
                                        read_file(&state, cx);
                                    }
                                }),
                        ),
                    )
                    .children(preview.as_ref().map(|preview| preview_view(preview, cx)))
                    .children(error.map(|error| {
                        Alert::error(SharedString::from("policy-import-error"), error)
                            .banner()
                            .on_close(move |_, _, cx| {
                                close_state.update(cx, |state, _| state.error = None);
                            })
                    }))
                    .into_any_element(),
            })
            .footer(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("policy-import-cancel")
                            .label(if pending.is_some() {
                                "取消导入"
                            } else {
                                "取消"
                            })
                            .on_click({
                                let pending = pending.is_some();
                                move |_, window, cx| {
                                    if pending {
                                        if let Some(app) = app_entity(window, cx) {
                                            app.update(cx, |app, cx| app.cancel_policy_import(cx));
                                        }
                                    }
                                    window.defer(cx, |window, cx| window.close_dialog(cx));
                                }
                            }),
                    )
                    .child(
                        Button::new("policy-import-confirm")
                            .primary()
                            .label(if pending.is_some() {
                                "继续导入"
                            } else {
                                "导入"
                            })
                            // Nothing is imported before the file was read.
                            .disabled(pending.is_none() && preview.is_none())
                            .on_click({
                                let state = state.clone();
                                let pending = pending.is_some();
                                move |_, window, cx| {
                                    if pending {
                                        if let Some(app) = app_entity(window, cx) {
                                            app.update(cx, |app, cx| app.confirm_policy_import(cx));
                                        }
                                        window.defer(cx, |window, cx| window.close_dialog(cx));
                                        return;
                                    }
                                    let mut name =
                                        state.read(cx).name.read(cx).value().trim().to_string();
                                    let path = state.read(cx).path.read(cx).value().to_string();
                                    if name.is_empty() {
                                        // Without a name the file it came
                                        // from and the time it was imported
                                        // name it.
                                        name = policy_presets::import_name(&path);
                                    }
                                    if let Some(app) = app_entity(window, cx) {
                                        app.update(cx, |app, cx| {
                                            app.import_policy_config(name, path, cx);
                                        });
                                        // The dialog stays open when the import
                                        // asks a question about the geo settings.
                                        if app.read(cx).policy_presets.pending.is_none() {
                                            window.defer(cx, |window, cx| window.close_dialog(cx));
                                        }
                                    }
                                }
                            }),
                    ),
            )
    });
}

/// Opens the export dialog.
pub fn open_export_dialog(window: &mut Window, cx: &mut gpui_kit::App) {
    let key = SharedString::from("policy-export-dialog");
    let default_name = DEFAULT_NAME;
    let default_path = default_path(DEFAULT_NAME);
    window.open_dialog(cx, move |dialog, window, cx| {
        let state = window.use_keyed_state(key.clone(), cx, |window, cx| ExportState {
            source: ExportSource::Current,
            name: cx.new(|cx| InputState::new(window, cx).default_value(default_name)),
            path: cx.new(|cx| InputState::new(window, cx).default_value(default_path.clone())),
        });
        let name_input = state.read(cx).name.clone();
        let path_input = state.read(cx).path.clone();
        let source_button = source_picker(&state, window, cx);
        let notice = app_notice(window, cx);

        dialog
            .title("导出分流策略")
            .w(px(640.0))
            .centered()
            .entrance(DialogEntrance::Fade)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(
                        Form::new()
                            .label_layout(Axis::Horizontal)
                            .label_width(px(96.0))
                            .children([
                                field().label("导出内容").child(source_button),
                                field()
                                    .label("配置名称")
                                    .child(Input::new(&name_input).aria_label("配置名称")),
                                field()
                                    .label("文件路径")
                                    .child(Input::new(&path_input).aria_label("文件路径")),
                            ]),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(
                                "导出的是明文 YAML，里面有路由规则、规则集、策略组、出口分组和 geo 设置（geo 文件的下载路径也在里面）。节点不会写进去：出口分组靠条件匹配节点名，手工挑的节点、策略组里的单个节点都不导出，对方用自己的节点就能跑。",
                            ),
                    )
                    .children(notice.map(|notice| {
                        Alert::info(SharedString::from("policy-export-notice"), notice)
                            .banner()
                            .on_close(move |_, window, cx| {
                                if let Some(app) = app_entity(window, cx) {
                                    app.update(cx, |app, _| app.policy_presets.notice = None);
                                }
                            })
                    })),
            )
            .footer(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(Button::new("policy-export-cancel").label("取消").on_click(
                        |_, window, cx| {
                            window.defer(cx, |window, cx| window.close_dialog(cx));
                        },
                    ))
                    .child(
                        Button::new("policy-export-confirm")
                            .primary()
                            .label("导出")
                            .on_click({
                                let state = state.clone();
                                move |_, window, cx| {
                                    let source = state.read(cx).source.clone();
                                    let name = state.read(cx).name.read(cx).value().to_string();
                                    let path = state.read(cx).path.read(cx).value().to_string();
                                    if let Some(app) = app_entity(window, cx) {
                                        app.update(cx, |app, cx| match source {
                                            // A configuration that was saved
                                            // before is written out
                                            // without its nodes.
                                            ExportSource::Preset(name) => {
                                                app.export_policy_preset(name, path, cx);
                                            }
                                            ExportSource::Current => {
                                                app.export_policy_config(name, path, cx);
                                            }
                                        });
                                    }
                                    window.defer(cx, |window, cx| window.close_dialog(cx));
                                }
                            }),
                    ),
            )
    });
}

/// Opens the policy management dialog.
pub fn open_management_dialog(window: &mut Window, cx: &mut gpui_kit::App) {
    let key = SharedString::from("policy-management-dialog");
    window.open_dialog(cx, move |dialog, window, cx| {
        let state = window.use_keyed_state(key.clone(), cx, |window, cx| ManagementState {
            name: cx.new(|cx| InputState::new(window, cx).default_value("")),
        });
        let name_input = state.read(cx).name.clone();
        let presets = app_presets(window, cx);
        let notice = app_notice(window, cx);
        let error = app_error(window, cx);
        let geo = current_geo(cx);
        let dns = current_dns(cx);

        dialog
            .title("分流策略管理")
            .w(px(720.0))
            .centered()
            .entrance(DialogEntrance::Fade)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                Input::new(&name_input)
                                    .aria_label("新配置名称")
                                    .flex_1(),
                            )
                            .child(
                                Button::new("policy-management-save")
                                    .small()
                                    .label("保存当前配置")
                                    .on_click({
                                        let state = state.clone();
                                        move |_, window, cx| {
                                            let name =
                                                state.read(cx).name.read(cx).value().to_string();
                                            if let Some(app) = app_entity(window, cx) {
                                                app.update(cx, |app, cx| {
                                                    app.save_current_policy_config(name, cx);
                                                });
                                            }
                                        }
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child("保存当前配置会把现在的路由规则、策略组和出口分组存成一份；应用某一份会替换现在的配置。"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                Button::new("policy-management-import")
                                    .small()
                                    .label("导入")
                                    .on_click(|_, window, cx| {
                                        open_import_dialog(window, cx);
                                    }),
                            )
                            .child(
                                Button::new("policy-management-export")
                                    .small()
                                    .label("导出")
                                    .on_click(|_, window, cx| {
                                        open_export_dialog(window, cx);
                                    }),
                            ),
                    )
                    .child(preset_list(&presets, &geo, &dns, cx))
                    .children(notice.map(|notice| {
                        Alert::info(SharedString::from("policy-management-notice"), notice)
                            .banner()
                            .on_close(move |_, window, cx| {
                                if let Some(app) = app_entity(window, cx) {
                                    app.update(cx, |app, _| app.policy_presets.notice = None);
                                }
                            })
                    }))
                    .children(error.map(|error| {
                        Alert::error(SharedString::from("policy-management-error"), error)
                            .banner()
                            .on_close(move |_, window, cx| {
                                if let Some(app) = app_entity(window, cx) {
                                    app.update(cx, |app, _| app.policy_presets.error = None);
                                }
                            })
                    })),
            )
            .footer(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("policy-management-close")
                            .label("关闭")
                            .on_click(|_, window, cx| {
                                window.defer(cx, |window, cx| window.close_dialog(cx));
                            }),
                    ),
            )
    });
}

/// The picker of what is exported: the configuration that is saved now, or one
/// of the configurations that were saved before.
fn source_picker(
    state: &Entity<ExportState>,
    window: &mut Window,
    cx: &mut gpui_kit::App,
) -> impl IntoElement {
    let current = state.read(cx).source.clone();
    let presets = app_presets(window, cx);
    Button::new("policy-export-source")
        .label(current.label())
        .dropdown_caret(true)
        .dropdown_menu({
            let state = state.clone();
            move |mut menu, _, _| {
                menu = menu.item(
                    PopupMenuItem::new("当前配置")
                        .checked(current == ExportSource::Current)
                        .on_click({
                            let state = state.clone();
                            move |_, _, cx| {
                                state.update(cx, |state, _| {
                                    state.source = ExportSource::Current;
                                });
                            }
                        }),
                );
                for preset in presets.iter() {
                    let name = preset.name.clone();
                    menu = menu.item(
                        PopupMenuItem::new(name.clone())
                            .checked(current == ExportSource::Preset(name.clone()))
                            .on_click({
                                let state = state.clone();
                                move |_, window, cx| {
                                    // The name of the configuration follows the
                                    // one that is exported.
                                    let path = default_path(&name);
                                    state.update(cx, |state, cx| {
                                        state.source = ExportSource::Preset(name.clone());
                                        state.name.update(cx, |input, cx| {
                                            input.set_value(name.clone(), window, cx);
                                        });
                                        state.path.update(cx, |input, cx| {
                                            input.set_value(path.clone(), window, cx);
                                        });
                                        cx.notify();
                                    });
                                }
                            }),
                    );
                }
                menu
            }
        })
}

/// The list of the saved configurations.
fn preset_list(
    presets: &[policy_presets::store::Preset],
    geo: &policy_presets::GeoSettings,
    dns: &policy_presets::DnsSettings,
    cx: &gpui_kit::App,
) -> AnyElement {
    if presets.is_empty() {
        return div()
            .text_sm()
            .text_color(cx.theme().muted_foreground)
            .child("还没有保存过配置。")
            .into_any_element();
    }
    let mut rows = div().flex().flex_col().gap_2();
    for preset in presets {
        let (rules, policies, exits) = preset.counts;
        // The file may want another geo set or another DNS ✓; both make the
        // same policy route differently here ✓.
        let differs =
            !preset.geo.differences(geo).is_empty() || !preset.dns.differences(dns).is_empty();
        let name = preset.name.clone();
        rows = rows.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_3()
                .px_3()
                .py_2()
                .rounded(cx.theme().radius)
                .border_1()
                .border_color(cx.theme().border)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .min_w_0()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .min_w_0()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_semibold()
                                        .truncate()
                                        .child(preset.name.clone()),
                                )
                                // The configuration that comes with the program
                                // ✓ is marked ✓, so it is told apart from the
                                // saved ones ✓.
                                .when(preset.built_in, |this| {
                                    this.child(soft_tag(cx.theme().muted_foreground).child("内置"))
                                }),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(format!(
                                    "{rules} 条规则 · {policies} 个策略组 · {exits} 个出口分组"
                                )),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .when(differs, |this| {
                            this.child(soft_tag(cx.theme().warning).child("设置与现在不同"))
                        })
                        .child(
                            Button::new(SharedString::from(format!("policy-preset-apply-{name}")))
                                .small()
                                .label("应用")
                                .on_click({
                                    let name = name.clone();
                                    move |_, window, cx| {
                                        if let Some(app) = app_entity(window, cx) {
                                            app.update(cx, |app, cx| {
                                                app.apply_policy_preset(name.clone(), cx);
                                            });
                                        }
                                    }
                                }),
                        )
                        // The built-in configuration ✓ has no file ✓, so it
                        // cannot be deleted ✓.
                        .when(!preset.built_in, |this| {
                            this.child(
                                Button::new(SharedString::from(format!(
                                    "policy-preset-delete-{name}"
                                )))
                                .ghost()
                                .small()
                                .label("删除")
                                .on_click({
                                    let name = name.clone();
                                    move |_, window, cx| {
                                        if let Some(app) = app_entity(window, cx) {
                                            app.update(cx, |app, cx| {
                                                app.delete_policy_preset(name.clone(), cx);
                                            });
                                        }
                                    }
                                }),
                            )
                        }),
                ),
        );
    }
    rows.max_h(px(360.))
        .overflow_y_scrollbar()
        .into_any_element()
}

/// The question the import asks when the settings differ.
///
/// The difference is shown with the diff component ✓, and every setting that
/// differs gets a side to keep ✓: the one of the machine or the one of the
/// file ✓ — the geo settings first ✓, the DNS options after them ✓.
fn confirmation_view(pending: &crate::app::PendingImport, cx: &gpui_kit::App) -> AnyElement {
    let mut rows = div().flex().flex_col().gap_2();
    for difference in &pending.differences {
        let choice = choice_of(pending, &difference.path);
        rows = rows.child(merge_row(
            &difference.path,
            &difference.label,
            &difference.current,
            &difference.incoming,
            choice,
            cx,
        ));
    }
    let mut dns_rows = div().flex().flex_col().gap_2();
    for difference in &pending.dns_differences {
        let choice = choice_of(pending, &difference.path);
        dns_rows = dns_rows.child(merge_row(
            &difference.path,
            &difference.label,
            &difference.current,
            &difference.incoming,
            choice,
            cx,
        ));
    }
    div()
        .flex()
        .flex_col()
        .gap_3()
        .child(
            div().text_sm().child(
                "这份配置的 geo 设置或 DNS 分流和现在不一样，导入后规则匹配到的集合、域名问到的 DNS 可能不是同一个结果。",
            ),
        )
        .child(
            div()
                .h(px(200.))
                .w_full()
                .rounded(cx.theme().radius)
                .border_1()
                .border_color(cx.theme().border)
                .overflow_hidden()
                .child(Diff::new(&pending.diff).soft_wrap(true)),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap_2()
                // The rows of a whole DNS section can be many ✓, so they
                // scroll instead of pushing the buttons out of the dialog ✓.
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .max_h(px(260.))
                        .overflow_y_scrollbar()
                        .child(div().text_xs().font_semibold().child("geo 设置：每一项保留哪一边"))
                        .child(rows)
                        .when(!pending.dns_differences.is_empty(), |this| {
                            this.child(
                                div()
                                    .text_xs()
                                    .font_semibold()
                                    .child("DNS 分流：每一项保留哪一边"),
                            )
                            .child(dns_rows)
                        }),
                ),
        )
        .child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(
                    "继续导入只是把配置存进策略管理；上面选了「配置里的」的那些设置会写进 Mihomo 配置。\
                     解析节点地址用的那两条 nameserver 由节点生成，不随文件走，本机沿用自己的。",
                ),
        )
        .into_any_element()
}

/// The side the user keeps for a setting.
fn choice_of(pending: &crate::app::PendingImport, path: &str) -> policy_presets::MergeChoice {
    pending.choices.get(path).copied().unwrap_or_default()
}

/// One setting that differs, with the two sides to pick from.
fn merge_row(
    path: &str,
    label: &str,
    current: &str,
    incoming: &str,
    choice: policy_presets::MergeChoice,
    cx: &gpui_kit::App,
) -> AnyElement {
    let mut sides = div().flex().items_center().gap_1();
    for option in [
        policy_presets::MergeChoice::Current,
        policy_presets::MergeChoice::Incoming,
    ] {
        let path = path.to_string();
        let picked = option == choice;
        sides = sides.child(
            Button::new(SharedString::from(format!(
                "policy-merge-{}-{}",
                path,
                option.label()
            )))
            .small()
            .label(option.label())
            .when(picked, |this| this.primary())
            .on_click({
                let path = path.clone();
                move |_, window, cx| {
                    if let Some(app) = app_entity(window, cx) {
                        app.update(cx, |app, cx| {
                            app.set_geo_choice(path.clone(), option, cx);
                        });
                    }
                }
            }),
        );
    }
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_3()
        .px_3()
        .py_2()
        .rounded(cx.theme().radius)
        .border_1()
        .border_color(cx.theme().border)
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .min_w_0()
                .child(div().text_sm().font_semibold().child(label.to_string()))
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(format!("当前：{current}")),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(format!("配置里的：{incoming}")),
                ),
        )
        .child(sides)
        .into_any_element()
}

/// The import that waits for the user to answer.
fn app_pending(window: &Window, cx: &gpui_kit::App) -> Option<crate::app::PendingImport> {
    let app = app_entity(window, cx)?;
    app.read(cx).policy_presets.pending.clone()
}

/// What the file that was read holds.
fn preview_view(preview: &Preview, cx: &gpui_kit::App) -> AnyElement {
    let (rules, policies, exits) = preview.counts;
    div()
        .flex()
        .flex_col()
        .gap_2()
        .px_3()
        .py_2()
        .rounded(cx.theme().radius)
        .border_1()
        .border_color(cx.theme().border)
        .child(div().text_sm().child(format!(
            "{rules} 条规则 · {policies} 个策略组 · {exits} 个出口分组"
        )))
        .when(
            !preview.differences.is_empty() || !preview.dns_differences.is_empty(),
            |this| {
                this.child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().warning)
                        .child("这份配置的 geo 设置或 DNS 分流和现在不一样，导入时会再问一次。"),
                )
            },
        )
        .into_any_element()
}

/// Reads the file the import dialog points at.
fn read_file(state: &Entity<ImportState>, cx: &mut gpui_kit::App) {
    let path = state.read(cx).path.read(cx).value().to_string();
    let text = match policy_presets::store::read(Path::new(&path)) {
        Ok(text) => text,
        Err(error) => {
            state.update(cx, |state, _| {
                state.preview = None;
                state.error = Some(error);
            });
            return;
        }
    };
    let config = match PolicyConfig::from_yaml(&text) {
        Ok(config) => config,
        Err(error) => {
            state.update(cx, |state, _| {
                state.preview = None;
                state.error = Some(format!("配置文件无法解析：{error}"));
            });
            return;
        }
    };
    let differences = config.geo.differences(&current_geo(cx));
    let dns_differences = config.dns.differences(&current_dns(cx));
    state.update(cx, |state, _| {
        state.preview = Some(Preview {
            counts: config.counts(),
            differences,
            dns_differences,
        });
        state.error = None;
    });
}

/// The path a configuration with this name is written to.
fn default_path(name: &str) -> String {
    let directory = match policy_presets::store::presets_dir() {
        Ok(directory) => directory,
        Err(_) => return String::new(),
    };
    policy_presets::store::path_of(&directory, name)
        .to_string_lossy()
        .to_string()
}

/// The geo settings the rules depend on.
fn current_geo(cx: &gpui_kit::App) -> policy_presets::GeoSettings {
    App::current_geo_settings(cx)
}

/// The DNS settings the routing depends on.
fn current_dns(cx: &gpui_kit::App) -> policy_presets::DnsSettings {
    App::current_dns_settings(cx)
}

/// The saved configurations.
fn app_presets(window: &Window, cx: &gpui_kit::App) -> Vec<policy_presets::store::Preset> {
    let Some(app) = app_entity(window, cx) else {
        return Vec::new();
    };
    app.read(cx).policy_presets.presets.clone()
}

/// What the last action did.
fn app_notice(window: &Window, cx: &gpui_kit::App) -> Option<String> {
    let app = app_entity(window, cx)?;
    app.read(cx).policy_presets.notice.clone()
}

/// Why the last action failed.
fn app_error(window: &Window, cx: &gpui_kit::App) -> Option<String> {
    let app = app_entity(window, cx)?;
    app.read(cx).policy_presets.error.clone()
}
