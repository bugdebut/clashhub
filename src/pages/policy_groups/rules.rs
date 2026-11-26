//! The routing rules of the 分流策略 page.
//!
//! A rule matches a request and sends it to a policy group. The rules are
//! tried from the top down, so the order the user arranges them in is the
//! order they are tried in. See <https://wiki.metacubex.one/config/rules/>.

use gpui_kit::base::StyledExt as _;
use gpui_kit::component::alert::Alert;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::dialog::DialogEntrance;
use gpui_kit::component::empty::{Empty, EmptyDescription, EmptyHeader, EmptyTitle};
use gpui_kit::component::form::{field, Form};
use gpui_kit::component::input::{Input, InputState, Textarea, TextareaState};
use gpui_kit::component::list::ListState;
use gpui_kit::component::menu::{ContextMenuExt as _, DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::searchable_list::{
    SearchableListDelegate as _, SearchableListItem, SearchableVec,
};
use gpui_kit::component::select::{Select, SelectEvent, SelectGroup, SelectState};
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, WindowExt as _};
use gpui_kit::prelude::{
    FluentBuilder as _, InteractiveElement as _, StatefulInteractiveElement as _,
};
use gpui_kit::*;

use crate::app::{App, RuntimeCheck};
use crate::features::node_groups::{FALLBACK_EXIT_ID, FALLBACK_EXIT_NAME};
use crate::features::routing_rules::{
    self, RoutingRule, RuleGroup, RuleKind, RuleSet, RuleSetBehavior, RuleSetFormat, RuleSetKind,
};
use crate::pages::components::node_card::soft_tag;
use crate::pages::policy_groups::rule_set_names;
use crate::pages::settings::app_entity;

/// The drag payload of a rule card.
struct RuleDrag {
    id: String,
}

/// The card that follows the pointer while a rule is dragged.
struct RuleDragPreview {
    text: String,
}

impl Render for RuleDragPreview {
    fn render(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<RuleDragPreview>,
    ) -> impl IntoElement {
        div()
            .px_3()
            .py_2()
            .rounded(cx.theme().radius)
            .border_1()
            .border_color(cx.theme().primary)
            .bg(cx.theme().background)
            .text_sm()
            // The colour of the text is said out loud ✓: the card is drawn in
            // a window of its own ✓, where the text would have no colour of
            // its own ✓, so in the dark themes it would not be seen ✓.
            .text_color(cx.theme().foreground)
            .child(self.text.clone())
    }
}

/// The routing rules tab: the rules and the button that starts a new one.
pub fn render(app: &App, window: &mut Window, cx: &mut Context<App>) -> Div {
    div()
        .size_full()
        .flex()
        .flex_col()
        .children(app.routing_rules.error.iter().map(|error| {
            Alert::error(SharedString::from("routing-rule-error"), error.clone())
                .banner()
                .on_close(|_, window, cx| {
                    if let Some(app) = app_entity(window, cx) {
                        app.update(cx, |app, _| app.routing_rules.error = None);
                    }
                })
        }))
        .child(page_header(cx))
        .child(rule_list(app, window, cx))
}

/// The header with the button that starts a new rule.
fn page_header(cx: &mut Context<App>) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_3()
        .px_4()
        .py_3()
        .child(
            div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child("规则从上到下匹配，排在前面的优先级更高。"),
        )
        .child(
            Button::new("routing-rule-create")
                .primary()
                .small()
                .label("新建规则")
                .on_click(|_, window: &mut Window, cx: &mut gpui_kit::App| {
                    open_rule_dialog(window, cx, None);
                }),
        )
}

