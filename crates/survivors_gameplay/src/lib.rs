//! Reusable gameplay mechanisms. Hosts supply content, UI and explicit plugin composition.
mod components;
pub use components::*;
#[cfg(feature = "abilities")]
pub mod abilities;
#[cfg(feature = "attacks")]
pub mod attacks;
#[cfg(feature = "builds")]
pub mod builds;
#[cfg(feature = "content")]
pub mod content;
#[cfg(feature = "loadouts")]
pub mod loadouts;
#[cfg(feature = "metagame")]
pub mod metagame;
#[cfg(feature = "pickups")]
pub mod pickups;
#[cfg(feature = "quests")]
pub mod quests;
#[cfg(feature = "session")]
pub mod session;
#[cfg(feature = "targeting")]
pub mod targeting;
#[cfg(feature = "weapons")]
pub mod weapons;
