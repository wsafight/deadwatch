use bevy::prelude::*;
mod budget;
mod collection;
mod pooling;
mod schedule;
pub use schedule::*;
use survivors_core::{ValidationError, validate_range};
#[cfg(test)]
mod tests;
pub use budget::*;
pub use collection::*;
pub use pooling::*;

#[derive(Resource, Clone, PartialEq)]
pub struct PickupSettings {
    pub gems: usize,
    pub healing: usize,
    pub golds: usize,
    pub lifetime: f32,
    pub collect_radius: f32,
    pub magnet_radius: f32,
    pub gem_speed: f32,
    pub heal_collect_radius: f32,
}
impl Default for PickupSettings {
    fn default() -> Self {
        Self {
            gems: 1024,
            healing: 64,
            golds: 1024,
            lifetime: 90.0,
            collect_radius: 20.0,
            magnet_radius: 160.0,
            gem_speed: 380.0,
            heal_collect_radius: 28.0,
        }
    }
}
impl PickupSettings {
    pub fn validate(&self) -> Result<(), ValidationError> {
        validate_range(
            "pickup.lifetime",
            self.lifetime,
            f32::MIN_POSITIVE..=f32::MAX,
        )?;
        for (field, value) in [
            ("pickup.collect_radius", self.collect_radius),
            ("pickup.magnet_radius", self.magnet_radius),
            ("pickup.gem_speed", self.gem_speed),
            ("pickup.heal_collect_radius", self.heal_collect_radius),
        ] {
            validate_range(field, value, 0.0..=f32::MAX.sqrt())?;
        }
        if self.magnet_radius < self.collect_radius {
            return Err(ValidationError::new(
                "pickup.magnet_radius",
                "must cover collect_radius",
            ));
        }
        Ok(())
    }
}
#[derive(Message)]
pub struct ExperienceCollected {
    pub value: u64,
}
#[derive(Message)]
pub struct HealingCollected {
    pub amount: f32,
}
#[derive(Message)]
pub struct GoldCollected {
    pub value: u64,
}

/// Registers resources/messages only. Hosts schedule exported systems under their own state gates.
pub struct PickupPlugin;
impl Plugin for PickupPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PickupSettings>()
            .init_resource::<crate::OverflowExperience>()
            .init_resource::<crate::OverflowGold>()
            .add_message::<ExperienceCollected>()
            .add_message::<HealingCollected>()
            .add_message::<GoldCollected>();
        schedule::configure(app);
    }
}
