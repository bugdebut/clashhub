use gpui_kit::*;

use crate::app::App;

/// Page ID: page.about
pub fn render(cx: &mut Context<App>) -> Div {
    super::empty::render(
        "关于",
        concat!(
            "Yanet-Clash ",
            env!("CARGO_PKG_VERSION"),
            " · GPUI Kit 桌面客户端。"
        ),
        cx,
    )
}
