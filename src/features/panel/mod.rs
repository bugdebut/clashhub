//! The panel of the menu bar icon.
//!
//! The panel shows a few things about the program at a glance: the report of
//! the address the machine goes out by, the traffic of the core and the memory
//! it takes. Which of them are shown is a preference of the program, so it is
//! kept in the program configuration: every item can be turned on and off on
//! its own.
//!
//! The configuration holds a list of keys (`report`, `traffic`, `memory`). The
//! configuration module only reads and writes that list; what a key means is
//! this module's business.

pub mod controls;
pub mod group_icons;
pub mod groups;

use gpui_kit::{App, Global};

use crate::features::application_config::ApplicationSettings;

/// One thing the panel can show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelItem {
    /// The report of the address the machine goes out by.
    Report,
    /// The traffic of the core.
    Traffic,
    /// The memory the core takes.
    Memory,
}

/// Every item the panel knows about, in the order they are shown.
pub const ALL: [PanelItem; 3] = [PanelItem::Report, PanelItem::Traffic, PanelItem::Memory];

impl PanelItem {
    /// The key the item is stored under in the program configuration.
    pub fn key(&self) -> &'static str {
        match self {
            PanelItem::Report => "report",
            PanelItem::Traffic => "traffic",
            PanelItem::Memory => "memory",
        }
    }

    /// The item of the given key, if there is one.
    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "report" => Some(PanelItem::Report),
            "traffic" => Some(PanelItem::Traffic),
            "memory" => Some(PanelItem::Memory),
            _ => None,
        }
    }

    /// The name of the item, as the panel and the settings page show it.
    pub fn label(&self) -> &'static str {
        match self {
            PanelItem::Report => "IP 综合报告",
            PanelItem::Traffic => "流量",
            PanelItem::Memory => "内存",
        }
    }
}

/// The items the panel shows, in the order they are shown.
///
/// A key that is not known is left out. A configuration that names none of them
/// gives every item, so a configuration that was edited by hand does not leave
/// the panel empty.
pub fn enabled_items(cx: &App) -> Vec<PanelItem> {
    let keys = ApplicationSettings::panel_items(cx);
    let items: Vec<PanelItem> = keys
        .iter()
        .filter_map(|key| PanelItem::from_key(key))
        .collect();
    if items.is_empty() {
        ALL.to_vec()
    } else {
        items
    }
}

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

/// Turns one item on or off in the program configuration.
///
/// The items keep the order they are shown in.
pub fn set_item_enabled(cx: &mut App, item: PanelItem, enabled: bool) {
    let mut items = enabled_items(cx);
    items.retain(|current| *current != item);
    if enabled {
        items.push(item);
        items.sort_by_key(|current| ALL.iter().position(|it| *it == *current));
    }
    let keys: Vec<String> = items.iter().map(|item| item.key().to_string()).collect();
    ApplicationSettings::set_panel_items(cx, &keys);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_item_has_a_key_it_comes_back_from() {
        for item in ALL {
            assert_eq!(PanelItem::from_key(item.key()), Some(item));
        }
    }

    #[test]
    fn a_key_that_is_not_known_is_left_out() {
        assert_eq!(PanelItem::from_key("whatever"), None);
        assert_eq!(PanelItem::from_key(""), None);
    }

    #[test]
    fn the_items_have_names() {
        assert_eq!(PanelItem::Report.label(), "IP 综合报告");
        assert_eq!(PanelItem::Traffic.label(), "流量");
        assert_eq!(PanelItem::Memory.label(), "内存");
    }
}
