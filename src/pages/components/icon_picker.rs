//! The window that picks the icon of a group.
//!
//! The strategy groups and the exit groups can be given an icon out of the
//! 离歌 icon pack. The window lists the icons, lets the user look for one by
//! name and can fetch the icon set from its source again.
//!
//! The icons are sorted into the folders their addresses end with, so the
//! window shows the groups on the left and the icons of the chosen group on
//! the right. The icons are remote images, so the grid only asks for the ones
//! that are visible; the rest are fetched when they come into view.

use std::rc::Rc;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::DialogEntrance;
use gpui_kit::component::hover_card::HoverCard;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Selectable as _, WindowExt as _};
use gpui_kit::prelude::{
    FluentBuilder as _, InteractiveElement as _, StatefulInteractiveElement as _,
};
use gpui_kit::*;

use crate::features::icons::{self, Icon, IconGroup, IconSet};

/// How many icons a row of the grid holds.
const COLUMNS: usize = 8;

/// How wide an icon of the grid is.
const CELL_WIDTH: f32 = 76.0;

/// How tall an icon of the grid is.
const CELL_HEIGHT: f32 = 60.0;

/// How big the picture of an icon is.
const ICON_SIZE: f32 = 28.0;

/// How big the picture of the icon the pointer is on is.
const HOVER_SIZE: f32 = 44.0;

/// How tall the grid is.
const GRID_HEIGHT: f32 = 320.0;

/// How wide the list of groups is.
const GROUP_WIDTH: f32 = 140.0;

/// How big the icon in the editor is.
const FIELD_SIZE: f32 = 18.0;

/// The pictures that are on their way, so they are fetched only once.
static FETCHING: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// How long a picture that could not be fetched is left alone.
///
/// Without it a picture that cannot be fetched would be asked for again with
/// every frame: the download ends, the window is drawn again, and the picture
/// is asked for again — without end.
const RETRY_AFTER: Duration = Duration::from_secs(600);

/// The pictures that could not be fetched, and when they were tried.
static FAILED: Mutex<Vec<(String, Instant)>> = Mutex::new(Vec::new());

/// Whether the picture may be asked for.
fn may_try(url: &str) -> bool {
    let failed = FAILED.lock().unwrap_or_else(|error| error.into_inner());
    failed
        .iter()
        .find(|(address, _)| address == url)
        .is_none_or(|(_, tried)| tried.elapsed() >= RETRY_AFTER)
}

/// Leaves the picture alone for a while.
fn mark_failed(url: &str) {
    let mut failed = FAILED.lock().unwrap_or_else(|error| error.into_inner());
    failed.retain(|(address, _)| address != url);
    failed.push((url.to_string(), Instant::now()));
}

/// Forgets that the picture could not be fetched.
fn forget_failure(url: &str) {
    let mut failed = FAILED.lock().unwrap_or_else(|error| error.into_inner());
    failed.retain(|(address, _)| address != url);
}

/// The state of the icon picker.
struct IconPickerState {
    /// The text the list is filtered by.
    search: Entity<InputState>,
    /// The text the icons were filtered by.
    ///
    /// The icons are filtered again when the text is not the same as this one.
    query: String,
    /// The groups the icons are in.
    groups: Rc<Vec<IconGroup>>,
    /// The group that is shown; every group when it is nothing.
    group: Option<String>,
    /// The icon the picker was opened with.
    ///
    /// The picker is opened again for another group, and then the pick starts
    /// over.
    opened_with: Option<String>,
    /// The address of the icon that is picked.
    selected: Option<String>,
    /// The address of the icon the pointer is on.
    ///
    /// The icon the pointer is on is drawn bigger.
    hovered: Option<String>,
    /// Whether the icon set is being fetched.
    updating: bool,
    /// Why the last update failed.
    error: Option<String>,
}

/// The callback the window tells the picked icon to.
type Picked = Rc<dyn Fn(Option<String>, &mut App)>;

