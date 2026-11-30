use bevy::prelude::*;
use survivors_core::{PreviousPosition, release_pooled, trim_pool};

use super::super::{
    Collider, Detonating, Elite, EliteAffix, Enemy, ExperienceGem, Facing, GameplayConfig,
    GoldPickup, HealingPickup, Health, InactiveEnemy, InactiveExperienceGem, InactiveGoldPickup,
    InactiveHealingPickup, InactiveProjectile, OrbitalHitCooldown, OverflowExperience,
    OverflowGold, Player, RunEntity, Velocity, WeaponCatalog, WorldPosition,
};

pub use survivors_gameplay::weapons::release_projectile;

pub fn prewarm_projectiles(
    mut commands: Commands,
    catalog: Res<WeaponCatalog>,
    inactive: Query<(), With<InactiveProjectile>>,
    mut stats: ResMut<survivors_gameplay::weapons::ProjectilePoolStats>,
) {
    survivors_core::prewarm_pool::<InactiveProjectile, _>(
        &mut commands,
        inactive.iter().len(),
        catalog.max_projectiles.min(64),
        16,
        &mut stats.0,
        || (),
    );
}

pub fn release_enemy(commands: &mut Commands, entity: Entity) {
    // The removal bundle caps at 15 entries, so the affix and fuse markers
    // go through a second removal command on the same entity.
    release_pooled::<
        InactiveEnemy,
        (
            Enemy,
            super::super::identity::SimId,
            super::super::Boss,
            super::super::battle::Combatant,
            survivors_core::Allegiance,
            PreviousPosition,
            Elite,
            Health,
            OrbitalHitCooldown,
            Velocity,
            Facing,
            Collider,
            WorldPosition,
            RunEntity,
        ),
    >(commands, entity);
    commands
        .entity(entity)
        .remove::<(EliteAffix, Detonating)>();
}

pub use survivors_gameplay::pickups::{
    release_experience_gem, release_gold_pickup, release_healing_pickup,
};

#[allow(clippy::too_many_arguments)]
pub fn trim_inactive_pools(
    mut commands: Commands,
    time: Res<Time<Fixed>>,
    config: Res<GameplayConfig>,
    catalog: Res<WeaponCatalog>,
    enemies: Query<Entity, With<InactiveEnemy>>,
    projectiles: Query<Entity, With<InactiveProjectile>>,
    gems: Query<Entity, With<InactiveExperienceGem>>,
    healing: Query<Entity, With<InactiveHealingPickup>>,
    golds: Query<Entity, With<InactiveGoldPickup>>,
    mut elapsed: Local<f32>,
) {
    *elapsed += time.delta_secs();
    if *elapsed < 1.0 {
        return;
    }
    *elapsed = 0.0;
    trim_pool(&mut commands, enemies.iter(), config.spawning.max_enemies);
    trim_pool(&mut commands, projectiles.iter(), catalog.max_projectiles);
    trim_pool(&mut commands, gems.iter(), 1024);
    trim_pool(&mut commands, healing.iter(), 128);
    trim_pool(&mut commands, golds.iter(), 1024);
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn recycle_distant_entities(
    mut commands: Commands,
    config: Res<GameplayConfig>,
    players: Query<&WorldPosition, With<Player>>,
    enemies: Query<(Entity, &WorldPosition), (With<Enemy>, Without<super::super::Boss>)>,
    gems: Query<(Entity, &WorldPosition, &ExperienceGem)>,
    healing_pickups: Query<(Entity, &WorldPosition), With<HealingPickup>>,
    golds: Query<(Entity, &WorldPosition, &GoldPickup)>,
    mut overflow: ResMut<OverflowExperience>,
    mut overflow_gold: ResMut<OverflowGold>,
) {
    let Ok(player) = players.single() else {
        return;
    };
    let enemy_limit_squared = config.spawning.recycle_distance.powi(2);
    let gem_limit_squared = config.pickup.recycle_distance.powi(2);

    for (entity, position) in &enemies {
        if player.0.distance_squared(position.0) > enemy_limit_squared {
            release_enemy(&mut commands, entity);
        }
    }
    for (entity, position, gem) in &gems {
        if player.0.distance_squared(position.0) > gem_limit_squared {
            overflow.0 = overflow.0.saturating_add(gem.value);
            release_experience_gem(&mut commands, entity);
        }
    }
    for (entity, position) in &healing_pickups {
        if player.0.distance_squared(position.0) > gem_limit_squared {
            release_healing_pickup(&mut commands, entity);
        }
    }
    for (entity, position, gold) in &golds {
        if player.0.distance_squared(position.0) > gem_limit_squared {
            overflow_gold.0 = overflow_gold.0.saturating_add(gold.value);
            release_gold_pickup(&mut commands, entity);
        }
    }
}
