use bevy::prelude::*;
use survivors_core::{Allegiance, PoolBatch};
use survivors_gameplay::{
    SimId,
    targeting::{TargetCandidate, TargetPriority, TargetQuery, select_target},
    weapons::{ProjectilePoolStats, ProjectileVolley, spawn_volley_budgeted},
};

use super::super::{
    Arsenal, Enemy, EnemySpatialIndex, Health, InactiveProjectile, Player, PlayerBuild, Projectile,
    ShotPattern, WeaponBehavior, WeaponCatalog, WorldPosition,
};

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn automatic_fire(
    mut commands: Commands,
    time: Res<Time<Fixed>>,
    catalog: Res<WeaponCatalog>,
    build: Res<PlayerBuild>,
    spatial_index: Res<EnemySpatialIndex>,
    mut arsenal: ResMut<Arsenal>,
    mut pool_stats: ResMut<ProjectilePoolStats>,
    players: Query<&WorldPosition, With<Player>>,
    enemies: Query<
        (&WorldPosition, &Health, Option<&Allegiance>, Option<&SimId>),
        (With<Enemy>, Without<Player>),
    >,
    projectiles: Query<(), With<Projectile>>,
    inactive_projectiles: Query<Entity, With<InactiveProjectile>>,
    mut fired: MessageWriter<survivors_gameplay::WeaponFired>,
    mut stats: ResMut<super::super::RunStats>,
) {
    let Ok(player_position) = players.single() else {
        return;
    };
    let origin = player_position.0;
    let budget = catalog
        .max_projectiles
        .saturating_sub(projectiles.iter().len());
    // Share one iterator across all weapons so deferred spawns cannot reuse the same entity.
    let mut batch = PoolBatch::new(inactive_projectiles.iter(), budget, 64, &mut pool_stats.0);

    for slot in arsenal.0.entries_mut() {
        let Some((weapon, definition)) = catalog.find(slot.id()) else {
            continue;
        };
        let WeaponBehavior::Projectile(projectile) = &definition.behavior else {
            continue;
        };
        slot.tick(time.delta_secs());
        if slot.cooldown() > 0.0 || batch.remaining() == 0 {
            continue;
        }

        let level = super::super::evolution::effective_level(definition, slot.level(), &build);
        let count = (level.count + build.stat("projectiles") as u32).min(16);
        let mut shot = projectile.clone();
        let reach_mul = build.value("range").unwrap_or(1.0);
        let reach = shot.range * reach_mul;
        shot.range = reach;
        shot.lifetime *= reach_mul;
        if !batch.can_spawn(count as usize) {
            batch.reject(count as usize);
            continue;
        }
        let base_angle = match shot.pattern {
            ShotPattern::Aimed => {
                let query = TargetQuery {
                    origin,
                    range: reach,
                    allegiance: Some(super::super::battle::FRIEND),
                    priority: TargetPriority::Nearest,
                };
                let candidates = spatial_index.nearby(origin, reach).filter_map(|entity| {
                    let (position, health, allegiance, id) = enemies.get(entity).ok()?;
                    Some(TargetCandidate {
                        id: entity,
                        stable_id: id.map_or(entity.to_bits(), |id| id.0),
                        position: position.0,
                        health: health.current,
                        allegiance: allegiance.copied(),
                    })
                });
                // Preserve current game policy: walls stop projectiles, not target acquisition.
                let Some(target) = select_target(&query, candidates, |_, _| true) else {
                    // Retry target acquisition at 20 Hz when the area is empty.
                    slot.trigger(0.05);
                    continue;
                };
                (target.position - origin).to_angle()
            }
            ShotPattern::Radial => 0.0,
        };
        if spawn_volley_budgeted(
            &mut commands,
            &mut batch,
            ProjectileVolley {
                definition: &shot,
                origin,
                base_angle,
                weapon,
                count,
                damage: level.damage,
                pierce: crate::game::evolution::evolved(definition, slot.level(), &build)
                    .map_or(0, |e| e.pierce),
            },
        ) {
            slot.trigger(level.cooldown);
            stats.weapon_shots = stats.weapon_shots.saturating_add(count);
            fired.write(survivors_gameplay::WeaponFired {
                position: origin,
                direction: Vec2::from_angle(base_angle),
            });
        }
    }
}
