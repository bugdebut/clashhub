//! Measures how long the parts of a frame take ✓.
//!
//! This is a diagnostic: it wraps a part of the interface and writes into the
//! log when the layout, the prepaint or the paint of that part takes longer
//! than it should ✓. A window that does not answer is a problem of this
//! thread ✓, and this says which part of the tree it is ✓.

use std::time::{Duration, Instant};

use gpui_kit::*;

/// How long a part may take before it is written into the log.
const TOO_LONG: Duration = Duration::from_millis(50);

/// A part of the interface whose phases are measured ✓.
pub struct Timed<E> {
    name: &'static str,
    child: E,
}

/// Measures the phases of the given part of the interface ✓.
pub fn timed(name: &'static str, child: impl IntoElement) -> Timed<impl Element> {
    Timed {
        name,
        child: child.into_element(),
    }
}

impl<E: Element> Element for Timed<E> {
    type RequestLayoutState = E::RequestLayoutState;
    type PrepaintState = E::PrepaintState;

    fn id(&self) -> Option<ElementId> {
        self.child.id()
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        self.child.source_location()
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let started = Instant::now();
        let state = self.child.request_layout(id, inspector_id, window, cx);
        let elapsed = started.elapsed();
        if elapsed > TOO_LONG {
            crate::features::logging::warn("hang", &format!("layout {}: {elapsed:?}", self.name));
        }
        state
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let started = Instant::now();
        let state = self
            .child
            .prepaint(id, inspector_id, bounds, request_layout, window, cx);
        let elapsed = started.elapsed();
        if elapsed > TOO_LONG {
            crate::features::logging::warn("hang", &format!("prepaint {}: {elapsed:?}", self.name));
        }
        state
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let started = Instant::now();
        self.child.paint(
            id,
            inspector_id,
            bounds,
            request_layout,
            prepaint,
            window,
            cx,
        );
        let elapsed = started.elapsed();
        if elapsed > TOO_LONG {
            crate::features::logging::warn("hang", &format!("paint {}: {elapsed:?}", self.name));
        }
    }
}
