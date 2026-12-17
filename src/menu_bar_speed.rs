//! The speed on the icon of the menu bar (macOS).
//!
//! The icon of the menu bar is a picture, so the speed has to be drawn onto
//! it. The picture is a template: the system paints it in the colour of the
//! menu bar, so only the alpha channel of the picture matters and everything
//! in it is black.
//!
//! The picture is drawn here, in the program, and not by the system: the
//! letters come from a font of the system, but drawing them is plain Rust, so
//! the result can be looked at on any computer.
//!
//! The speed is written in two lines: the line on top is the way up and the
//! line under it the way down. Two lines take less room sideways than one
//! line with both speeds in it, and the menu bar of a laptop is narrow.

use std::sync::OnceLock;

use image::RgbaImage;
use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Transform};
use ttf_parser::{Face, GlyphId, OutlineBuilder};

/// The icon of the application in the menu bar, at twice the size.
const ICON: &[u8] = include_bytes!("icon/macos/menubar/CatHeadTemplate@2x.png");

/// The size of the icon, in pixels.
const ICON_SIZE: u32 = 32;

/// The space between the icon and the speed, in pixels.
const GAP: f32 = 4.0;

/// The size of the letters, in pixels.
const LETTER_SIZE: f32 = 16.0;

/// The width of the triangle that says the direction, in pixels.
const ARROW_WIDTH: f32 = 6.0;

/// The height of the triangle that says the direction, in pixels.
const ARROW_HEIGHT: f32 = 5.0;

/// The height of one line of the speed, in pixels.
const LINE_HEIGHT: f32 = 16.0;

/// Where the letters of the first line stand, in pixels.
const FIRST_BASELINE: f32 = 13.0;

/// Where the letters of the second line stand, in pixels.
const SECOND_BASELINE: f32 = 29.0;

/// The fonts the letters are drawn with, in the order they are tried.
///
/// The speed is written very small in the menu bar (the picture is drawn at
/// twice the size, so the letters are about eight points), so the fonts that
/// are made for small letters on a screen come first: Verdana and Tahoma have
/// a large x-height and open shapes, and stay readable where Arial blurs.
/// Every system has fonts of its own; the first one that can be read is used.
/// A computer without any of them shows no speed in its menu bar.
#[cfg(target_os = "macos")]
const FONTS: &[&str] = &[
    "/System/Library/Fonts/Supplemental/Verdana.ttf",
    "/System/Library/Fonts/Supplemental/Tahoma.ttf",
    "/System/Library/Fonts/HelveticaNeue.ttc",
    "/System/Library/Fonts/Supplemental/Arial.ttf",
    "/System/Library/Fonts/Helvetica.ttc",
    "/Library/Fonts/Arial.ttf",
];
#[cfg(target_os = "windows")]
const FONTS: &[&str] = &[
    "C:\\Windows\\Fonts\\verdana.ttf",
    "C:\\Windows\\Fonts\\tahoma.ttf",
    "C:\\Windows\\Fonts\\segoeui.ttf",
    "C:\\Windows\\Fonts\\arial.ttf",
];
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
const FONTS: &[&str] = &[];

/// The two lines the icon shows for this speed.
///
/// The lines, and not the numbers: the picture is the same picture as long as
/// the two lines are the same, so whoever decides whether to draw at all
/// compares these.
pub fn labels(up: u64, down: u64) -> (String, String) {
    (compact(up), compact(down))
}

/// Draws the icon of the menu bar with the speed on it.
///
/// The two lines come in already written (`labels`), so that what is drawn is
/// exactly what the caller decided was worth drawing. The picture is a
/// template: everything in it is black and only the alpha channel matters.
/// When the letters cannot be drawn, nothing is returned: the plain icon of
/// the application stays in the menu bar then.
pub fn render(labels: &(String, String)) -> Option<RgbaImage> {
    let face = font()?;
    let scale = LETTER_SIZE / face.units_per_em() as f32;
    // The room the speed takes: three numbers and a letter.
    let digit = widest(&face, scale, "0123456789")?;
    let unit = widest(&face, scale, "BKMG")?;
    let arrow_x = ICON_SIZE as f32 + GAP;
    let right = arrow_x + ARROW_WIDTH + GAP + digit * 3.0 + unit;
    let width = right.ceil() as u32;

    let mut picture = RgbaImage::new(width, ICON_SIZE);
    draw_the_icon(&mut picture);

    let mut letters = Pixmap::new(width, ICON_SIZE)?;
    draw_the_arrow(&mut letters, arrow_x, LINE_HEIGHT / 2.0, true);
    draw_the_arrow(
        &mut letters,
        arrow_x,
        LINE_HEIGHT + LINE_HEIGHT / 2.0,
        false,
    );
    draw_the_line(&mut letters, &face, scale, &labels.0, right, FIRST_BASELINE);
    draw_the_line(
        &mut letters,
        &face,
        scale,
        &labels.1,
        right,
        SECOND_BASELINE,
    );
    paint_the_letters(&mut picture, &letters);
    Some(picture)
}

