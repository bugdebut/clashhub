use gpui_kit::*;

use crate::app::App;

/// Page ID: page.rules
pub fn render(cx: &mut Context<App>) -> Div {
    crate::pages::empty::render("规则配置", "暂无可配置项。", cx)
}
