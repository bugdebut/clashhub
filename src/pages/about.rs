use gpui_kit::base::StyledExt as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::form::{field, Form};
use gpui_kit::component::group_box::GroupBoxVariant;
use gpui_kit::component::setting::{SettingGroup, SettingItem, SettingPage, Settings};
use gpui_kit::component::{ActiveTheme as _, Disableable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::App;
use crate::features::app_update;
use crate::features::application_config::ApplicationSettings;
use crate::pages::settings::app_entity;

/// Page ID: page.about
/// Aliases: 关于页面, 版本信息
pub fn render(app: &App, cx: &mut Context<App>) -> Div {
    let version = env!("CARGO_PKG_VERSION").to_string();
    let repository = ApplicationSettings::update_repository(cx);
    let state = app.app_update.clone();

    let page =
        SettingPage::new("关于")
            .default_open(true)
            .group(
                SettingGroup::new()
                    .title("程序")
                    .item(SettingItem::render(move |_, _, cx| {
                        Form::new()
                            .label_layout(Axis::Horizontal)
                            .label_width(px(112.0))
                            .children([
                                field()
                                    .label("版本")
                                    .child(div().font_semibold().child(version.clone())),
                                field()
                                    .label("发布新版的仓库")
                                    .child(div().text_sm().child(repository.clone())),
                                field().label("检查更新").child(update_row(
                                    state.clone(),
                                    repository.clone(),
                                    cx,
                                )),
                            ])
                    })),
            );

    div()
        .size_full()
        .flex()
        .flex_col()
        .child(page_header(cx))
        .child(
            div().flex_1().min_h_0().child(
                Settings::new("about-settings")
                    .with_group_variant(GroupBoxVariant::Outline)
                    .page(page),
            ),
        )
}

/// The title of the page.
fn page_header(cx: &mut Context<App>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .p_4()
        .border_b_1()
        .border_color(cx.theme().border)
        .child(div().text_lg().font_semibold().child("关于"))
        .child(
            div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child("Yanet-Clash · GPUI Kit 桌面客户端 · 管理 mihomo、订阅和程序设置。"),
        )
}

/// The row that checks for a new version ✓.
///
/// The button asks GitHub ✓; the answer is shown next to it ✓. A network
/// that does not answer ✓ is not a failure ✓: the row then says that
/// nothing was found ✓.
fn update_row(
    state: app_update::UpdateState,
    repository: String,
    cx: &mut gpui_kit::App,
) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap_2()
        .child(
            Button::new("check-app-update")
                .label("检查更新")
                .disabled(state.checking)
                .on_click(|_, window: &mut Window, cx: &mut gpui_kit::App| {
                    if let Some(app) = app_entity(window, cx) {
                        app.update(cx, |app, cx| app.check_app_update(cx));
                    }
                }),
        )
        .when_some(state.message.clone(), |this, message| {
            this.child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(message),
            )
        })
        // A new version ✓ is one click away ✓: the page of the releases is
        // opened in the browser of the system ✓.
        .when_some(state.available.clone(), |this, _version| {
            this.child(Button::new("open-app-releases").label("去看").on_click(
                move |_, _window: &mut Window, cx: &mut gpui_kit::App| {
                    cx.open_url(&app_update::releases_page(&repository));
                },
            ))
        })
}