/// Opens the icon picker.
///
/// `current` is the icon the group has now, and `on_pick` is called with the
/// icon that was picked, or with nothing when the icon was cleared.
pub fn open_icon_picker(
    window: &mut Window,
    cx: &mut App,
    current: Option<String>,
    on_pick: impl Fn(Option<String>, &mut App) + 'static,
) {
    let key = SharedString::from("group-icon-picker");
    // The buttons of the window share the callback, so it is kept behind a
    // handle that can be handed to more than one of them.
    let on_pick: Picked = Rc::new(on_pick);
    window.open_dialog(cx, move |dialog, window, cx| {
        let state = window.use_keyed_state(key.clone(), cx, |window, cx| IconPickerState {
            search: cx.new(|cx| InputState::new(window, cx).default_value("")),
            query: String::new(),
            groups: Rc::new(cx.global::<IconSet>().grouped("")),
            group: None,
            opened_with: current.clone(),
            selected: current.clone(),
            hovered: None,
            updating: false,
            error: None,
        });
        // The window may be opened again for another group, so the pick starts
        // over with the icon that group has.
        if state.read(cx).opened_with != current {
            state.update(cx, |state, cx| {
                state.opened_with = current.clone();
                state.selected = current.clone();
                state.error = None;
                state.updating = false;
                cx.notify();
            });
        }
        // The icons are filtered by the text in the search field.
        let query = state.read(cx).search.read(cx).value().to_string();
        if state.read(cx).query != query {
            let groups = cx.global::<IconSet>().grouped(&query);
            state.update(cx, |state, cx| {
                state.query = query.clone();
                state.groups = Rc::new(groups);
                // The group that was shown may be gone now.
                if let Some(folder) = state.group.clone() {
                    if !state.groups.iter().any(|group| group.folder == folder) {
                        state.group = None;
                    }
                }
                cx.notify();
            });
        }

        let search = state.read(cx).search.clone();
        let selected = state.read(cx).selected.clone();
        let updating = state.read(cx).updating;
        let error = state.read(cx).error.clone();

        dialog
            .title("选择图标")
            .w(px(760.0))
            .centered()
            .entrance(DialogEntrance::Fade)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(Input::new(&search).aria_label("搜索图标").w_full().flex_1())
                            .child(
                                Button::new("icon-picker-update")
                                    .ghost()
                                    .label(if updating {
                                        "更新中…"
                                    } else {
                                        "更新图标集"
                                    })
                                    .disabled(updating)
                                    .on_click({
                                        let state = state.clone();
                                        move |_, _, cx| {
                                            update_icon_set(state.clone(), cx);
                                        }
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(format!(
                                "图标集：{}（{} 个图标）",
                                cx.global::<IconSet>().source,
                                cx.global::<IconSet>().icons.len()
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_3()
                            .child(group_list(&state, cx))
                            .child(icon_grid(&state, cx)),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(match &selected {
                                Some(url) => format!("已选择：{}", icon_name(cx, url)),
                                None => "还没有选择图标".to_string(),
                            }),
                    )
                    .children(
                        error.map(|error| {
                            div().text_xs().text_color(cx.theme().danger).child(error)
                        }),
                    ),
            )
            .footer(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("icon-picker-clear")
                            .ghost()
                            .label("清除图标")
                            .on_click({
                                let on_pick = on_pick.clone();
                                move |_, window, cx| {
                                    on_pick(None, cx);
                                    window.defer(cx, |window, cx| window.close_dialog(cx));
                                }
                            }),
                    )
                    .child(Button::new("icon-picker-cancel").label("取消").on_click(
                        |_, window, cx| {
                            window.defer(cx, |window, cx| window.close_dialog(cx));
                        },
                    ))
                    .child(
                        Button::new("icon-picker-confirm")
                            .primary()
                            .label("确定")
                            .on_click({
                                let state = state.clone();
                                let on_pick = on_pick.clone();
                                move |_, window, cx| {
                                    let picked = state.read(cx).selected.clone();
                                    on_pick(picked, cx);
                                    window.defer(cx, |window, cx| window.close_dialog(cx));
                                }
                            }),
                    ),
            )
    });
}

/// The groups of icons, as a list.
fn group_list(state: &Entity<IconPickerState>, cx: &mut App) -> impl IntoElement {
    let groups = state.read(cx).groups.clone();
    let current = state.read(cx).group.clone();
    let total: usize = groups.iter().map(|group| group.icons.len()).sum();

    div()
        .w(px(GROUP_WIDTH))
        .flex_shrink_0()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            Button::new("icon-group-all")
                .ghost()
                .w_full()
                .label(format!("全部（{total}）"))
                .when(current.is_none(), |this| this.selected(true))
                .on_click({
                    let state = state.clone();
                    move |_, _, cx| {
                        state.update(cx, |state, cx| {
                            state.group = None;
                            cx.notify();
                        });
                    }
                }),
        )
        .children(groups.iter().map(|group| {
            let folder = group.folder.clone();
            let name = group.name.clone();
            let count = group.icons.len();
            Button::new(SharedString::from(format!("icon-group-{folder}")))
                .ghost()
                .w_full()
                .label(format!("{name}（{count}）"))
                .when(current.as_deref() == Some(folder.as_str()), |this| {
                    this.selected(true)
                })
                .on_click({
                    let state = state.clone();
                    move |_, _, cx| {
                        state.update(cx, |state, cx| {
                            state.group = Some(folder.clone());
                            cx.notify();
                        });
                    }
                })
        }))
}

/// The icons of the group that is shown, as a grid.
fn icon_grid(state: &Entity<IconPickerState>, cx: &mut App) -> impl IntoElement {
    let groups = state.read(cx).groups.clone();
    let current = state.read(cx).group.clone();
    let icons: Rc<Vec<Icon>> = match current.as_ref().and_then(|folder| {
        groups
            .iter()
            .find(|group| &group.folder == folder)
            .map(|group| group.icons.clone())
    }) {
        Some(icons) => icons,
        None => Rc::new(
            groups
                .iter()
                .flat_map(|group| group.icons.iter().cloned())
                .collect(),
        ),
    };
    let selected = state.read(cx).selected.clone();
    let hovered = state.read(cx).hovered.clone();
    let rows = icons.len().div_ceil(COLUMNS);
    let state = state.clone();

    div()
        .h(px(GRID_HEIGHT))
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .rounded(cx.theme().radius)
        .border_1()
        .border_color(cx.theme().border)
        .child(
            uniform_list(
                SharedString::from("icon-picker-grid"),
                rows,
                move |range, _window, cx| {
                    range
                        .map(|row| {
                            let cells = (0..COLUMNS)
                                .filter_map(|column| {
                                    let index = row * COLUMNS + column;
                                    icons.get(index).map(|icon| {
                                        icon_cell(
                                            icon,
                                            selected.as_deref(),
                                            hovered.as_deref(),
                                            &state,
                                            cx,
                                        )
                                    })
                                })
                                .collect::<Vec<_>>();
                            div().flex().gap_2().children(cells)
                        })
                        .collect::<Vec<_>>()
                },
            )
            .flex_1()
            .w_full(),
        )
}

/// One icon of the grid: the image and the name of it.
///
/// The icon has no border; the one that is picked has a soft background
/// instead. Pointing at an icon shows it bigger in a floating card.
fn icon_cell(
    icon: &Icon,
    selected: Option<&str>,
    hovered: Option<&str>,
    state: &Entity<IconPickerState>,
    cx: &mut App,
) -> impl IntoElement {
    let url = icon.url.clone();
    let name = icon.name.clone();
    let is_selected = selected == Some(url.as_str());
    // The icon the pointer is on is drawn bigger, so it floats over its
    // neighbours.
    let is_hovered = hovered == Some(url.as_str());
    let size = if is_hovered { HOVER_SIZE } else { ICON_SIZE };
    let image = picture(&url, size, cx, {
        let state = state.clone();
        move |cx| {
            state.update(cx, |_state, cx| cx.refresh_windows());
        }
    });

    div()
        .id(SharedString::from(format!("icon-cell-{url}")))
        .w(px(CELL_WIDTH))
        .h(px(CELL_HEIGHT))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_1()
        .p_1()
        .rounded(cx.theme().radius)
        .bg(if is_selected {
            cx.theme().accent.opacity(0.15)
        } else {
            cx.theme().transparent
        })
        .cursor_pointer()
        .on_hover({
            let state = state.clone();
            let url = url.clone();
            move |hovered, _, cx| {
                state.update(cx, |state, cx| {
                    if *hovered {
                        if state.hovered.as_deref() != Some(url.as_str()) {
                            state.hovered = Some(url.clone());
                            // The state of the window is not a view of its own,
                            // so the window is asked to draw itself again.
                            cx.refresh_windows();
                        }
                        return;
                    }
                    // The pointer left this icon. Another one may have been
                    // hovered in the meantime, and that one keeps its picture
                    // big.
                    if state.hovered.as_deref() == Some(url.as_str()) {
                        state.hovered = None;
                        cx.refresh_windows();
                    }
                });
            }
        })
        .on_click({
            let state = state.clone();
            let url = url.clone();
            move |_, _, cx| {
                state.update(cx, |state, cx| {
                    state.selected = Some(url.clone());
                    cx.notify();
                });
            }
        })
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .size(px(size))
                .when(is_hovered, |this| this.shadow_lg())
                .child(image),
        )
        .child(div().text_xs().truncate().max_w(px(CELL_WIDTH)).child(name))
}