/// The speed in a few characters: `0B`, `12K`, `1.2M`, `3.4G`.
///
/// It is never longer than four characters, so the icon of the menu bar keeps
/// its width when the speed changes.
///
/// Everything below a kilobyte a second is `0B`. A machine that is doing
/// nothing still has the heartbeat of its own programs going through the core,
/// and those few hundred bytes a second change every second — the icon would
/// then be drawn again every second for a number nobody reads, and drawing it
/// is what costs. What the icon answers is whether the connection is doing
/// something and how much; under a kilobyte a second it does nothing.
fn compact(bytes: u64) -> String {
    // The floor is shared with the floating window, so the two displays agree
    // on what counts as nothing.
    let bytes = crate::features::core_stats::shown_rate(bytes);
    if bytes == 0 {
        return "0B".to_string();
    }
    let value = bytes as f64;
    let kilo = value / 1024.0;
    if kilo < 1000.0 {
        return with_letter(kilo, "K");
    }
    let mega = kilo / 1024.0;
    if mega < 1000.0 {
        return with_letter(mega, "M");
    }
    let giga = mega / 1024.0;
    if giga < 1000.0 {
        return with_letter(giga, "G");
    }
    let tera = giga / 1024.0;
    if tera < 1000.0 {
        return with_letter(tera, "T");
    }
    "999T".to_string()
}

/// The number with its letter: one decimal below ten, none above.
fn with_letter(value: f64, letter: &str) -> String {
    if value < 10.0 {
        format!("{value:.1}{letter}")
    } else {
        format!("{value:.0}{letter}")
    }
}

/// The icon of the application, decoded once.
///
/// The picture is drawn every time the speed changes, and decoding the same
/// file every time is work that is not needed.
fn icon() -> Option<&'static RgbaImage> {
    static DECODED: OnceLock<Option<RgbaImage>> = OnceLock::new();
    DECODED
        .get_or_init(|| {
            image::load_from_memory(ICON)
                .ok()
                .map(|icon| icon.to_rgba8())
        })
        .as_ref()
}

/// Puts the icon of the application on the picture.
fn draw_the_icon(picture: &mut RgbaImage) {
    let Some(icon) = icon() else {
        return;
    };
    for (x, y, pixel) in icon.enumerate_pixels() {
        if x >= picture.width() || y >= picture.height() {
            continue;
        }
        picture.put_pixel(x, y, *pixel);
    }
}

/// Draws the triangle that says which way the speed goes.
fn draw_the_arrow(letters: &mut Pixmap, x: f32, center: f32, up: bool) {
    let half = ARROW_WIDTH / 2.0;
    let mut builder = PathBuilder::new();
    if up {
        builder.move_to(x + half, center - ARROW_HEIGHT / 2.0);
        builder.line_to(x, center + ARROW_HEIGHT / 2.0);
        builder.line_to(x + ARROW_WIDTH, center + ARROW_HEIGHT / 2.0);
    } else {
        builder.move_to(x + half, center + ARROW_HEIGHT / 2.0);
        builder.line_to(x, center - ARROW_HEIGHT / 2.0);
        builder.line_to(x + ARROW_WIDTH, center - ARROW_HEIGHT / 2.0);
    }
    builder.close();
    if let Some(path) = builder.finish() {
        letters.fill_path(
            &path,
            &Paint::default(),
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
}

/// Draws one line of the speed.
///
/// The line ends where the room of the speed ends, so the letters of the two
/// lines stand above one another even when they are of different widths.
fn draw_the_line(
    letters: &mut Pixmap,
    face: &Face,
    scale: f32,
    text: &str,
    right: f32,
    baseline: f32,
) {
    let mut x = right - width_of(face, scale, text);
    for letter in text.chars() {
        let Some(id) = face.glyph_index(letter) else {
            continue;
        };
        let mut builder = PathBuilder::new();
        let mut sink = Sink {
            builder: &mut builder,
            scale,
            x,
            baseline,
        };
        let _ = face.outline_glyph(id, &mut sink);
        if let Some(path) = builder.finish() {
            letters.fill_path(
                &path,
                &Paint::default(),
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
        x += advance_of(face, scale, id);
    }
}

/// Puts the letters on the picture.
///
/// The letters are black like the icon, so only how much of the picture they
/// cover is of interest.
fn paint_the_letters(picture: &mut RgbaImage, letters: &Pixmap) {
    for (x, y, pixel) in picture.enumerate_pixels_mut() {
        let Some(letter) = letters.pixel(x, y) else {
            continue;
        };
        let alpha = letter.alpha();
        if alpha > pixel.0[3] {
            pixel.0[3] = alpha;
        }
    }
}

/// Turns the outline of a letter into a path on the picture.
struct Sink<'a> {
    /// The path that is being built.
    builder: &'a mut PathBuilder,
    /// How many pixels a unit of the font is.
    scale: f32,
    /// Where the letter stands, in pixels.
    x: f32,
    /// Where the line of the letter stands, in pixels.
    baseline: f32,
}

impl OutlineBuilder for Sink<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        self.builder.move_to(self.px(x), self.py(y));
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.builder.line_to(self.px(x), self.py(y));
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.builder
            .quad_to(self.px(x1), self.py(y1), self.px(x), self.py(y));
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.builder.cubic_to(
            self.px(x1),
            self.py(y1),
            self.px(x2),
            self.py(y2),
            self.px(x),
            self.py(y),
        );
    }

    fn close(&mut self) {
        self.builder.close();
    }
}

impl Sink<'_> {
    /// A point of the font, in pixels.
    fn px(&self, x: f32) -> f32 {
        self.x + x * self.scale
    }

    /// A point of the font, in pixels: the font counts from the bottom of the
    /// line and the picture from the top.
    fn py(&self, y: f32) -> f32 {
        self.baseline - y * self.scale
    }
}

