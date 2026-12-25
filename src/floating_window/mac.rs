//! The floating window on macOS: a window of the system.
//!
//! A small window on the desktop, with the score of the address the machine
//! goes out by and the traffic of the core. It is drawn out of layers of text:
//! writing a new string into a layer costs about a tenth of a millisecond,
//! where a new picture of the framework costs six — both were measured, see
//! `docs/designs/floating-window-implementation.md`. That price is why this
//! window is not a window of the framework at all.
//!
//! Everything here runs on the main thread: the window and the layers are
//! things of the system that may only be touched there, so they live in thread
//! local storage rather than in a `static` of their own.

use std::cell::RefCell;

use futures::channel::mpsc::UnboundedSender;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{define_class, msg_send, MainThreadOnly};
use objc2_app_kit::{
    NSBackingStoreType, NSColor, NSEvent, NSFont, NSPanel, NSScreen, NSView,
    NSWindowCollectionBehavior, NSWindowLevel, NSWindowStyleMask,
};
use objc2_foundation::{MainThreadMarker, NSPoint, NSRect, NSSize, NSString};
use objc2_quartz_core::{
    kCAAlignmentCenter, kCAAlignmentLeft, CALayer, CATextLayer, CATextLayerAlignmentMode,
    CATransaction,
};

use crate::floating_window::{Colour, Labels, GAP, HEIGHT, PADDING, RATE_FONT, WIDTH};

/// The level the Dock draws at.
///
/// The system does not name this number any more — the constant of the Dock is
/// deprecated — but the Dock is still drawn at this level, and the place where
/// the minimized windows are drawn is drawn there too.
const DOCK_LEVEL: NSWindowLevel = 20;

/// The level of the floating window.
///
/// The window is a note on the desktop, so it is above the ordinary windows.
/// It is also above the Dock: the Dock has a level of its own, and the place
/// where the minimized windows are drawn — the place a window goes to when it
/// is minimized — is drawn there. A note below that level would be covered by
/// the Dock exactly when the main window is minimized.
///
/// The menu bar is above it (24), so the note never lies over it.
pub const LEVEL: NSWindowLevel = DOCK_LEVEL + 1;

/// The side of the little square the score is written in.
const SCORE: f32 = 24.0;
/// How round the corners of the window are, in points.
const CORNER: f64 = 10.0;
/// How round the corners of the square of the score are, in points.
const SQUARE_CORNER: f64 = 6.0;
/// The size of the score.
const SCORE_FONT_SIZE: f64 = 11.0;
/// The size of the two rates.
const RATE_FONT_SIZE: f64 = 9.0;
/// How tall a line of a rate is, in points.
const LINE: f64 = 12.0;

/// Something the user did with the window, for the program to act on.
///
/// The window of the system is handled by the system in the main thread, but
/// what the user does with it belongs to the program — opening the main window,
/// remembering where the note was left — and the program is only reachable
/// from its own loop. So the window sends these over a channel instead of
/// doing the work itself.
#[derive(Clone, Debug)]
pub enum Event {
    /// The note was pressed twice: the main window comes up.
    OpenMainWindow,
    /// The note was right-clicked: the panel of the menu bar icon comes up.
    OpenPanel,
    /// The note was put down at this place, in points from the top left of the
    /// primary display.
    Moved(f32, f32),
}

/// The place the pointer was pressed, and where the window was then.
struct Drag {
    origin: NSPoint,
    pointer: NSPoint,
}

/// The window and the layers in it.
struct Window {
    panel: Retained<NSPanel>,
    /// What the layers of this window have been told, so nothing is told twice.
    painted: Option<Labels>,
    /// The rounded plate the other layers are on.
    plate: Retained<CALayer>,
    square: Retained<CALayer>,
    score: Retained<CATextLayer>,
    up: Retained<CATextLayer>,
    down: Retained<CATextLayer>,
    events: UnboundedSender<Event>,
}

thread_local! {
    /// The window of the program, when it is open.
    ///
    /// It is thread local and not a `static`: a window of the system may only
    /// be touched in the main thread, so it cannot be shared between threads.
    static WINDOW: RefCell<Option<Window>> = const { RefCell::new(None) };
    /// Where the pointer went down, while the button is held.
    static DRAG: RefCell<Option<Drag>> = const { RefCell::new(None) };
}

