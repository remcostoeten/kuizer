use std::borrow::Cow;
use std::sync::atomic::{AtomicBool, Ordering};

use gpui::{AnyElement, Div, div, img, prelude::*};

use crate::motion;
use crate::theme::{size, space, unit};

static HIDDEN: AtomicBool = AtomicBool::new(false);

/// What the broom is doing. The pictures are renders of the model in `packaging/mascot`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mood {
    Idle,
    Sweeping,
    Happy,
}

impl Mood {
    /// The picture of this mood. A sweeping broom stands still when motion is off.
    fn path(self, still: bool) -> &'static str {
        match self {
            Self::Sweeping if !still => "mascot/sweep.webp",
            Self::Sweeping | Self::Idle => "mascot/idle.webp",
            Self::Happy => "mascot/happy.webp",
        }
    }
}

/// @name source
/// @description The bytes of a mascot picture by its asset path.
///
/// @example
/// let picture = source("mascot/idle.webp");
pub fn source(path: &str) -> Option<Cow<'static, [u8]>> {
    let bytes: &'static [u8] = match path {
        "mascot/idle.webp" => include_bytes!("../assets/mascot/idle.webp"),
        "mascot/sweep.webp" => include_bytes!("../assets/mascot/sweep.webp"),
        "mascot/happy.webp" => include_bytes!("../assets/mascot/happy.webp"),
        _ => return None,
    };
    Some(Cow::Borrowed(bytes))
}

/// @name configure
/// @description Applies `appearance.mascot` from the config: `false` hides the broom everywhere.
///
/// @example
/// configure(config.appearance.mascot);
pub fn configure(shown: bool) {
    HIDDEN.store(!shown, Ordering::Relaxed);
}

/// @name view
/// @description Draws the broom in the given mood, or nothing when `appearance.mascot` is off.
///
/// @example
/// div().children(view(Mood::Happy))
pub fn view(mood: Mood) -> Option<AnyElement> {
    if HIDDEN.load(Ordering::Relaxed) {
        return None;
    }
    let path = mood.path(motion::reduced());
    Some(
        img(path)
            .id(path)
            .debug_selector(move || format!("mascot-{mood:?}"))
            .flex_none()
            .size(unit(size::MASCOT))
            .into_any_element(),
    )
}

/// @name beside
/// @description Puts the broom to the left of a heading.
///
/// @example
/// beside(Mood::Idle, heading)
pub fn beside(mood: Mood, heading: Div) -> Div {
    div()
        .flex()
        .items_center()
        .gap(unit(space::XL))
        .children(view(mood))
        .child(heading.flex_1().min_w_0())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_mood_has_a_picture_with_and_without_motion() {
        for mood in [Mood::Idle, Mood::Sweeping, Mood::Happy] {
            for still in [false, true] {
                assert!(source(mood.path(still)).is_some(), "{mood:?}");
            }
        }
    }
}
