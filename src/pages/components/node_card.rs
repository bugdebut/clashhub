//! What the tables of the nodes share: what a click does, the text of a delay
//! and the tag of a state.
//!
//! The cards the node page and the policy page used to show are gone; what is
//! left here is what the tables still use.

use gpui_kit::component::tag::Tag;
use gpui_kit::*;

use crate::features::node_latency::{band, Band, Latency};

/// What happens when a row is clicked.
///
/// `None` means the row is only there to look at ✓.
pub type ClickAction = Option<Box<dyn Fn(&mut Window, &mut gpui_kit::App)>>;

/// The delay as text and the colour it is shown in.
///
/// The table of the nodes shows the delay in a cell ✓ and the table of the
/// members of a group does too ✓, so both use this ✓.
pub fn delay_text(latency: &Latency, theme: &gpui_kit::component::Theme) -> (String, Hsla) {
    match latency {
        Latency::Measured { rtt, .. } => {
            let text = format!("{} ms", rtt.as_millis());
            let color = match band(*rtt) {
                Band::Fast => theme.success,
                Band::Medium => theme.warning,
                Band::Slow => theme.danger,
            };
            (text, color)
        }
        Latency::Failed(_) => ("error".to_string(), theme.danger),
        Latency::Pending => ("未测试".to_string(), theme.muted_foreground),
    }
}

/// A tag in the soft style: the status colour as text on a faint tint of it.
///
/// The background is translucent, so it mixes with whatever is behind the tag
/// and the saturated text stays readable in both themes.
pub fn soft_tag(color: Hsla) -> Tag {
    Tag::custom(color.opacity(0.16), color, color.opacity(0.36))
}