/// The list of rules, or the empty state.
fn rule_list(app: &App, window: &mut Window, cx: &mut Context<App>) -> AnyElement {
    let rules = app.routing_rules.rules.clone();
    if rules.is_empty() {
        return div()
            .flex_1()
            .size_full()
            .child(
                Empty::new().header(
                    EmptyHeader::new()
                        .title(EmptyTitle::new().child("还没有路由规则"))
                        .description(
                            EmptyDescription::new()
                                .child("新建一条规则，把匹配到的流量分流到策略组。"),
                        ),
                ),
            )
            .into_any_element();
    }
    div()
        .flex_1()
        .min_h_0()
        .overflow_y_scrollbar()
        .p_4()
        .flex()
        .flex_col()
        .gap_3()
        .children(
            rules
                .iter()
                .enumerate()
                .map(|(index, rule)| rule_card(app, rule, index, window, cx)),
        )
        .into_any_element()
}

/// One rule: what it matches and where the traffic goes.
fn rule_card(
    app: &App,
    rule: &RoutingRule,
    index: usize,
    _window: &mut Window,
    cx: &mut Context<App>,
) -> AnyElement {
    // How many rules there are ✓, so the card knows how far it can go ✓.
    let count = app.routing_rules.rules.len();
    let edit_rule = rule.clone();
    let delete_id = rule.id.clone();
    let toggle_id = rule.id.clone();
    let drag_id = rule.id.clone();
    let drag_text = rule_text(app, rule);
    let enabled = rule.enabled;

    // The line that shows where the dragged card goes ✓.
    let insertion = super::insertion_line(
        index,
        app.routing_rules.drag_target,
        app.routing_rules.drag_index,
    );
    div()
        .id(SharedString::from(format!("routing-rule-card-{}", rule.id)))
        .flex()
        .flex_col()
        .gap_2()
        .p_4()
        .rounded(cx.theme().radius)
        .border_1()
        .border_color(cx.theme().border)
        .when_some(insertion, |this, insertion| {
            this.child(super::insertion_bar(insertion, cx))
        })
        .bg(cx.theme().background)
        .opacity(if enabled { 1.0 } else { 0.55 })
        .on_drag(
            RuleDrag {
                id: drag_id.clone(),
            },
            move |_drag, _offset, _window, cx| {
                cx.new(|_| RuleDragPreview {
                    text: drag_text.clone(),
                })
            },
        )
        .on_drag_move(move |event: &DragMoveEvent<RuleDrag>, window, cx| {
            let position = event.event.position;
            let bounds = event.bounds;
            // Only the card under the pointer says where the drop goes ✓:
            // the kernel tells every card about the move ✓. The gap around
            // the card belongs to it ✓, so the pointer can be in the gap ✓.
            let top = bounds.origin.y - px(super::CARD_GAP);
            let bottom = bounds.origin.y + bounds.size.height + px(super::CARD_GAP);
            if position.y < top || position.y >= bottom {
                return;
            }
            let Some(drag) = event.dragged_item().downcast_ref::<RuleDrag>() else {
                return;
            };
            if let Some(app) = app_entity(window, &*cx) {
                app.update(cx, |app, _| {
                    let Some(dragged) = app
                        .routing_rules
                        .rules
                        .iter()
                        .position(|rule| rule.id == drag.id)
                    else {
                        return;
                    };
                    // The dragged card itself ✓: dropping it where it is
                    // changes nothing ✓.
                    if drag.id == drag_id {
                        app.routing_rules.drag_target = Some(dragged);
                        app.routing_rules.drag_index = Some(dragged);
                        return;
                    }
                    // The pointer in the upper half of the card means the
                    // dragged card goes before it ✓, in the lower half after
                    // it ✓.
                    let before = position.y < bounds.origin.y + bounds.size.height / 2.0;
                    let target = super::drop_index(index, dragged, before, count);
                    app.routing_rules.drag_target = Some(target);
                    app.routing_rules.drag_index = Some(dragged);
                });
            }
        })
        .on_drop(move |drag: &RuleDrag, window, cx| {
            let target =
                app_entity(window, &*cx).and_then(|app| app.read(cx).routing_rules.drag_target);
            if let Some(app) = app_entity(window, &*cx) {
                app.update(cx, |app, cx| {
                    if let Some(target) = target {
                        app.move_routing_rule(&drag.id, target, cx);
                    }
                    app.routing_rules.drag_target = None;
                    app.routing_rules.drag_index = None;
                });
            }
        })
        .context_menu(move |menu, _, _| {
            menu.item(PopupMenuItem::new("编辑规则").on_click({
                let edit_rule = edit_rule.clone();
                move |_, window, cx| {
                    open_rule_dialog(window, cx, Some(edit_rule.clone()));
                }
            }))
            .item(
                PopupMenuItem::new(if enabled {
                    "停用规则"
                } else {
                    "启用规则"
                })
                .on_click({
                    let toggle_id = toggle_id.clone();
                    let enabled = !enabled;
                    move |_, window, cx| {
                        if let Some(app) = app_entity(window, &*cx) {
                            app.update(cx, |app, cx| {
                                app.set_routing_rule_enabled(&toggle_id, enabled, cx);
                            });
                        }
                    }
                }),
            )
            .item(PopupMenuItem::separator())
            .item(PopupMenuItem::new("删除规则").on_click({
                let delete_id = delete_id.clone();
                move |_, window, cx| {
                    if let Some(app) = app_entity(window, &*cx) {
                        app.update(cx, |app, cx| app.delete_routing_rule(&delete_id, cx));
                    }
                }
            }))
        })
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .min_w_0()
                .child(Tag::secondary().child(rule.kind.config_name()))
                .child(div().text_sm().font_semibold().truncate().child(
                    if rule.kind.needs_value() {
                        rule.value.clone()
                    } else {
                        "匹配所有请求".to_string()
                    },
                ))
                .child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child("→"),
                )
                .child(div().text_sm().truncate().child(target_name(app, rule)))
                .child(if enabled {
                    soft_tag(cx.theme().success).child("已启用")
                } else {
                    soft_tag(cx.theme().muted_foreground).child("已停用")
                }),
        )
        .when(
            rule.is_catch_all() && index + 1 < app.routing_rules.rules.len(),
            |this| {
                this.child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().warning)
                        .child("这条规则匹配所有请求，后面的规则不会生效。"),
                )
            },
        )
        .into_any_element()
}

