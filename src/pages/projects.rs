use gpui_kit::base::StyledExt as _;
use gpui_kit::component::group_box::{GroupBox, GroupBoxVariant, GroupBoxVariants as _};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;

use crate::app::App;

/// Page ID: page.projects
/// Aliases: 项目管理页, 项目列表, 项目页面
pub fn render(cx: &mut Context<App>) -> Div {
    let theme = cx.theme();
    div()
        .size_full()
        .p_6()
        .flex()
        .flex_col()
        .gap_4()
        .child(div().text_xl().font_semibold().child("项目管理"))
        .child(
            div()
                .text_sm()
                .text_color(theme.muted_foreground)
                .child("这里维护项目列表、创建流程、项目详情和项目级操作。"),
        )
        .child(
            GroupBox::new()
                .with_variant(GroupBoxVariant::Fill)
                .title("项目")
                .child("项目页面示例。后续可拆分为项目列表、项目详情和项目设置子模块。"),
        )
}
