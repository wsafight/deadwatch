//! Reusable Bevy UI layer independent of 3D rendering, models, or concrete game state.
//!
//! Hosts supply concrete font paths, localized copy, and gameplay request bindings while
//! reusing theme tokens, change-aware text synchronization, responsive scaling, and scrolling.

#[cfg(feature = "scroll")]
pub mod scroll;
#[cfg(feature = "theme")]
pub mod theme;
#[cfg(feature = "theme")]
pub mod widgets;