/// The rule as one line of text, for the drag preview.
fn rule_text(app: &App, rule: &RoutingRule) -> String {
    let content = if rule.kind.needs_value() {
        rule.value.clone()
    } else {
        String::new()
    };
    if content.is_empty() {
        format!("{} → {}", rule.kind.config_name(), target_name(app, rule))
    } else {
        format!(
            "{} {} → {}",
            rule.kind.config_name(),
            content,
            target_name(app, rule)
        )
    }
}

/// The name of the group the rule sends its traffic to.
fn target_name(app: &App, rule: &RoutingRule) -> String {
    if rule.target == routing_rules::DIRECT {
        return routing_rules::DIRECT.to_string();
    }
    if rule.target == routing_rules::REJECT {
        return routing_rules::REJECT.to_string();
    }
    if rule.target == FALLBACK_EXIT_ID {
        return FALLBACK_EXIT_NAME.to_string();
    }
    app.policy_groups
        .groups
        .iter()
        .find(|group| group.id == rule.target)
        .map(|group| group.name.clone())
        .unwrap_or_else(|| "已删除的策略组".to_string())
}

/// One rule kind as the picker shows it.
#[derive(Clone)]
struct RuleKindItem {
    kind: RuleKind,
}

impl SearchableListItem for RuleKindItem {
    type Value = RuleKind;

    fn title(&self) -> SharedString {
        self.kind.label().into()
    }

    fn value(&self) -> &Self::Value {
        &self.kind
    }

