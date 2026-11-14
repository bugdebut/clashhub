//! The flags of the countries, as pictures.
//!
//! The emoji of a flag cannot be drawn everywhere: macOS has no picture for the
//! flag of Taiwan and draws an empty frame in its place. So the flags are drawn
//! from the SVG of the `rs-grid-icons` crate (the flag icons of
//! [lipis/flag-icons](https://github.com/lipis/flag-icons) ✓, MIT ✓).
//!
//! A flag is drawn the first time it is asked for and kept afterwards ✓, so the
//! table does not draw it again in every frame ✓.

use std::collections::HashMap;
use std::sync::Arc;

use base64::Engine as _;
use gpui_kit::*;

/// The width of a flag on the screen.
pub const WIDTH: f32 = 16.;

/// The flags that were drawn.
#[derive(Default)]
pub struct FlagCache {
    flags: HashMap<String, Option<Arc<RenderImage>>>,
}

impl Global for FlagCache {}

/// The picture of the flag of a country.
///
/// The country is named by its two-letter code (`HK` ✓). A country without a
/// flag has no picture ✓.
pub fn flag(country: &str, cx: &mut App) -> Option<Arc<RenderImage>> {
    let drawn = cx.default_global::<FlagCache>().flags.get(country).cloned();
    if let Some(image) = drawn {
        return image;
    }
    let image = draw(country, cx);
    cx.default_global::<FlagCache>()
        .flags
        .insert(country.to_string(), image.clone());
    image
}

/// Draws the flag of a country.
fn draw(country: &str, cx: &mut App) -> Option<Arc<RenderImage>> {
    let svg = svg_of(country)?;
    let renderer = cx.svg_renderer();
    let parsed = renderer.parse_svg(&svg).ok()?;
    // The flag is drawn twice the size it is shown in, so it is sharp on a
    // screen with more pixels; the height follows from the shape of the flag.
    let size = Size {
        width: DevicePixels::from((WIDTH * 2.) as i32),
        height: DevicePixels::from(1),
    };
    renderer.render_parsed(&parsed, SvgSize::Size(size)).ok()
}

/// The SVG of the flag of a country.
///
/// The crate keeps the flags as data URIs, so the picture is taken out of the
/// base64 of the URI.
fn svg_of(country: &str) -> Option<Vec<u8>> {
    let uri = rs_grid_icons::flag_data_uri(country)?;
    let encoded = uri.split_once(',')?.1;
    base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .ok()
}

#[cfg(test)]
mod tests {
    use super::svg_of;

    #[test]
    fn the_flag_of_a_country_is_an_svg() {
        let svg = svg_of("HK").expect("the flag of Hong Kong");
        let text = String::from_utf8_lossy(&svg);
        assert!(text.contains("<svg"), "the flag is not an SVG: {text}");
    }

    #[test]
    fn a_country_without_a_flag_has_none() {
        assert!(svg_of("ZZ").is_none());
        assert!(svg_of("").is_none());
    }
}
