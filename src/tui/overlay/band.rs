//! The band an overlay is painted in, by how deep it stands.

use bevy_ecs::prelude::Component;
use bevy_ui::GlobalZIndex;

/// The layers one overlay takes: the window's dim under it, the overlay,
/// and the window's shadow of a menu opened from it.
const BAND_STEP: i32 = 3;

/// How many overlays stand under the one this marks. An overlay opened
/// again is a later child than the one standing over it, so the tree's
/// order is not the bands'.
#[derive(Component, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Band(i32);

impl Band {
    #[must_use]
    pub fn at(beneath: usize) -> Self {
        Self(i32::try_from(beneath).unwrap_or(i32::MAX))
    }

    /// The layer the overlay's root is lifted to: over every overlay
    /// under it, and far under a popover, which opens over them all.
    #[must_use]
    pub const fn layer(self) -> GlobalZIndex {
        GlobalZIndex(self.0.saturating_add(1).saturating_mul(BAND_STEP))
    }
}