/// The name of the icon with this address.
pub fn icon_name(cx: &App, url: &str) -> String {
    cx.global::<IconSet>().name_of(url)
}

/// The picture of an icon.
///
/// The picture is fetched the first time it is shown and kept in the program
/// directory, so the next time it is drawn right away. Until it is there, a
/// placeholder is drawn.
pub fn picture(
    url: &str,
    size: f32,
    cx: &mut App,
    on_ready: impl Fn(&mut App) + 'static,
) -> AnyElement {
    if let Some(path) = icons::cached_picture(url) {
        // An SVG is drawn by the renderer of the framework; the other pictures
        // are drawn as they are. A file that cannot be drawn falls through to
        // the placeholder below.
        let drawn = if url.ends_with(".svg") {
            icons::drawn_svg(url, &path, size, cx).map(|image| {
                img(ImageSource::Render(image))
                    .size(px(size))
                    .object_fit(ObjectFit::Contain)
                    .into_any_element()
            })
        } else {
            Some(
                img(path)
                    .size(px(size))
                    .object_fit(ObjectFit::Contain)
                    .into_any_element(),
            )
        };
        if let Some(drawn) = drawn {
            return drawn;
        }
        // The file is there and cannot be drawn. Asking for it again would
        // come back at once, and the window would be drawn again, and again.
        mark_failed(url);
    } else if may_try(url) {
        fetch_picture(url.to_string(), cx, on_ready);
    }
    let muted = cx.theme().muted_foreground;
    let radius = cx.theme().radius;
    div()
        .size(px(size))
        .rounded(radius)
        .bg(muted.opacity(0.2))
        .into_any_element()
}