/// Whether the floating window is open.
pub fn is_open() -> bool {
    WINDOW.with(|window| window.borrow().is_some())
}

/// Opens the floating window at this place, in points from the top left of the
/// primary display.
///
/// The window is a note on the desktop: it takes no focus, it is not
/// minimized, it stays on every space, and it is drawn without a shadow.
pub fn open(
    place: (f32, f32),
    labels: &Labels,
    events: UnboundedSender<Event>,
) -> Result<(), String> {
    let Some(mtm) = MainThreadMarker::new() else {
        return Err("不在主线程上".to_string());
    };
    if is_open() {
        return Ok(());
    }
    let Some(screen_height) = screen_height(mtm) else {
        return Err("找不到屏幕".to_string());
    };
    // The coordinates of the system count from the bottom of the screen, the
    // ones of the program from the top.
    let frame = NSRect::new(
        NSPoint::new(
            place.0 as f64,
            screen_height - place.1 as f64 - HEIGHT as f64,
        ),
        NSSize::new(WIDTH as f64, HEIGHT as f64),
    );
    // The window draws its own background, so the system draws none: no
    // title bar, no frame, and no blurry backdrop behind it.
    let panel = NSPanel::initWithContentRect_styleMask_backing_defer(
        NSPanel::alloc(mtm),
        frame,
        NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel,
        NSBackingStoreType::Buffered,
        false,
    );
    // The window is closed by the program and not by the system, so the
    // program keeps the last reference to it.
    unsafe { panel.setReleasedWhenClosed(false) };
    // A panel that floats puts itself at the level of the floating windows, so
    // the level of the note has to be asked for after this, not before.
    panel.setFloatingPanel(true);
    panel.setLevel(LEVEL);
    panel.setOpaque(false);
    // The window draws everything it shows, and the corners are where it draws
    // nothing — so the window itself must have no colour at all. Leaving the
    // colour empty (nil) does not mean transparent here: the window falls back
    // to the colour of the theme, which in the dark one is nearly black, and
    // that is what showed as four dark wedges where the corners are round.
    panel.setBackgroundColor(Some(&NSColor::clearColor()));
    panel.setHasShadow(false);
    // A click on the note does not take the focus from the window the user is
    // working in.
    panel.setBecomesKeyOnlyIfNeeded(true);
    // The note is on the desktop of every space, over the programs that take
    // the whole screen as well.
    panel.setCollectionBehavior(
        NSWindowCollectionBehavior::CanJoinAllSpaces
            | NSWindowCollectionBehavior::Stationary
            | NSWindowCollectionBehavior::FullScreenAuxiliary,
    );
    panel.setIgnoresMouseEvents(false);

    let view: Retained<FloatingView> = unsafe {
        msg_send![
            FloatingView::alloc(mtm),
            initWithFrame: NSRect::new(
                NSPoint::new(0.0, 0.0),
                NSSize::new(WIDTH as f64, HEIGHT as f64)
            )
        ]
    };
    view.setWantsLayer(true);
    let Some(root) = view.layer() else {
        return Err("浮窗的视图没有图层".to_string());
    };
    let content: &NSView = &view;
    panel.setContentView(Some(content));
    let scale = panel.backingScaleFactor();
    root.setContentsScale(scale);

    // The rounded plate is a layer of its own, and not the layer of the view:
    // that layer is where AppKit keeps the picture of the window, and a window
    // whose corners are rounded by it is given a picture with the corners
    // filled in — the four corners then show as dark wedges. A layer of its
    // own is rounded and there is nothing behind it but the desktop.
    let plate = CALayer::new();
    plate.setContentsScale(scale);
    plate.setCornerRadius(CORNER);
    plate.setMasksToBounds(true);
    plate.setFrame(NSRect::new(
        NSPoint::new(0.0, 0.0),
        NSSize::new(WIDTH as f64, HEIGHT as f64),
    ));
    root.addSublayer(&plate);

    let square = CALayer::new();
    square.setContentsScale(scale);
    square.setCornerRadius(SQUARE_CORNER);
    plate.addSublayer(&square);

    // SAFETY: these are strings the system hands out, and they are never
    // written to.
    let (center, left) = unsafe { (kCAAlignmentCenter, kCAAlignmentLeft) };
    let score = text_layer(&plate, scale, SCORE_FONT_SIZE, center);
    let up = text_layer(&plate, scale, RATE_FONT_SIZE, left);
    let down = text_layer(&plate, scale, RATE_FONT_SIZE, left);
    place_the_layers(&square, &score, &up, &down);

    let window = Window {
        panel,
        painted: None,
        plate,
        square,
        score,
        up,
        down,
        events,
    };
    WINDOW.with(|slot| *slot.borrow_mut() = Some(window));
    paint(labels);
    WINDOW.with(|window| {
        if let Some(window) = window.borrow().as_ref() {
            window.panel.orderFrontRegardless();
            // The system gives a window a shadow and a colour of its own when
            // it is shown the first time, whatever it was told before: both
            // are taken away again here, after the window is on the screen.
            window.panel.setOpaque(false);
            window
                .panel
                .setBackgroundColor(Some(&NSColor::clearColor()));
            window.panel.setHasShadow(false);
        }
    });
    Ok(())
}

