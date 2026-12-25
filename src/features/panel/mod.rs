//! The panel of the menu bar icon.
//!
//! The panel shows a few things about the program at a glance in two tabs —
//! 简报 (the report of the address the machine goes out by, the traffic of the
//! core and the memory it takes, always all three) and 内核设置 (the controls
//! of the core) — with the policy groups under them. This module keeps the
//! visibility state shared by the panel's background work and owns the modules
//! of the controls, the icons and the groups.

pub mod controls;
pub mod group_icons;
pub mod groups;

use gpui_kit::{App, Global};

/// Whether the panel window is visible right now.
#[derive(Default)]
struct PanelVisibility {
    open: bool,
}

impl Global for PanelVisibility {}

/// Tells the panel feature whether its window is on screen.
///
/// Background work finishes long after the panel may have been closed; only a
/// visible panel is worth a redraw.
pub fn set_visible(cx: &mut App, visible: bool) {
    cx.default_global::<PanelVisibility>().open = visible;
}

/// Redraws the host windows for a change of the panel, when the panel is open.
pub fn notify(cx: &mut App) {
    if cx.default_global::<PanelVisibility>().open {
        cx.refresh_windows();
    }
}
