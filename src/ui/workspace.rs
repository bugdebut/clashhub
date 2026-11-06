use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;

use crate::{
    app::App,
    pages::{self, Page},
};

/// Region ID: shell.workspace
/// Aliases: 工作区, 内容区, 主内容区
/// This is a page host only; individual page source is under `src/pages/`.
pub fn render(current_page: Page, app: &App, window: &mut Window, cx: &mut Context<App>) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .bg(cx.theme().background)
        .child(pages::render(current_page, app, window, cx))
}