    /// The search matches the Chinese label, the name the core knows the kind
    /// by (`IP-ASN`) and the group the kind is in.
    fn matches(&self, query: &str) -> bool {
        let query = query.trim().to_lowercase();
        if query.is_empty() {
            return true;
        }
        self.kind
            .search_texts()
            .iter()
            .any(|text| text.to_lowercase().contains(&query))
    }
}

/// The kinds the picker offers, grouped by what they match.
type RuleKindDelegate = SearchableVec<SelectGroup<RuleKindItem>>;

/// The kinds the picker offers, in groups.
fn rule_kind_delegate() -> RuleKindDelegate {
    let groups: Vec<SelectGroup<RuleKindItem>> = RuleGroup::ALL
        .iter()
        .map(|group| {
            SelectGroup::new(group.label()).items(
                RuleKind::ALL
                    .iter()
                    .copied()
                    .filter(|kind| kind.group() == *group)
                    .map(|kind| RuleKindItem { kind }),
            )
        })
        .collect();
    SearchableVec::new(groups)
}

/// The state of the rule editor dialog.
struct RuleEditorState {
    /// The rule being edited; a new rule has no id of its own yet.
    id: String,
    /// What the rule matches.
    kind: RuleKind,
    /// The picker for the kind: a searchable list of the kinds, grouped by
    /// what they match.
    kind_select: Entity<SelectState<RuleKindDelegate>>,
    /// The content the rule matches.
    value: Entity<InputState>,
    /// The names of the rule sets that are in use, offered under the field
    /// that names one ✓.
    rule_set_names: Entity<ListState<rule_set_names::RuleSetNames>>,
    /// Where the rule set of the rule comes from.
    rule_set_kind: RuleSetKind,
    /// What the entries of the rule set are.
    rule_set_behavior: RuleSetBehavior,
    /// The format of the file of the rule set.
    rule_set_format: RuleSetFormat,
    /// The address the rule set is downloaded from.
    rule_set_url: Entity<InputState>,
    /// How often the rule set is updated, in seconds.
    rule_set_interval: Entity<InputState>,
    /// Where the file of the rule set is kept.
    rule_set_path: Entity<InputState>,
    /// The content of the rule set, when it is written in the rule itself.
    rule_set_payload: Entity<TextareaState>,
    /// Whether the rule does not resolve the domain before it matches.
    no_resolve: bool,
    /// Whether the rule matches the source address instead of the target one.
    src: bool,
    /// The proxy group the matched traffic goes to.
    target: String,
    /// The targets the picker offers: the policy groups, the built-in group and
    /// the core's own `DIRECT` and `REJECT`.
    targets: Vec<(String, String)>,
    /// Why the rule could not be saved.
    error: Option<String>,
    /// Whether the core is checking the rule.
    checking: bool,
    /// Keeps the picker listening for the kind the user picks.
    _subscription: Subscription,
}

impl RuleEditorState {
    /// The rule the dialog describes.
    fn rule(&self, cx: &gpui_kit::App) -> RoutingRule {
        let rule_set = RuleSet {
            kind: self.rule_set_kind,
            url: self.rule_set_url.read(cx).value().trim().to_string(),
            behavior: self.rule_set_behavior,
            format: self.rule_set_format,
            interval: self
                .rule_set_interval
                .read(cx)
                .value()
                .trim()
                .parse()
                .unwrap_or_default(),
            path: self.rule_set_path.read(cx).value().trim().to_string(),
            payload: self.rule_set_payload.read(cx).value().to_string(),
        };
        RoutingRule {
            no_resolve: self.no_resolve,
            src: self.src,
            rule_set: (self.kind == RuleKind::RuleSet).then_some(rule_set),
            id: self.id.clone(),
            kind: self.kind,
            value: self.value.read(cx).value().trim().to_string(),
            target: self.target.clone(),
            enabled: true,
            position: 0,
        }
    }
}

