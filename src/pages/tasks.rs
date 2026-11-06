use gpui_kit::base::StyledExt as _;
use gpui_kit::component::group_box::{GroupBox, GroupBoxVariant, GroupBoxVariants as _};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;

use crate::app::App;

/// Page ID: page.tasks
/// Aliases: 任务中心页, 任务列表, Agent 任务
pub fn render(cx: &mut Context<App>) -> Div {
    let theme = cx.theme();
    div()
        .size_full()
        .p_6()
        .flex()
        .flex_col()
        .gap_4()
        .child(div().text_xl().font_semibold().child("任务中心"))
        .child(
            div()
                .text_sm()
                .text_color(theme.muted_foreground)
                .child("集中查看规划、设计、编码、测试和文档阶段的任务进度。"),
        )
        .child(
            GroupBox::new()
                .with_variant(GroupBoxVariant::Fill)
                .title("任务")
                .child("任务页面示例。Agent 执行引擎和阶段状态机可在 features/agent_workflow/ 中实现。"),
        )
}
