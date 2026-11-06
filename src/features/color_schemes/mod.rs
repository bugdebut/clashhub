//! The color schemes the application offers.
//!
//! A scheme is a pair of themes: a light one and a dark one, so the mode can
//! be switched without leaving the scheme. The files come from the theme
//! folder of GPUI Kit (<https://github.com/longbridge/gpui-kit/tree/main/themes>)
//! and are shipped with the application, so a scheme is there from the first
//! start.

use std::rc::Rc;

use gpui_kit::component::theme::{ThemeConfig, ThemeMode, ThemeSet};

/// The scheme the application starts with.
pub const DEFAULT_SCHEME: &str = "macos-classic";

/// The theme files that come with the application, from the theme folder of
/// GPUI Kit.
const BUNDLED: &[(&str, &str)] = &[
    (
        "adventure",
        include_str!("../../config/themes/adventure.json"),
    ),
    ("alduin", include_str!("../../config/themes/alduin.json")),
    (
        "asciinema",
        include_str!("../../config/themes/asciinema.json"),
    ),
    ("aurora", include_str!("../../config/themes/aurora.json")),
    ("ayu", include_str!("../../config/themes/ayu.json")),
    (
        "catppuccin",
        include_str!("../../config/themes/catppuccin.json"),
    ),
    (
        "everforest",
        include_str!("../../config/themes/everforest.json"),
    ),
    (
        "fahrenheit",
        include_str!("../../config/themes/fahrenheit.json"),
    ),
    ("flexoki", include_str!("../../config/themes/flexoki.json")),
    ("gruvbox", include_str!("../../config/themes/gruvbox.json")),
    ("harper", include_str!("../../config/themes/harper.json")),
    ("hybrid", include_str!("../../config/themes/hybrid.json")),
    (
        "jellybeans",
        include_str!("../../config/themes/jellybeans.json"),
    ),
    ("kibble", include_str!("../../config/themes/kibble.json")),
    (
        "macos-classic",
        include_str!("../../config/themes/macos-classic.json"),
    ),
    (
        "mellifluous",
        include_str!("../../config/themes/mellifluous.json"),
    ),
    ("molokai", include_str!("../../config/themes/molokai.json")),
    (
        "solarized",
        include_str!("../../config/themes/solarized.json"),
    ),
    (
        "spaceduck",
        include_str!("../../config/themes/spaceduck.json"),
    ),
    (
        "tokyonight",
        include_str!("../../config/themes/tokyonight.json"),
    ),
    (
        "twilight",
        include_str!("../../config/themes/twilight.json"),
    ),
];

/// A color scheme: the light and the dark theme that belong together.
#[derive(Clone, Debug)]
pub struct ColorScheme {
    /// The key of the scheme: the name of its file.
    pub key: String,
    /// The name shown.
    pub name: String,
    /// The light theme of the scheme.
    pub light: Option<Rc<ThemeConfig>>,
    /// The dark theme of the scheme.
    pub dark: Option<Rc<ThemeConfig>>,
}

impl ColorScheme {
    /// The theme of the scheme for the given mode.
    pub fn theme(&self, mode: ThemeMode) -> Option<&Rc<ThemeConfig>> {
        match mode {
            ThemeMode::Light => self.light.as_ref(),
            ThemeMode::Dark => self.dark.as_ref(),
        }
    }

    /// Whether the scheme has a theme for the given mode.
    pub fn has(&self, mode: ThemeMode) -> bool {
        self.theme(mode).is_some()
    }

    /// The mode of the scheme, when it has only one.
    ///
    /// A scheme with both modes has no single mode, so this is `None`.
    pub fn only_mode(&self) -> Option<ThemeMode> {
        match (self.light.is_some(), self.dark.is_some()) {
            (true, false) => Some(ThemeMode::Light),
            (false, true) => Some(ThemeMode::Dark),
            _ => None,
        }
    }