/// Opens the rule editor. `rule` is `None` for a new rule.
pub(crate) fn open_rule_dialog(
    window: &mut Window,
    cx: &mut gpui_kit::App,
    rule: Option<RoutingRule>,
) {
    // A new rule has no id of its own yet, so the dialog knows it is new.
    let is_new = rule.is_none();
    let target = rule.unwrap_or_else(|| RoutingRule::new(RuleKind::DomainSuffix, String::new()));
    let key = SharedString::from(format!("routing-rule-editor-{}", target.id));
    let id = target.id.clone();
    let kind = target.kind;
    let value = target.value.clone();
    let rule_target = target.target.clone();
    let no_resolve = target.no_resolve;
    let src = target.src;
    // The settings of the rule set the rule points at.
    let rule_set = target.rule_set.clone().unwrap_or_default();

    // The picker offers the policy groups that exist right now.
    let targets = read_targets(window, cx);
    // The names of the rule sets that are in use ✓ are offered under the
    // field that names one ✓.
    let rule_set_names = rule_set_names::read_names(window, cx);

    window.open_dialog(cx, move |dialog, window, cx| {
        let state = window.use_keyed_state(key.clone(), cx, |window, cx| {
            let value = value.clone();
            // The picker starts on the kind the rule already has.
            let delegate = rule_kind_delegate();
            let selected = delegate.position(&kind);
            let kind_select =
                cx.new(|cx| SelectState::new(delegate, selected, window, cx).searchable(true));
            let _subscription = cx.subscribe(
                &kind_select,
                |state: &mut RuleEditorState, _, event: &SelectEvent<RuleKindDelegate>, cx| {
                    if let SelectEvent::Confirm(Some(kind)) = event {
                        state.kind = *kind;
                        cx.notify();
                    }
                },
            );
            let url = rule_set.url.clone();
            let interval = rule_set.interval.to_string();
            let path = rule_set.path.clone();
            let payload = rule_set.payload.clone();
            let value = cx.new(|cx| InputState::new(window, cx).default_value(value));
            let names = rule_set_names.clone();
            let rule_set_names = cx.new(|cx| {
                ListState::new(
                    rule_set_names::RuleSetNames::new(names, value.clone()),
                    window,
                    cx,
                )
            });
            RuleEditorState {
                id: id.clone(),
                kind,
                kind_select,
                value,
                rule_set_names,
                rule_set_kind: rule_set.kind,
                rule_set_behavior: rule_set.behavior,
                rule_set_format: rule_set.format,
                rule_set_url: cx.new(|cx| InputState::new(window, cx).default_value(url)),
                rule_set_interval: cx.new(|cx| InputState::new(window, cx).default_value(interval)),
                rule_set_path: cx.new(|cx| InputState::new(window, cx).default_value(path)),
                rule_set_payload: cx
                    .new(|cx| TextareaState::new(window, cx).default_value(payload)),
                no_resolve,
                src,
                target: rule_target.clone(),
                targets: targets.clone(),
                error: None,
                checking: false,
                _subscription,
            }
        });

        let error = state.read(cx).error.clone();
        // The state for the close button of the alert ✓, so the alert can be
        // closed without taking the state of the dialog away ✓.
        let close_state = state.clone();
        let kind_select = state.read(cx).kind_select.clone();
        let kind = state.read(cx).kind;
        let value_input = state.read(cx).value.clone();
        // The name of a rule set is the content of the rule ✓, so two rules
        // with the same content ✓ point at the same set ✓.
        let name_taken = {
            let name = value_input.read(cx).value().trim().to_string();
            let id = state.read(cx).id.clone();
            !name.is_empty()
                && app_entity(window, cx)
                    .map(|app| {
                        let app = app.read(cx);
                        app.routing_rules.rules.iter().any(|rule| {
                            rule.id != id
                                && rule.kind == RuleKind::RuleSet
                                && rule.value.trim() == name
                        })
                    })
                    .unwrap_or(false)
        };
        let no_resolve = state.read(cx).no_resolve;
        let src = state.read(cx).src;
        let target_button = target_picker(&state, cx);
        // The settings of the rule set ✓, which a rule of the kind 规则集
        // points at ✓.
        let rule_set_fields = rule_set_fields(&state, cx);

        dialog
            .title(if is_new {
                "新建规则"
            } else {
                "编辑规则"
            })
            .w(px(620.0))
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
                                field().label("规则类型").child(
                                    Select::new(&kind_select)
                                        .search_placeholder("搜索类型")
                                        .accessibility_label("规则类型")
                                        .w_full(),
                                ),
                                field().label("目标策略组").child(target_button),
                            ]),
                    )
                    .when(kind.needs_value(), |this| {
                        this.child(
                            Form::new()
                                .label_layout(Axis::Horizontal)
                                .label_width(px(96.0))
                                .children([field()
                                    .label("匹配内容")
                                    .child({
                                        // The names of the rule sets that are
                                        // in use ✓ are offered under the field
                                        // ✓, so the user picks one ✓ instead
                                        // of typing the name exactly ✓.
                                        let input =
                                            Input::new(&value_input).aria_label("匹配内容");
                                        if kind == RuleKind::RuleSet {
                                            let names =
                                                state.read(cx).rule_set_names.clone();
                                            input.list(&names)
                                        } else {
                                            input
                                        }
                                    })]),
                        )
                            // Two rules with the same name point at the same
                            // set ✓, so the runtime writes it once ✓.
                            .when(kind == RuleKind::RuleSet && name_taken, |this| {
                                this.child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().warning)
                                        .child("已经有别的规则用这个名字了：它们指着同一个规则集，内核只存一份。"),
                                )
                            })
                    })
                    .when(kind == RuleKind::RuleSet, |this| {
                        this.child(rule_set_fields)
                    })
                    .when(kind.is_target_address(), |this| {
                        this.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_2()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child("附加参数"),
                                )
                                .child(
                                    Form::new()
                                        .label_layout(Axis::Horizontal)
                                        .label_width(px(96.0))
                                        .children([
                                            field().label("不解析域名").child(
                                                Checkbox::new("routing-rule-no-resolve")
                                                    .checked(no_resolve)
                                                    .accessibility_label("不解析域名")
                                                    .on_click({
                                                        let state = state.clone();
                                                        move |checked, _, cx| {
                                                            state.update(cx, |state, cx| {
                                                                state.no_resolve = *checked;
                                                                cx.notify();
                                                            });
                                                        }
                                                    }),
                                            ),
                                            field().label("匹配来源 IP").child(
                                                Checkbox::new("routing-rule-src")
                                                    .checked(src)
                                                    .accessibility_label("匹配来源 IP")
                                                    .on_click({
                                                        let state = state.clone();
                                                        move |checked, _, cx| {
                                                            state.update(cx, |state, cx| {
                                                                state.src = *checked;
                                                                // The core turns the
                                                                // no-resolve on with
                                                                // the src ✓.
                                                                if *checked {
                                                                    state.no_resolve = true;
                                                                }
                                                                cx.notify();
                                                            });
                                                        }
                                                    }),
                                            ),
                                        ]),
                                ),
                        )
                    })
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(kind.value_hint()),
                    )
                    .children(error.map(|error| {
                        Alert::error(SharedString::from("routing-rule-editor-error"), error)
                            .banner()
                            .on_close(move |_, _, cx| {
                                close_state.update(cx, |state, _| state.error = None);
                            })
                    })),
            )
            .footer(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("routing-rule-editor-cancel")
                            .label("取消")
                            .on_click(|_, window, cx| {
                                window.defer(cx, |window, cx| window.close_dialog(cx));
                            }),
                    )
                    .child(
                        Button::new("routing-rule-editor-save")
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
                                    let rule = state.read(cx).rule(cx);
                                    match routing_rules::validate(&rule) {
                                        Ok(()) => {
                                            let state = state.clone();
                                            // The core checks the change before it
                                            // is written, so the dialog waits.
                                            state.update(cx, |state, _| {
                                                state.checking = true;
                                                state.error = None;
                                            });
                                            // The dialog is closed when the check
                                            // passed, so the window is needed
                                            // after the check is done.
                                            let handle = window.window_handle();
                                            if let Some(app) = app_entity(window, cx) {
                                                app.update(cx, |app, cx| {
                                                    app.save_routing_rule(
                                                        rule,
                                                        move |cx, result| match result {
                                                            RuntimeCheck::Saved => {
                                                                let _ = handle.update(
                                                                    cx,
                                                                    |_, window, cx| {
                                                                        window.close_dialog(cx)
                                                                    },
                                                                );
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
                                        Err(reason) => {
                                            state.update(cx, |state, _| {
                                                state.error = Some(reason);
                                            });
                                        }
                                    }
                                }
                            }),
                    ),
            )
    });
}