/// Fetches the picture of an icon, unless it is already on its way.
///
/// The download runs on a thread of its own; `on_ready` is called when the
/// picture is there, so it can be drawn.
fn fetch_picture(url: String, cx: &mut App, on_ready: impl Fn(&mut App) + 'static) {
    {
        let mut fetching = FETCHING.lock().unwrap_or_else(|error| error.into_inner());
        if fetching.iter().any(|pending| pending == &url) {
            return;
        }
        fetching.push(url.clone());
    }
    let (tx, rx) = std::sync::mpsc::channel::<Result<(), String>>();
    let address = url.clone();
    std::thread::spawn(move || {
        let result = icons::download_picture(&address).map(|_| ());
        let _ = tx.send(result);
    });
    let task = cx.spawn(move |cx: &mut AsyncApp| {
        let cx = cx.clone();
        async move {
            // The download runs on a thread of its own; this waits for it.
            let result = cx
                .background_executor()
                .spawn(async move { rx.recv().ok() })
                .await;
            cx.update(|cx| {
                let mut fetching = FETCHING.lock().unwrap_or_else(|error| error.into_inner());
                fetching.retain(|pending| pending != &url);
                // Only a picture that arrived is worth a new frame: nothing
                // changed when the download failed, and the address is left
                // alone for a while.
                if matches!(result, Some(Ok(()))) {
                    forget_failure(&url);
                    on_ready(cx);
                } else {
                    mark_failed(&url);
                }
            });
        }
    });
    task.detach();
}

