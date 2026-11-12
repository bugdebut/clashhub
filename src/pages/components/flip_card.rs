//! A card that slides to its place when it moves.
//!
//! The node page shows its cards in a grid. When the sort changes, another
//! subscription is picked, or the window becomes wider, the cards change
//! places. Without a transition they jump. This element remembers where the
//! card was and draws it there for a moment, so that the card looks like it
//! slides to its new place.
//!
//! A card that moves too far to slide — the whole list changes its order, for
//! example — fades out and fades in again instead. Sliding over several
//! screens would leave the page empty for most of the movement.
//!
//! The movement is only drawn: the card keeps its place in the grid, so the
//! layout of the page does not change while the cards move. The page can
//! still be scrolled and the cards can still be clicked while they slide.

use gpui_kit::base::StyledExt as _;
use gpui_kit::*;
use std::time::{Duration, Instant};

/// How long a card takes to slide to its new place.
const SLIDE: Duration = Duration::from_millis(240);

/// The smallest move that counts as a move.
///
/// The place of a card is read from the layout, which puts it on the pixel
/// grid. A card that stands still can therefore be a fraction of a pixel off
/// from the frame before. That is not a move.
const MIN_MOVE: f32 = 1.0;

/// A card that slides to its place when it moves.
///
/// The id must be the same for the same card, so that the card remembers where
/// it was: an id that follows the place of the card would make every card
/// start sliding whenever the order changes.
pub struct FlipCard {
    /// The id of the card.
    id: SharedString,
    /// The card itself.
    child: Option<AnyElement>,
}

/// What one card remembers between the frames.
#[derive(Default)]
struct CardState {
    /// Where the card was, relative to the grid it is in.
    ///
    /// The place is relative, so that scrolling the page does not look like
    /// the cards moving.
    place: Option<Point<Pixels>>,
    /// How far the card is from the place it came from.
    from: Point<Pixels>,
    /// When the card started to move.
    started: Option<Instant>,
    /// Whether the card moves too far to slide.
    far: bool,
}

impl FlipCard {
    /// Wraps a card, so that it slides to its place when it moves.
    pub fn new(id: impl Into<SharedString>, child: impl IntoElement) -> Self {
        Self {
            id: id.into(),
            child: Some(child.into_element().into_any_element()),
        }
    }
}

impl IntoElement for FlipCard {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for FlipCard {
    type RequestLayoutState = AnyElement;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some(ElementId::Name(self.id.clone()))
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        global_id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        // The card sits in a box of its own: the box is what fades, and the box
        // is what the grid holds. The card inside the box takes the place of
        // the box, so the card is as big as it was before.
        let opacity = window.with_element_state(
            global_id.expect("the card must have an id"),
            |state: Option<CardState>, _| {
                let state = state.unwrap_or_default();
                (state.opacity(Instant::now()), state)
            },
        );
        let card = self.child.take().expect("the card is laid out once");
        let mut box_ = div()
            .v_flex()
            .min_w_0()
            .opacity(opacity)
            .child(card)
            .into_any_element();
        // The box is the card in the grid: it takes the place the grid gives
        // it, and the card inside the box takes the place of the box.
        let layout_id = box_.request_layout(window, cx);
        (layout_id, box_)
    }

    fn prepaint(
        &mut self,
        global_id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        box_: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        // Where the card is, without the scroll of the page: scrolling moves
        // every card, and that is not a move the cards made themselves.
        let place = bounds.origin - window.element_offset();
        let now = Instant::now();
        // A card that moves more than half a screen would slide out of sight.
        let viewport = window.viewport_size();
        let limit = point(
            viewport.width.as_f32() / 2.0,
            viewport.height.as_f32() / 2.0,
        );
        let (offset, moving) = window.with_element_state(
            global_id.expect("the card must have an id"),
            |state: Option<CardState>, _| {
                let mut state = state.unwrap_or_default();
                state.remember(place, now, limit);
                let offset = state.advance(now);
                let moving = state.moving();
                ((offset, moving), state)
            },
        );
        if moving {
            // The card has not arrived yet, so the page has to draw again.
            window.request_animation_frame();
        }
        // The card is drawn where it was and moves to its place while the page
        // draws the frames.
        window.with_element_offset(offset, |window| {
            box_.prepaint(window, cx);
        });
    }

    fn paint(
        &mut self,
        _global_id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        box_: &mut Self::RequestLayoutState,
        _prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        box_.paint(window, cx);
    }
}

impl CardState {
    /// Remembers where the card is now.
    ///
    /// A card that is somewhere else than it was has changed places: it slides
    /// from the old place to the new one. A card that moved too far to slide
    /// fades out and in again instead.
    ///
    /// The limit is half the screen: a card that moves further than that
    /// would be out of sight for most of its way.
    fn remember(&mut self, place: Point<Pixels>, now: Instant, limit: Point<f32>) {
        if let Some(previous) = self.place {
            let moved = previous - place;
            let distance = point(moved.x.abs().as_f32(), moved.y.abs().as_f32());
            if distance.x >= MIN_MOVE || distance.y >= MIN_MOVE {
                self.from = moved;
                self.started = Some(now);
                self.far = distance.x > limit.x || distance.y > limit.y;
            }
        }
        self.place = Some(place);
    }

    /// Moves the card on and tells how far it is drawn from its place.
    ///
    /// The card is drawn where it came from at the start of the movement and
    /// ends up where it belongs.
    fn advance(&mut self, now: Instant) -> Point<Pixels> {
        let Some(started) = self.started else {
            return point(px(0.), px(0.));
        };
        let progress = self.progress(now, started);
        if progress >= 1.0 {
            // The card has arrived.
            self.started = None;
            point(px(0.), px(0.))
        } else if self.far {
            // The card fades instead of sliding: it stays where the grid put
            // it.
            point(px(0.), px(0.))
        } else {
            let rest = 1.0 - ease(progress);
            point(self.from.x * rest, self.from.y * rest)
        }
    }