/// The targets the picker offers: the policy groups, the built-in exit group
/// 漏网之鱼 and the core's own `DIRECT` and `REJECT`.
fn read_targets(window: &mut Window, cx: &mut gpui_kit::App) -> Vec<(String, String)> {
    let Some(app) = app_entity(window, cx) else {
        return Vec::new();
    };
    let app = app.read(cx);
    let mut targets: Vec<(String, String)> = app
        .policy_groups
        .groups
        .iter()
        .map(|group| (group.id.clone(), group.name.clone()))
        .collect();
    targets.push((FALLBACK_EXIT_ID.to_string(), FALLBACK_EXIT_NAME.to_string()));
    targets.push((
        routing_rules::DIRECT.to_string(),
        routing_rules::DIRECT.to_string(),
    ));
    targets.push((
        routing_rules::REJECT.to_string(),
        routing_rules::REJECT.to_string(),
    ));
    targets
}

/// The settings of the rule set a rule points at.
///
/// The rule set is a part of the rule ✓, so its settings are edited here ✓:
/// where it comes from ✓, what is in it ✓, how often it is updated ✓.
fn rule_set_fields(state: &Entity<RuleEditorState>, cx: &mut gpui_kit::App) -> impl IntoElement {
    let kind = state.read(cx).rule_set_kind;
    let url = state.read(cx).rule_set_url.clone();
    let interval = state.read(cx).rule_set_interval.clone();
    let path = state.read(cx).rule_set_path.clone();
    let payload = state.read(cx).rule_set_payload.clone();
    let kind_button = rule_set_kind_picker(state, cx);
    let behavior_button = rule_set_behavior_picker(state, cx);
    let format_button = rule_set_format_picker(state, cx);

    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child("规则集"),
        )
        .child(
            Form::new()
                .label_layout(Axis::Horizontal)
                .label_width(px(96.0))
                .children([
                    field().label("类型").child(kind_button),
                    field().label("行为").child(behavior_button),
                    field().label("格式").child(format_button),
                ]),
        )
        .when(kind.needs_url(), |this| {
            this.child(
                Form::new()
                    .label_layout(Axis::Horizontal)
                    .label_width(px(96.0))
                    .children([field()
                        .label("下载地址")
                        .child(Input::new(&url).aria_label("规则集的下载地址").w_full())]),
            )
        })
        .child(
            Form::new()
                .label_layout(Axis::Horizontal)
                .label_width(px(96.0))
                .children([
                    field().label("更新间隔").child(
                        Input::new(&interval)
                            .aria_label("规则集的更新间隔")
                            .w_full(),
                    ),
                    field()
                        .label("路径")
                        .child(Input::new(&path).aria_label("规则集的路径").w_full()),
                ]),
        )
        .when(kind == RuleSetKind::Inline, |this| {
            this.child(
                Form::new()
                    .label_layout(Axis::Horizontal)
                    .label_width(px(96.0))
                    .children([field().label("内容").child(
                        Textarea::new(&payload)
                            .aria_label("规则集的内容")
                            .w_full()
                            .h(px(120.)),
                    )]),
            )
        })
}

