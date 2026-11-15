use gpui_kit::assets::IconName;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::Disableable as _;
use gpui_kit::{component::button::*, *};

use crate::{app::App, features::application_config::ApplicationSettings};

/// Region ID: shell.main_menu
/// Aliases: 主菜单, 顶部菜单, 全局导航
///
/// The height of the menu bar. The workspace takes the room that is left
/// after the menu bar and the status bar.
pub const HEIGHT: f32 = 48.;

pub fn render(cx: &mut Context<App>) -> Div {
    let theme = cx.theme();
    let next_mode = ApplicationSettings::other_mode(cx);
    // The mode is switched inside the scheme in use, so a scheme with only
    // one of the two modes has nothing to switch to.
    let can_switch = ApplicationSettings::can_switch_mode(cx);
    let (icon, tooltip) = if next_mode.is_dark() {
        (IconName::Moon, "切换到深色模式")
    } else {
        (IconName::Sun, "切换到浅色模式")
    };
    let tooltip = if can_switch {
        tooltip
    } else {
        "当前的配色方案只有一种模式"
    };

    div()
        .flex()
        .items_center()
        .h(px(HEIGHT))
        .px_4()
        .bg(theme.secondary)
        .border_b_1()
        .border_color(theme.border)
        .child(div().text_sm().font_semibold().child("Yanet-Clash"))
        .child(div().flex_1())
        .child(
            Button::new("toggle-theme")
                .ghost()
                .icon(icon)
                .tooltip(tooltip)
                .disabled(!can_switch)
                .on_click(cx.listener(move |_, _, _, cx| {
                    ApplicationSettings::set_theme_mode_value(cx, next_mode.name());
                })),
        )
}
