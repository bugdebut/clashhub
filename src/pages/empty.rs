use gpui_kit::component::empty::{Empty, EmptyDescription, EmptyHeader, EmptyTitle};
use gpui_kit::*;

use crate::app::App;

pub fn render(title: &'static str, description: &'static str, _cx: &mut Context<App>) -> Div {
    div().size_full().child(
        Empty::new().header(
            EmptyHeader::new()
                .title(EmptyTitle::new().child(title))
                .description(EmptyDescription::new().child(description)),
        ),
    )
}