    /// The colors of the theme for the given mode, as the preview shows them.
    pub fn preview(&self, mode: ThemeMode) -> Vec<gpui_kit::Hsla> {
        let Some(config) = self.theme(mode) else {
            return Vec::new();
        };
        let colors = &config.colors;
        let mut preview = Vec::new();
        for value in [
            colors.accent.as_ref(),
            colors.background.as_ref(),
            colors.foreground.as_ref(),
            colors.border.as_ref(),
        ]
        .into_iter()
        .flatten()
        {
            if let Ok(color) = gpui_kit::component::theme::try_parse_color(value) {
                preview.push(color);
            }
        }
        preview
    }
}

/// The schemes the application offers, in the order they are shown.
pub fn bundled() -> Vec<ColorScheme> {
    BUNDLED
        .iter()
        .filter_map(|(key, content)| parse(key, content))
        .collect()
}

/// The schemes that have a theme for the given mode.
///
/// A scheme with only a light theme is of no use in dark mode, and the other
/// way around, so the picker shows only the schemes of the mode in use.
pub fn bundled_for(mode: ThemeMode) -> Vec<ColorScheme> {
    bundled()
        .into_iter()
        .filter(|scheme| scheme.has(mode))
        .collect()
}

/// The scheme with this key.
pub fn find(key: &str) -> Option<ColorScheme> {
    bundled().into_iter().find(|scheme| scheme.key == key)
}

/// Reads one theme file.
fn parse(key: &str, content: &str) -> Option<ColorScheme> {
    let set: ThemeSet = serde_json::from_str(content).ok()?;
    let mut light = None;
    let mut dark = None;
    for theme in &set.themes {
        let config = Rc::new(theme.clone());
        match theme.mode {
            ThemeMode::Light => light = Some(config),
            ThemeMode::Dark => dark = Some(config),
        }
    }
    Some(ColorScheme {
        key: key.to_string(),
        name: set.name.to_string(),
        light,
        dark,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_schemes_come_with_the_application() {
        let schemes = bundled();
        assert!(schemes.len() >= 20, "the theme folder has more schemes");
        assert!(
            schemes.iter().any(|scheme| scheme.key == DEFAULT_SCHEME),
            "the default scheme is one of them"
        );
    }

    #[test]
    fn a_scheme_has_a_light_and_a_dark_theme() {
        let scheme = find(DEFAULT_SCHEME).unwrap();
        assert!(scheme.light.is_some(), "{:?}", scheme.name);
        assert!(scheme.dark.is_some(), "{:?}", scheme.name);
        assert!(scheme.theme(ThemeMode::Light).is_some());
        assert!(scheme.theme(ThemeMode::Dark).is_some());
    }

    #[test]
    fn the_preview_has_colors() {
        let scheme = find(DEFAULT_SCHEME).unwrap();
        assert!(!scheme.preview(ThemeMode::Light).is_empty());
        assert!(!scheme.preview(ThemeMode::Dark).is_empty());
    }

    #[test]
    fn an_unknown_scheme_is_not_found() {
        assert!(find("no-such-scheme").is_none());
    }

    #[test]
    fn the_schemes_of_a_mode_are_the_ones_that_have_it() {
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            let listed = bundled_for(mode);
            assert!(!listed.is_empty(), "{mode:?} has schemes");
            assert!(
                listed.iter().all(|scheme| scheme.has(mode)),
                "{mode:?} lists only schemes that have it"
            );
            assert_eq!(
                listed.len(),
                bundled().iter().filter(|scheme| scheme.has(mode)).count(),
                "{mode:?} lists every scheme that has it"
            );
        }
    }

    #[test]
    fn a_scheme_with_one_mode_names_it() {
        let dark_only = bundled()
            .into_iter()
            .find(|scheme| scheme.only_mode() == Some(ThemeMode::Dark))
            .expect("a scheme with only a dark theme");
        assert!(dark_only.has(ThemeMode::Dark));
        assert!(!dark_only.has(ThemeMode::Light));

        let light_only = bundled()
            .into_iter()
            .find(|scheme| scheme.only_mode() == Some(ThemeMode::Light))
            .expect("a scheme with only a light theme");
        assert!(light_only.has(ThemeMode::Light));
        assert!(!light_only.has(ThemeMode::Dark));

        assert_eq!(find(DEFAULT_SCHEME).unwrap().only_mode(), None);
    }
}