/// Closes the floating window.
pub fn close() {
    let window = WINDOW.with(|slot| slot.borrow_mut().take());
    if let Some(window) = window {
        window.panel.orderOut(None);
    }
    DRAG.with(|drag| *drag.borrow_mut() = None);
}

/// Where the window is right now, in points from the top left of the primary
/// display.
///
/// The frame of the window of the system is the truth: the remembered setting
/// can lag behind it, and it is clamped to the primary display, so a note put
/// on another display would report the wrong place.
pub fn bounds() -> Option<(f32, f32, f32, f32)> {
    let height = MainThreadMarker::new().and_then(screen_height)?;
    WINDOW.with(|slot| {
        let slot = slot.borrow();
        let window = slot.as_ref()?;
        let frame = window.panel.frame();
        Some(top_left_frame(
            frame.origin.x,
            frame.origin.y,
            frame.size.width,
            frame.size.height,
            height,
        ))
    })
}

/// A frame of the system (origin at the bottom left of the screen) in the
/// points of the program (origin at the top left).
fn top_left_frame(
    origin_x: f64,
    origin_y: f64,
    width: f64,
    height: f64,
    screen_height: f64,
) -> (f32, f32, f32, f32) {
    (
        origin_x as f32,
        (screen_height - (origin_y + height)) as f32,
        width as f32,
        height as f32,
    )
}

/// Writes the score and the two rates into the window.
///
/// Nothing is written twice: a layer that is told the same thing again still
/// costs a picture.
pub fn paint(labels: &Labels) {
    WINDOW.with(|slot| {
        let mut slot = slot.borrow_mut();
        let Some(window) = slot.as_mut() else {
            return;
        };
        match &window.painted {
            Some(painted) if painted == labels => return,
            _ => {}
        }
        // The layers are written without the animations the system would
        // otherwise put on them: a note that rewrites two numbers does not
        // want a quarter of a second of fading for each number, and the fade
        // keeps the program drawing the window while it lasts.
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        // The colours of the theme are only rebuilt when the theme changes.
        let look_changed = window
            .painted
            .as_ref()
            .is_none_or(|painted| painted.look != labels.look);
        if look_changed {
            set_background(&window.plate, labels.look.background);
            set_border(&window.plate, labels.look.border);
            set_background(&window.square, labels.look.square);
            set_color(&window.score, labels.look.score);
            set_color(&window.up, labels.look.up);
            set_color(&window.down, labels.look.down);
            set_font(&window.score, &labels.look.font, SCORE_FONT_SIZE, true);
            set_font(&window.up, RATE_FONT, RATE_FONT_SIZE, false);
            set_font(&window.down, RATE_FONT, RATE_FONT_SIZE, false);
        }
        set_string(&window.score, &labels.score);
        set_string(&window.up, &labels.up);
        set_string(&window.down, &labels.down);
        CATransaction::commit();
        window.painted = Some(labels.clone());
    });
}

