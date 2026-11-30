//! Presentation-only adapters. Hosts supply model paths, style, clock policy and system order.
use bevy::prelude::*;
mod schedule;
pub use schedule::{PresentationSchedulePlugin, PresentationSet};
#[derive(Resource, Default)]
pub struct PresentationClock {
    pub running: bool,
}
#[cfg(feature = "ability-fx")]
pub mod ability_fx;
#[cfg(feature = "particles")]
pub mod particles;
#[cfg(feature = "view")]
pub mod camera_shake;
#[cfg(feature = "view")]
mod view;
#[cfg(feature = "view")]
pub use view::*;
#[cfg(feature = "vfx")]
pub mod transient_vfx;
#[cfg(feature = "feedback")]
pub mod feedback;
#[cfg(feature = "interpolation")]
pub mod interpolation;
#[cfg(feature = "models")]
pub mod models;
#[cfg(feature = "ui")]
pub mod scroll;
#[cfg(feature = "skill-fx")]
pub mod skill_fx;
#[cfg(feature = "hd2d")]
pub mod hd2d;
#[cfg(feature = "audio")]
pub mod sound;
#[cfg(feature = "audio")]
pub mod sound_mixer;
#[cfg(feature = "sprite-view")]
pub mod sprite;
