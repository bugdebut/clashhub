use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;

use super::{main_menu, status_bar};
use crate::{
    app::App,
    pages::{self, Page},
};

/// Region ID: shell.workspace
/// Aliases: 工作区, 内容区, 主内容区
/// This is a page host only; individual page source is under `src/pages/`.
pub fn render(current_page: Page, app: &App, window: &mut Window, cx: &mut Context<App>) -> Div {
    // The room the page has: the window without the menu bar and the status
    // bar. The height is given in numbers, because a page that is a
    // percentage of the workspace does not get a height of its own: it would
    // then be as tall as its content, and a table in it would not fill the
    // room that is left.
    let height = window.viewport_size().height - px(main_menu::HEIGHT + status_bar::HEIGHT);
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .h(height)
        .bg(cx.theme().background)
        .child(crate::timed::timed(
            "page",
            pages::render(current_page, app, window, cx),
        ))
}
