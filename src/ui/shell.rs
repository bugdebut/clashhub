use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;

use super::{main_menu, sidebar, status_bar, workspace};
use crate::{app::App, pages::Page};

/// Region ID: shell.root
/// Owns layout composition only. Page implementations live under `src/pages/`.
pub fn render(
    current_page: Page,
    app: &App,
    window: &mut Window,
    cx: &mut Context<App>,
) -> impl IntoElement {
    let theme = cx.theme();
    div()
        .flex()
        .flex_col()
        .size_full()
        .bg(theme.background)
        .text_color(theme.foreground)
        .child(crate::timed::timed("main-menu", main_menu::render(cx)))
        .child(
            div()
                .flex()
                .flex_1()
                .min_h_0()
                .child(crate::timed::timed(
                    "sidebar",
                    sidebar::render(current_page, cx),
                ))
                .child(crate::timed::timed(
                    "workspace",
                    workspace::render(current_page, app, window, cx),
                )),
        )
        .child(crate::timed::timed(
            "status-bar",
            status_bar::render(current_page, cx),
        ))
}