/// The letters of the system.
///
/// The first font that can be read is used.
fn font() -> Option<Face<'static>> {
    static FONT: OnceLock<Option<Vec<u8>>> = OnceLock::new();
    let bytes = FONT.get_or_init(|| FONTS.iter().find_map(|path| std::fs::read(path).ok()));
    let bytes = bytes.as_ref()?;
    Face::parse(bytes, 0).ok()
}

/// How wide the text is, in pixels.
fn width_of(face: &Face, scale: f32, text: &str) -> f32 {
    text.chars()
        .filter_map(|letter| face.glyph_index(letter))
        .map(|id| advance_of(face, scale, id))
        .sum()
}

/// How wide the widest of the letters is, in pixels.
fn widest(face: &Face, scale: f32, letters: &str) -> Option<f32> {
    letters
        .chars()
        .filter_map(|letter| face.glyph_index(letter))
        .map(|id| advance_of(face, scale, id))
        .fold(None, |widest: Option<f32>, width| {
            Some(widest.map_or(width, |widest| widest.max(width)))
        })
}

/// How much room a letter takes, in pixels.
fn advance_of(face: &Face, scale: f32, id: GlyphId) -> f32 {
    face.glyph_hor_advance(id)
        .map(|advance| advance as f32 * scale)
        .unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The speed is short enough to fit in the menu bar.
    #[test]
    fn the_speed_is_never_longer_than_four_characters() {
        for bytes in [
            0,
            1,
            999,
            1000,
            1024,
            1024 * 999,
            1024 * 1024,
            1024 * 1024 * 1024,
            u64::MAX,
        ] {
            let text = compact(bytes);
            assert!(text.len() <= 4, "the speed {text} is too long");
        }
    }

    /// The speed says how big it is.
    ///
    /// Below a kilobyte a second it says nothing: that is the heartbeat of a
    /// machine that is idle, and saying it would cost a drawing every second.
    #[test]
    fn the_speed_is_readable() {
        assert_eq!(compact(0), "0B");
        assert_eq!(compact(1), "0B");
        assert_eq!(compact(999), "0B");
        assert_eq!(compact(1023), "0B");
        assert_eq!(compact(1024), "1.0K");
        assert_eq!(compact(1024 * 100), "100K");
        assert_eq!(compact(1024 * 1024), "1.0M");
        assert_eq!(compact(1024 * 1024 * 1024), "1.0G");
    }

    /// The picture has the icon on the left and the speed on the right.
    #[test]
    fn the_picture_carries_the_icon_and_the_speed() {
        let Some(picture) = render(&labels(1024 * 1024 * 3, 1024 * 512)) else {
            // A computer without a font of its own has no picture to look at.
            return;
        };
        assert_eq!(picture.height(), ICON_SIZE);
        assert!(picture.width() > ICON_SIZE);
        // The icon is on the left: something is drawn there.
        let icon = (0..ICON_SIZE)
            .flat_map(|y| (0..ICON_SIZE).map(move |x| (x, y)))
            .filter(|(x, y)| picture.get_pixel(*x, *y).0[3] > 0)
            .count();
        assert!(icon > 0, "the icon is not on the picture");
        // The speed is on the right: something is drawn there too.
        let speed = (ICON_SIZE..picture.width())
            .flat_map(|x| (0..ICON_SIZE).map(move |y| (x, y)))
            .filter(|(x, y)| picture.get_pixel(*x, *y).0[3] > 0)
            .count();
        assert!(speed > 0, "the speed is not on the picture");
    }

    /// The picture is written out, so it can be looked at.
    #[test]
    fn the_picture_is_written_out() {
        let Some(picture) = render(&labels(1024 * 1024 * 3, 1024 * 512)) else {
            return;
        };
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
        let _ = std::fs::create_dir_all(&folder);
        let _ = picture.save(folder.join("menu-bar-speed.png"));
    }
}
