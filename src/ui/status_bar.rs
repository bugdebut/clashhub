use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;

use crate::{app::App, pages::Page};

/// Region ID: shell.status_bar
/// Aliases: 状态栏, 底栏, 状态信息
///
/// The height of the status bar. The workspace takes the room that is left
/// after the menu bar and the status bar.
pub const HEIGHT: f32 = 28.;

pub fn render(current_page: Page, cx: &mut Context<App>) -> Div {
    let theme = cx.theme();
    div()
        .flex()
        .items_center()
        .justify_between()
        .h(px(HEIGHT))
        .px_3()
        .bg(theme.secondary)
        .border_t_1()
        .border_color(theme.border)
        .text_xs()
        .text_color(theme.muted_foreground)
        .child("就绪")
        .child(format!(
            "当前页面：{} ({})",
            current_page.title(),
            current_page.id()
        ))
}
