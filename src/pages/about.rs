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
                .child("ClashHub · GPUI Kit 桌面客户端 · 管理 mihomo、订阅和程序设置。"),
        )
}

/// The row that checks for a new version ✓ and downloads it ✓.
///
/// The button asks GitHub ✓; the answer is shown next to it ✓. A network
/// that does not answer ✓ is not a failure ✓: the row then says that
/// nothing was found ✓.
///
/// A new version ✓ can be downloaded from here ✓: the program replaces
/// itself ✓ (Windows ✓) or opens the disk image ✓ (macOS ✓), and how far the
/// download has come is written next to the buttons ✓.
fn update_row(
    state: app_update::UpdateState,
    repository: String,
    cx: &mut gpui_kit::App,
) -> impl IntoElement {
    let running = state.stage.is_running();
    let available = state.available().map(str::to_string);
    let note = match &state.stage {
        app_update::UpdateStage::Running(progress) => Some(progress_text(progress)),
        app_update::UpdateStage::Done { message, .. } => Some(message.clone()),
        app_update::UpdateStage::Failed { message } => Some(message.clone()),
        app_update::UpdateStage::Idle => state.message.clone(),
    };
    let failed = matches!(state.stage, app_update::UpdateStage::Failed { .. });
    // The page of the release itself is the one the release came from ✓; the
    // list of the releases is the answer when the release names no page ✓.
    let page = state
        .release
        .as_ref()
        .map(|release| release.html_url.clone())
        .filter(|page| !page.is_empty())
        .unwrap_or_else(|| app_update::releases_page(&repository));
    let note_colour = if failed {
        cx.theme().danger
    } else {
        cx.theme().muted_foreground
    };

    div()
        .flex()
        .items_center()
        .gap_2()
        .child(
            Button::new("check-app-update")
                .label("检查更新")
                .disabled(state.checking || running)
                .on_click(|_, window: &mut Window, cx: &mut gpui_kit::App| {
                    if let Some(app) = app_entity(window, cx) {
                        app.update(cx, |app, cx| app.check_app_update(cx));
                    }
                }),
        )
        // The new version ✓ is one click away ✓: the download and the
        // install are the program's own work ✓.
        .when_some(available.clone(), |this, version| {
            this.child(
                Button::new("install-app-update")
                    .label(format!("下载并安装 {version}"))
                    .disabled(running)
                    .on_click(|_, window: &mut Window, cx: &mut gpui_kit::App| {
                        if let Some(app) = app_entity(window, cx) {
                            app.update(cx, |app, cx| app.install_app_update(cx));
                        }
                    }),
            )
        })
        .when_some(note, |this, text| {
            this.child(div().text_sm().text_color(note_colour).child(text))
        })
        // Whatever the program cannot do by itself ✓ is one click away in the
        // browser of the system ✓.
        .when_some(available, |this, _version| {
            this.child(Button::new("open-app-releases").label("去看").on_click(
                move |_, _window: &mut Window, cx: &mut gpui_kit::App| {
                    cx.open_url(&page);
                },
            ))
        })
}

/// How far the download of the new version has come, in words.
fn progress_text(progress: &app_update::UpdateProgress) -> String {
    let megabytes = |bytes: u64| bytes as f64 / 1_048_576.0;
    match progress.step {
        app_update::Step::Downloading => match progress.total {
            Some(total) if total > 0 => format!(
                "下载中 {:.1} / {:.1} MB",
                megabytes(progress.downloaded),
                megabytes(total)
            ),
            _ => format!("下载中 {:.1} MB", megabytes(progress.downloaded)),
        },
        app_update::Step::Verifying => "校验下载的文件…".to_string(),
        app_update::Step::Installing => "安装中…".to_string(),
    }
}