/// The layers of the window, one above the other, at their places.
fn place_the_layers(square: &CALayer, score: &CATextLayer, up: &CATextLayer, down: &CATextLayer) {
    let square_x = PADDING as f64;
    let text_x = (PADDING + SCORE + GAP) as f64;
    let text_width = (WIDTH - PADDING - (PADDING + SCORE + GAP)) as f64;
    let middle = (HEIGHT / 2.0) as f64;
    square.setFrame(NSRect::new(
        NSPoint::new(square_x, middle - SCORE as f64 / 2.0),
        NSSize::new(SCORE as f64, SCORE as f64),
    ));
    score.setFrame(NSRect::new(
        NSPoint::new(square_x, middle - LINE / 2.0),
        NSSize::new(SCORE as f64, LINE),
    ));
    up.setFrame(NSRect::new(
        NSPoint::new(text_x, middle + 1.0),
        NSSize::new(text_width, LINE),
    ));
    down.setFrame(NSRect::new(
        NSPoint::new(text_x, middle - 1.0 - LINE),
        NSSize::new(text_width, LINE),
    ));
}

/// A layer of text in the window.
///
/// The letters are put in the layer when the window is painted, because the
/// font of the theme is known then.
fn text_layer(
    above: &CALayer,
    scale: f64,
    size: f64,
    alignment: &CATextLayerAlignmentMode,
) -> Retained<CATextLayer> {
    let layer = CATextLayer::new();
    layer.setContentsScale(scale);
    layer.setFontSize(size);
    layer.setWrapped(false);
    layer.setAlignmentMode(alignment);
    above.addSublayer(&layer);
    layer
}

/// Tells a layer which string to draw.
fn set_string(layer: &CATextLayer, text: &str) {
    let string = NSString::from_str(text);
    // SAFETY: a string of the system is an object like any other, and the
    // layer only reads it.
    let object: &AnyObject = unsafe { &*(&*string as *const NSString as *const AnyObject) };
    unsafe { layer.setString(Some(object)) };
}

/// Tells the plate whether a line goes around it, and of what colour.
///
/// The light card draws the same 1px line as the card of the framework on the
/// other systems; the dark card draws none.
fn set_border(layer: &CALayer, border: Option<Colour>) {
    match border {
        Some(color) => {
            layer.setBorderWidth(1.0);
            layer.setBorderColor(Some(&system_color(color).CGColor()));
        }
        None => layer.setBorderWidth(0.0),
    }
}

/// Tells a layer of text which colour its letters are.
fn set_color(layer: &CATextLayer, color: Colour) {
    layer.setForegroundColor(Some(&system_color(color).CGColor()));
}

/// Tells a layer what colour its background is.
fn set_background(layer: &CALayer, color: Colour) {
    layer.setBackgroundColor(Some(&system_color(color).CGColor()));
}

/// Tells a layer of text which font its letters are in.
fn set_font(layer: &CATextLayer, name: &str, size: f64, bold: bool) {
    let font = font(name, size, bold);
    // The layer takes a thing of the system, which is a plain pointer and not
    // an object the runtime knows: a font is one of those, and the layer only
    // reads it.
    let pointer: *const std::ffi::c_void = &*font as *const NSFont as *const _;
    // SAFETY: the pointer is the font that was just made, and it lives until
    // the end of this call, which is all the layer needs.
    let _: () = unsafe { msg_send![layer, setFont: pointer] };
}

/// The font a name asks for, or the one the system uses.
fn font(name: &str, size: f64, bold: bool) -> Retained<NSFont> {
    if bold {
        return NSFont::boldSystemFontOfSize(size);
    }
    let asked = NSString::from_str(name);
    NSFont::fontWithName_size(&asked, size).unwrap_or_else(|| NSFont::systemFontOfSize(size))
}

/// The colour of the system that a colour of the program is.
fn system_color(color: Colour) -> Retained<NSColor> {
    NSColor::colorWithSRGBRed_green_blue_alpha(
        color.r as f64,
        color.g as f64,
        color.b as f64,
        color.a as f64,
    )
}