    /// Whether the card is still on its way.
    fn moving(&self) -> bool {
        self.started.is_some()
    }

    /// How see-through the card is while it moves.
    ///
    /// A card that slides stays as it is. A card that moves too far to slide
    /// fades out and fades in again.
    fn opacity(&self, now: Instant) -> f32 {
        if !self.far {
            return 1.0;
        }
        let Some(started) = self.started else {
            return 1.0;
        };
        let progress = self.progress(now, started);
        if progress >= 1.0 {
            return 1.0;
        }
        blink(progress)
    }

    /// How far along the movement is.
    fn progress(&self, now: Instant, started: Instant) -> f32 {
        (now.saturating_duration_since(started).as_secs_f32() / SLIDE.as_secs_f32()).min(1.0)
    }
}

/// The curve of the movement: slow at the start, slow at the end.
fn ease(progress: f32) -> f32 {
    progress * progress * (3.0 - 2.0 * progress)
}

/// The curve of the fade: the card goes out and comes back.
fn blink(progress: f32) -> f32 {
    if progress < 0.5 {
        1.0 - progress * 2.0
    } else {
        (progress - 0.5) * 2.0
    }
}

#[cfg(test)]
mod tests {
    // The parent's glob import brings in `gpui_kit::*`, whose `test` module
    // shadows the built-in `#[test]` attribute, so the imports are explicit.
    use super::{blink, ease, CardState, MIN_MOVE, SLIDE};
    use gpui_kit::{point, px, Pixels, Point};
    use std::time::Instant;

    /// A place in the grid.
    fn place(x: f32, y: f32) -> Point<Pixels> {
        point(px(x), px(y))
    }

    /// Half a screen, the limit of a move that is still slid.
    fn limit() -> Point<f32> {
        point(500., 500.)
    }

    /// A card that remembers where it is and then changes places.
    fn moved(from: Point<Pixels>, to: Point<Pixels>, now: Instant) -> CardState {
        let mut state = CardState::default();
        state.remember(from, now, limit());
        state.remember(to, now, limit());
        state
    }

    #[test]
    fn the_curve_starts_at_the_beginning_and_ends_at_the_end() {
        assert_eq!(ease(0.0), 0.0);
        assert_eq!(ease(1.0), 1.0);
    }

    #[test]
    fn the_curve_stays_between_the_beginning_and_the_end() {
        for step in 0..=10 {
            let progress = step as f32 / 10.0;
            let eased = ease(progress);
            assert!((0.0..=1.0).contains(&eased), "{eased} is outside");
        }
    }

    #[test]
    fn the_curve_is_slow_at_the_start() {
        // The card leaves gently: the first tenth of the way is less than a
        // tenth of the movement.
        assert!(ease(0.1) < 0.1);
    }

    #[test]
    fn the_fade_goes_out_and_comes_back() {
        assert_eq!(blink(0.0), 1.0);
        assert_eq!(blink(0.5), 0.0);
        assert_eq!(blink(1.0), 1.0);
    }

    #[test]
    fn a_card_that_stands_still_does_not_move() {
        let now = Instant::now();
        let mut state = CardState::default();
        state.remember(place(10., 20.), now, limit());
        state.remember(place(10., 20.), now, limit());
        assert!(!state.moving());
        assert_eq!(state.advance(now), place(0., 0.));
        assert_eq!(state.opacity(now), 1.0);
    }

    #[test]
    fn a_card_that_changes_places_slides_from_the_old_place() {
        let now = Instant::now();
        let mut state = moved(place(10., 20.), place(110., 20.), now);
        // The offset is the way back to the old place: at the start the card
        // is still where it was.
        assert_eq!(state.advance(now), place(-100., 0.));
        // Halfway it is halfway.
        assert_eq!(state.advance(now + SLIDE / 2), place(-50., 0.));
        // At the end it is where it belongs.
        assert_eq!(state.advance(now + SLIDE), place(0., 0.));
        assert!(!state.moving());
    }

    #[test]
    fn a_card_that_moves_too_far_fades_instead_of_sliding() {
        let now = Instant::now();
        let mut state = moved(place(0., 0.), place(1000., 0.), now);
        // The card stays where the grid put it.
        assert_eq!(state.advance(now), place(0., 0.));
        // But it goes out and comes back.
        assert_eq!(state.opacity(now), 1.0);
        assert_eq!(state.opacity(now + SLIDE / 2), 0.0);
        assert_eq!(state.opacity(now + SLIDE), 1.0);
    }

    #[test]
    fn a_card_that_slides_stays_visible() {
        let now = Instant::now();
        let state = moved(place(0., 0.), place(100., 0.), now);
        assert_eq!(state.opacity(now), 1.0);
        assert_eq!(state.opacity(now + SLIDE / 2), 1.0);
    }

    #[test]
    fn a_card_that_is_a_fraction_of_a_pixel_off_does_not_move() {
        let now = Instant::now();
        let mut state = CardState::default();
        state.remember(place(10., 20.), now, limit());
        // The layout rounds to the pixel grid, so a card that stands still can
        // be a fraction of a pixel off.
        state.remember(place(10.2, 20.2), now, limit());
        assert!(!state.moving());
        assert_eq!(state.advance(now), place(0., 0.));
    }

    #[test]
    fn a_move_of_a_pixel_counts_as_a_move() {
        let now = Instant::now();
        let mut state = CardState::default();
        state.remember(place(10., 20.), now, limit());
        state.remember(place(10. + MIN_MOVE, 20.), now, limit());
        assert!(state.moving());
    }
}
