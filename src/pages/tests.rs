use gpui_kit::*;

use crate::app::App;

/// Page ID: page.tests
pub fn render(cx: &mut Context<App>) -> Div {
    super::empty::render("测试", "网络测试功能尚未实现。", cx)
}
