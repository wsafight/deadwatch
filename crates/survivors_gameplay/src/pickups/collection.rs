use super::{
    ExperienceCollected, HealingCollected, PickupSettings, release_experience_gem,
    release_healing_pickup,
};
use crate::{ExperienceGem, HealingPickup, Player};
use bevy::prelude::*;
use survivors_core::{Health, WorldPosition};

pub fn attract_experience(
    time: Res<Time<Fixed>>,
    config: Res<PickupSettings>,
    players: Query<&WorldPosition, (With<Player>, Without<ExperienceGem>)>,
    mut gems: Query<&mut WorldPosition, (With<ExperienceGem>, Without<Player>)>,
) {
    if config.validate().is_err() {
        return;
    }
    let Ok(player) = players.single() else {
        return;
    };
    for mut position in &mut gems {
        let offset = player.0 - position.0;
        let distance = offset.length();
        if distance <= config.magnet_radius && distance > 0.0 {
            let step = (config.gem_speed * time.delta_secs()).min(distance);
            position.0 += offset / distance * step;
        }
    }
}
#[allow(clippy::type_complexity)]
pub fn collect_experience_pickups(
    mut commands: Commands,
    config: Res<PickupSettings>,
    players: Query<(&WorldPosition, &Health), (With<Player>, Without<ExperienceGem>)>,
    gems: Query<(Entity, &WorldPosition, &ExperienceGem), Without<Player>>,
    mut collected: MessageWriter<ExperienceCollected>,
) {
    if config.validate().is_err() {
        return;
    }
    let Ok((player, health)) = players.single() else {
        return;
    };
    if !health.current.is_finite() || health.current <= 0.0 {
        return;
    }
    for (entity, position, gem) in &gems {
        if player.0.distance_squared(position.0) <= config.collect_radius.powi(2) {
            release_experience_gem(&mut commands, entity);
            collected.write(ExperienceCollected { value: gem.value });
        }
    }
}
pub fn collect_healing_pickups(
    mut commands: Commands,
    config: Res<PickupSettings>,
    mut players: Query<(&WorldPosition, &mut Health), With<Player>>,
    healing: Query<(Entity, &WorldPosition, &HealingPickup), Without<Player>>,
    mut collected: MessageWriter<HealingCollected>,
) {
    if config.validate().is_err() {
        return;
    }
    let Ok((player, mut health)) = players.single_mut() else {
        return;
    };
    if !health.current.is_finite() || health.current <= 0.0 || health.current >= health.max {
        return;
    }
    for (entity, position, pickup) in &healing {
        let distance = player.0.distance_squared(position.0);
        if !distance.is_finite() || distance > config.heal_collect_radius.powi(2) {
            continue;
        }
        let amount = health.heal(pickup.amount);
        if amount <= 0.0 {
            continue;
        }
        collected.write(HealingCollected { amount });
        release_healing_pickup(&mut commands, entity);
        if health.current >= health.max {
            break;
        }
    }
}
