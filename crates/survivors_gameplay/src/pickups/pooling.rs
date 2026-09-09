use crate::*;
use bevy::prelude::*;
use survivors_core::{PreviousPosition, WorldPosition, release_pooled};

pub fn release_experience_gem(commands: &mut Commands, entity: Entity) {
    release_pooled::<
        InactiveExperienceGem,
        (
            ExperienceGem,
            SimId,
            WorldPosition,
            PreviousPosition,
            PickupAge,
            RunEntity,
        ),
    >(commands, entity);
}
pub fn release_healing_pickup(commands: &mut Commands, entity: Entity) {
    release_pooled::<
        InactiveHealingPickup,
        (
            HealingPickup,
            SimId,
            WorldPosition,
            PreviousPosition,
            PickupAge,
            RunEntity,
        ),
    >(commands, entity);
}
pub fn release_gold_pickup(commands: &mut Commands, entity: Entity) {
    release_pooled::<
        InactiveGoldPickup,
        (
            GoldPickup,
            SimId,
            WorldPosition,
            PreviousPosition,
            PickupAge,
            RunEntity,
        ),
    >(commands, entity);
}