/// How tall the primary display is, in points.
fn screen_height(mtm: MainThreadMarker) -> Option<f64> {
    NSScreen::mainScreen(mtm).map(|screen| screen.frame().size.height)
}

/// Sends something the user did with the window to the program.
fn send(event: Event) {
    WINDOW.with(|window| {
        if let Some(window) = window.borrow().as_ref() {
            let _ = window.events.unbounded_send(event);
        }
    });
}

// The view of the window: the one that hears the pointer.
//
// The window of the framework is not used, so the presses on the note come
// here: a press starts a drag, and two presses in a row open the main window.
define_class!(
    // SAFETY: The superclass of the view is the view of the system, and this
    // class adds nothing to it but the presses of the pointer.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    struct FloatingView;

    impl FloatingView {
        /// A press on a window that is not the one the user works in still
        /// counts: the note is on the desktop and takes no focus.
        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _event: Option<&NSEvent>) -> bool {
            true
        }

        /// The button went down: either the start of a drag, or a second press
        /// that opens the main window.
        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            if event.clickCount() >= 2 {
                send(Event::OpenMainWindow);
                return;
            }
            let Some(window) = self.window() else {
                return;
            };
            DRAG.with(|drag| {
                *drag.borrow_mut() = Some(Drag {
                    origin: window.frame().origin,
                    pointer: NSEvent::mouseLocation(),
                })
            });
        }

        /// The right button went down: the panel of the menu bar icon comes up.
        #[unsafe(method(rightMouseDown:))]
        fn right_mouse_down(&self, _event: &NSEvent) {
            send(Event::OpenPanel);
        }

        /// The button is held: the window follows the pointer.
        #[unsafe(method(mouseDragged:))]
        fn mouse_dragged(&self, _event: &NSEvent) {
            let Some(start) = DRAG.with(|drag| drag.borrow().as_ref().map(|drag| (drag.origin, drag.pointer)))
            else {
                return;
            };
            let Some(window) = self.window() else {
                return;
            };
            let pointer = NSEvent::mouseLocation();
            window.setFrameOrigin(NSPoint::new(
                start.0.x + (pointer.x - start.1.x),
                start.0.y + (pointer.y - start.1.y),
            ));
        }

        /// The button came up: the window stays where it is, and the program
        /// is told where that is.
        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, _event: &NSEvent) {
            DRAG.with(|drag| *drag.borrow_mut() = None);
            let Some(window) = self.window() else {
                return;
            };
            let Some(height) = MainThreadMarker::new().and_then(screen_height) else {
                return;
            };
            let frame = window.frame();
            // The coordinates of the system count from the bottom of the
            // screen, the ones of the program from the top.
            let (x, y, _, _) = top_left_frame(
                frame.origin.x,
                frame.origin.y,
                frame.size.width,
                frame.size.height,
                height,
            );
            send(Event::Moved(x, y));
        }
    }
);

#[cfg(test)]
mod tests {
    use objc2_app_kit::NSMainMenuWindowLevel;

    use super::{top_left_frame, DOCK_LEVEL, LEVEL};

    /// The note is above the Dock, so the place where the minimized windows
    /// are drawn cannot cover it, and below the menu bar, so it never lies
    /// over the menu bar.
    #[test]
    fn the_level_of_the_floating_window_is_above_the_dock() {
        const { assert!(LEVEL > DOCK_LEVEL) };
        assert!(LEVEL < NSMainMenuWindowLevel);
    }

    /// The system counts from the bottom of the screen, the program from the
    /// top: the frame reported to the panel is measured from the top.
    #[test]
    fn the_frame_is_measured_from_the_top_of_the_screen() {
        assert_eq!(
            top_left_frame(100.0, 900.0, 128.0, 46.0, 1000.0),
            (100.0, 54.0, 128.0, 46.0)
        );
        assert_eq!(
            top_left_frame(-200.0, 1000.0, 128.0, 46.0, 1080.0),
            (-200.0, 34.0, 128.0, 46.0)
        );
    }
}
