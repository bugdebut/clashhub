use gpui_kit::base::StyledExt as _;
use gpui_kit::component::accordion::{Accordion, AccordionItem};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::DialogEntrance;
use gpui_kit::component::empty::{Empty, EmptyDescription, EmptyHeader};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::text::TextView;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, Size, WindowExt as _};
use gpui_kit::*;

use super::{app_entity, CoreUpdateState, ReleaseLoadState, SettingsState};
use crate::features::core_manager::download::Release;

pub fn open(window: &mut Window, cx: &mut gpui_kit::App) {
    window.open_dialog(cx, |mut dialog, window, cx| {
        dialog = dialog
            .title("选择 mihomo 版本")
            .w(px(760.0))
            .h(px(560.0))
            .centered()
            .entrance(DialogEntrance::Fade)
            .on_close(|_, window, cx| {
                if let Some(app) = app_entity(window, cx) {
                    app.update(cx, |app, cx| app.close_release_modal(cx));
                }
            });

        if let Some(app) = app_entity(window, cx) {
            let settings = app.read(cx).settings.clone();
            dialog = dialog.child(release_content(&settings, cx));
            if let CoreUpdateState::Downloading { version, progress } = &settings.core_update {
                dialog = dialog.footer(super::download_progress(version, progress, cx));
            }
        }
        dialog
    });
}

fn release_content(settings: &SettingsState, cx: &mut gpui_kit::App) -> Div {
    match &settings.releases {
        ReleaseLoadState::Idle | ReleaseLoadState::Loading => loading("正在获取全部版本…", cx),
        ReleaseLoadState::Failed(message) => div()
            .flex()
            .flex_col()
            .items_center()
            .gap_3()
            .p_6()
            .child(
                div()
                    .text_sm()
                    .text_color(cx.theme().danger)
                    .child(format!("版本加载失败：{message}")),
            )
            .child(
                Button::new("retry-release-load")
                    .secondary()
                    .label("重试")
                    .on_click(|_, window, cx| {
                        if let Some(app) = app_entity(window, cx) {
                            app.update(cx, |app, cx| app.load_releases(cx));
                        }
                    }),
            ),
        ReleaseLoadState::Loaded(releases) if releases.is_empty() => status("暂无可用版本"),
        ReleaseLoadState::Loaded(releases) => {
            let downloading = settings.is_downloading();
            let accordion = releases.iter().enumerate().fold(
                Accordion::new("release-list"),
                |accordion, (index, release)| {
                    accordion.item(|item| {
                        release_item(
                            item,
                            release,
                            downloading,
                            settings.release_open == Some(index),
                        )
                    })
                },
            );
            div().child(accordion.on_toggle_click(|open, window, cx| {
                if let Some(app) = app_entity(window, cx) {
                    app.update(cx, |app, _| {
                        app.settings.release_open = open.first().copied();
                    });
                }
            }))
        }
    }
}

fn loading(message: &str, cx: &mut gpui_kit::App) -> Div {
    div()
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_3()
        .child(Spinner::new().with_size(Size::Medium))
        .child(
            div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(message.to_string()),
        )
}

fn status(message: &str) -> Div {
    div().size_full().child(
        Empty::new().header(
            EmptyHeader::new().description(EmptyDescription::new().child(message.to_string())),
        ),
    )
}

fn release_item(
    item: AccordionItem,
    release: &Release,
    downloading: bool,
    open: bool,
) -> AccordionItem {
    let selected_release = release.clone();
    let download = Button::new(SharedString::from(format!(
        "download-release-{}",
        release.tag_name
    )))
    .primary()
    .label("下载")
    .disabled(downloading)
    .on_click(move |_, window, cx| {
        if let Some(app) = app_entity(window, cx) {
            app.update(cx, |app, cx| {
                app.install_release(selected_release.clone(), cx);
            });
        }
    });

    let title = if release.prerelease {
        format!("{} · 预发布", release.tag_name)
    } else {
        release.tag_name.clone()
    };
    let body = release.body.as_deref().unwrap_or("").trim();

    item.open(open)
        .title(
            div()
                .flex()
                .flex_1()
                .items_center()
                .justify_between()
                .gap_3()
                .child(div().font_semibold().child(title))
                .child(download),
        )
        .child({
            let body_element: AnyElement = if body.is_empty() {
                div()
                    .text_sm()
                    .whitespace_normal()
                    .child("该版本没有版本说明")
                    .into_any_element()
            } else {
                TextView::markdown(
                    SharedString::from(format!("release-notes-{}", release.tag_name)),
                    body.to_string(),
                )
                .selectable(true)
                .into_any_element()
            };
            div().child(body_element)
        })
}
