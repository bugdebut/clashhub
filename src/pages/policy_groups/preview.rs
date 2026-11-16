//! The card that follows the pointer while a group is dragged.
//!
//! The exit groups and the policy groups are dragged the same way ✓, so the
//! card that follows the pointer lives here ✓ and both use it ✓.

use gpui_kit::base::StyledExt as _;
use gpui_kit::component::tag::Tag;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::pages::components::icon_picker::{group_icon_sized, GROUP_ICON_SIZE};

/// The card that follows the pointer while a group is dragged.
///
/// The whole card follows the pointer ✓, so the reader sees what is being
/// moved ✓.
///
/// The colour of the text is said out loud ✓: the card is drawn in a window of
/// its own ✓, where the text would have no colour of its own ✓, so in the
/// dark themes it would not be seen ✓.
pub struct GroupDragPreview {
    /// The name of the group.
    pub name: String,
    /// The address of the icon of the group, when it has one.
    pub icon: Option<String>,
    /// The type of the group, e.g. `手动选择`.
    pub kind: String,
    /// The node the group has picked, when the core says one.
    pub picked: Option<String>,
    /// How many nodes the group holds.
    pub count: Option<usize>,
}

impl Render for GroupDragPreview {
    fn render(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<GroupDragPreview>,
    ) -> impl IntoElement {
        div()
            .w(px(360.0))
            .flex()
            .flex_col()
            .gap_2()
            .p_4()
            .rounded(cx.theme().radius)
            .border_1()
            .border_color(cx.theme().primary)
            .bg(cx.theme().background)
            .shadow_lg()
            .text_color(cx.theme().foreground)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .min_w_0()
                    .child(
                        match group_icon_sized(self.icon.as_deref(), GROUP_ICON_SIZE, cx) {
                            Some(icon) => icon,
                            // A group without an icon keeps the place of one,
                            // so the names of the cards line up.
                            None => div()
                                .size(px(GROUP_ICON_SIZE))
                                .flex_shrink_0()
                                .into_any_element(),
                        },
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .min_w_0()
                            .child(
                                div()
                                    .text_lg()
                                    .font_semibold()
                                    .truncate()
                                    .child(self.name.clone()),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .flex_wrap()
                                    .min_w_0()
                                    .child(Tag::primary().outline().child(self.kind.clone()))
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(cx.theme().muted_foreground)
                                            .truncate()
                                            .child(
                                                self.picked
                                                    .clone()
                                                    .unwrap_or_else(|| "未选择节点".to_string()),
                                            ),
                                    )
                                    .when_some(self.count, |this, count| {
                                        this.child(
                                            Tag::secondary().child(format!("{count} 个节点")),
                                        )
                                    }),
                            ),
                    ),
            )
    }
}