/// A button that picks one of the options of a list.
fn option_button(
    id: &'static str,
    label: String,
    options: Vec<(&'static str, bool)>,
    state: Entity<RuleEditorState>,
    pick: fn(&mut RuleEditorState, usize),
) -> impl IntoElement {
    Button::new(id)
        .label(label)
        .dropdown_caret(true)
        .dropdown_menu(move |mut menu, _, _| {
            for (index, (name, checked)) in options.iter().enumerate() {
                let state = state.clone();
                menu = menu.item(PopupMenuItem::new(*name).checked(*checked).on_click(
                    move |_, _, cx| {
                        state.update(cx, |state, _| pick(state, index));
                    },
                ));
            }
            menu
        })
}

/// The picker for where the rule set comes from.
fn rule_set_kind_picker(
    state: &Entity<RuleEditorState>,
    cx: &mut gpui_kit::App,
) -> impl IntoElement {
    let kind = state.read(cx).rule_set_kind;
    let options: Vec<(&'static str, bool)> = RuleSetKind::ALL
        .iter()
        .map(|option| (option.label(), *option == kind))
        .collect();
    option_button(
        "routing-rule-set-kind",
        kind.label().to_string(),
        options,
        state.clone(),
        |state, index| state.rule_set_kind = RuleSetKind::ALL[index],
    )
}

/// The picker for what the entries of the rule set are.
fn rule_set_behavior_picker(
    state: &Entity<RuleEditorState>,
    cx: &mut gpui_kit::App,
) -> impl IntoElement {
    let behavior = state.read(cx).rule_set_behavior;
    let options: Vec<(&'static str, bool)> = RuleSetBehavior::ALL
        .iter()
        .map(|option| (option.label(), *option == behavior))
        .collect();
    option_button(
        "routing-rule-set-behavior",
        behavior.label().to_string(),
        options,
        state.clone(),
        |state, index| state.rule_set_behavior = RuleSetBehavior::ALL[index],
    )
}

/// The picker for the format of the file of the rule set.
fn rule_set_format_picker(
    state: &Entity<RuleEditorState>,
    cx: &mut gpui_kit::App,
) -> impl IntoElement {
    let format = state.read(cx).rule_set_format;
    let options: Vec<(&'static str, bool)> = RuleSetFormat::ALL
        .iter()
        .map(|option| (option.label(), *option == format))
        .collect();
    option_button(
        "routing-rule-set-format",
        format.label().to_string(),
        options,
        state.clone(),
        |state, index| state.rule_set_format = RuleSetFormat::ALL[index],
    )
}

/// The picker for the group the matched traffic goes to.
fn target_picker(state: &Entity<RuleEditorState>, cx: &mut gpui_kit::App) -> impl IntoElement {
    let current = state.read(cx).target.clone();
    let targets = state.read(cx).targets.clone();
    let label = targets
        .iter()
        .find(|(id, _)| *id == current)
        .map(|(_, name)| name.clone())
        .unwrap_or_else(|| "请选择".to_string());
    Button::new("routing-rule-target")
        .label(label)
        .dropdown_caret(true)
        .dropdown_menu({
            let state = state.clone();
            let current = current.clone();
            move |mut menu, _, _| {
                for (id, name) in targets.clone() {
                    let checked = id == current;
                    let state = state.clone();
                    let id = id.clone();
                    menu = menu.item(PopupMenuItem::new(name).checked(checked).on_click(
                        move |_, _, cx| {
                            state.update(cx, |state, _| state.target = id.clone());
                        },
                    ));
                }
                menu
            }
        })
}