/// Fetches the icon set from its source and puts it in place.
///
/// The download runs on a thread of its own, so the window stays responsive.
fn update_icon_set(state: Entity<IconPickerState>, cx: &mut App) {
    state.update(cx, |state, cx| {
        state.updating = true;
        state.error = None;
        cx.notify();
    });
    let (tx, rx) = std::sync::mpsc::channel::<Result<icons::IconSet, String>>();
    std::thread::spawn(move || {
        let result = icons::fetch().and_then(|set| {
            icons::store(&set)?;
            Ok(set)
        });
        let _ = tx.send(result);
    });
    let weak = state.downgrade();
    let task = cx.spawn(move |cx: &mut AsyncApp| {
        let mut cx = cx.clone();
        async move {
            wait_for_result(rx, &weak, &mut cx).await;
        }
    });
    task.detach();
}

/// Waits for the download and puts the new icon set in place.
async fn wait_for_result(
    rx: Receiver<Result<icons::IconSet, String>>,
    this: &WeakEntity<IconPickerState>,
    cx: &mut AsyncApp,
) {
    loop {
        match rx.try_recv() {
            Ok(result) => {
                this.update(cx, |state, cx| {
                    state.updating = false;
                    match result {
                        Ok(set) => {
                            cx.global_mut::<IconSet>().replace(set);
                            state.error = None;
                        }
                        Err(error) => state.error = Some(error),
                    }
                    cx.notify();
                })
                .ok();
                return;
            }
            Err(TryRecvError::Empty) => {
                cx.background_executor()
                    .timer(Duration::from_millis(100))
                    .await;
            }
            Err(TryRecvError::Disconnected) => {
                this.update(cx, |state, cx| {
                    state.updating = false;
                    cx.notify();
                })
                .ok();
                return;
            }
        }
    }
}

/// The icon of a group, drawn in the given size.
///
/// The name of the icon is not shown next to it; it is in the tooltip.
pub fn group_icon_sized(url: Option<&str>, size: f32, cx: &mut App) -> Option<AnyElement> {
    let url = url?;
    let name = icon_name(cx, url);
    let image = picture(url, size, cx, |cx| cx.refresh_windows());
    Some(
        HoverCard::new(SharedString::from(format!("group-icon-{name}")))
            .trigger(image)
            .content(move |_, _, cx| {
                div()
                    .p_2()
                    .max_w(px(360.0))
                    .text_sm()
                    .text_color(cx.theme().foreground)
                    .child(name.clone())
            })
            .into_any_element(),
    )
}

/// The field of an editor that shows the icon of a group.
///
/// Clicking it opens the icon picker. The icon is shown next to its name; a
/// group without an icon says so.
pub fn icon_field(
    id: SharedString,
    url: Option<String>,
    cx: &mut App,
    on_pick: impl Fn(Option<String>, &mut App) + 'static,
) -> impl IntoElement {
    let (image, label) = match url.as_ref() {
        Some(url) => (
            picture(url, FIELD_SIZE, cx, |cx| cx.refresh_windows()),
            icon_name(cx, url),
        ),
        None => (
            div().size(px(FIELD_SIZE)).into_any_element(),
            "选择图标".to_string(),
        ),
    };
    let accent = cx.theme().accent;
    let on_pick: Picked = Rc::new(on_pick);
    div()
        .id(id)
        .flex()
        .items_center()
        .gap_2()
        .px_2()
        .py_1()
        .rounded(cx.theme().radius)
        .border_1()
        .border_color(cx.theme().border)
        .cursor_pointer()
        .hover(move |this| this.bg(accent.opacity(0.1)))
        .on_click(move |_, window, cx| {
            let current = url.clone();
            let on_pick = on_pick.clone();
            open_icon_picker(window, cx, current, move |picked, cx| on_pick(picked, cx));
        })
        .child(image)
        .child(div().text_sm().child(label))
}

#[cfg(test)]
mod tests {
    /// A picture that could not be fetched is left alone for a while, so a
    /// window that shows it is not drawn again and again.
    #[test]
    fn a_picture_that_could_not_be_fetched_is_left_alone() {
        let url = "https://example.invalid/an-icon-that-fails.png";
        assert!(super::may_try(url), "nothing was tried yet");
        super::mark_failed(url);
        assert!(!super::may_try(url), "it was tried just now");
        super::forget_failure(url);
        assert!(super::may_try(url), "the failure is forgotten");
    }
}
