use super::{PickupSettings, release_experience_gem, release_gold_pickup, release_healing_pickup};
use crate::{
    ExperienceGem, GoldPickup, HealingPickup, InactiveExperienceGem, OverflowExperience,
    OverflowGold, PickupAge, Player, RunEntity, SimId,
};
use bevy::prelude::*;
use survivors_core::{WorldPosition, spawn_pooled};

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn enforce_pickup_budgets(
    mut commands: Commands,
    time: Res<Time<Fixed>>,
    config: Res<PickupSettings>,
    mut overflow: ResMut<OverflowExperience>,
    mut overflow_gold: ResMut<OverflowGold>,
    mut gems: Query<(Entity, &ExperienceGem, &mut PickupAge), Without<HealingPickup>>,
    mut healing: Query<(Entity, &mut PickupAge), With<HealingPickup>>,
    mut golds: Query<
        (Entity, &GoldPickup, &mut PickupAge),
        (Without<HealingPickup>, Without<ExperienceGem>),
    >,
) {
    if config.validate().is_err() {
        return;
    }
    let mut retained = 0;
    for (entity, gem, mut age) in &mut gems {
        age.0 += time.delta_secs();
        if retained >= config.gems || age.0 >= config.lifetime {
            overflow.0 = overflow.0.saturating_add(gem.value);
            release_experience_gem(&mut commands, entity);
        } else {
            retained += 1;
        }
    }
    let mut retained = 0;
    for (entity, mut age) in &mut healing {
        age.0 += time.delta_secs();
        if retained >= config.healing || age.0 >= config.lifetime {
            release_healing_pickup(&mut commands, entity);
        } else {
            retained += 1;
        }
    }
    let mut retained = 0;
    for (entity, gold, mut age) in &mut golds {
        age.0 += time.delta_secs();
        if retained >= config.golds || age.0 >= config.lifetime {
            overflow_gold.0 = overflow_gold.0.saturating_add(gold.value);
            release_gold_pickup(&mut commands, entity);
        } else {
            retained += 1;
        }
    }
}

pub fn consolidate_experience(
    mut commands: Commands,
    mut overflow: ResMut<OverflowExperience>,
    mut gems: Query<(Entity, &mut ExperienceGem, Option<&SimId>)>,
    players: Query<&WorldPosition, With<Player>>,
    inactive: Query<Entity, With<InactiveExperienceGem>>,
) {
    if overflow.0 == 0 {
        return;
    }
    let target = gems
        .iter()
        .min_by_key(|(entity, _, id)| id.map_or(entity.to_bits(), |id| id.0))
        .map(|(entity, _, _)| entity);
    if let Some(target) = target {
        let (_, mut gem, _) = gems.get_mut(target).unwrap();
        let accepted = overflow.0.min(u64::MAX - gem.value);
        gem.value += accepted;
        overflow.0 -= accepted;
    } else if let Ok(player) = players.single() {
        spawn_pooled::<InactiveExperienceGem, _>(
            &mut commands,
            &mut inactive.iter(),
            (
                ExperienceGem {
                    value: std::mem::take(&mut overflow.0),
                },
                PickupAge::default(),
                RunEntity,
                WorldPosition(player.0),
            ),
        );
    }
}
