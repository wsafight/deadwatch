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
    players: Query<
        (
            &WorldPosition,
            Option<&super::super::Facing>,
            Option<&super::super::unique::UniqueState>,
        ),
        With<Player>,
    >,
    kit: Option<Res<super::super::RunKit>>,
    inventory: Option<Res<survivors_gameplay::metagame::ItemInventory>>,
    enemies: Query<
        (&WorldPosition, &Health, Option<&Allegiance>, Option<&SimId>),
        (With<Enemy>, Without<Player>),
    >,
    projectiles: Query<(), With<Projectile>>,
    inactive_projectiles: Query<Entity, With<InactiveProjectile>>,
    mut fired: MessageWriter<survivors_gameplay::WeaponFired>,
    mut stats: ResMut<super::super::RunStats>,
) {
    let Ok((player_position, player_facing, unique)) = players.single() else {
        return;
    };
    let origin = player_position.0;
    let surge = unique.is_some_and(|u| u.weapon_surge > 0.0);
    let hero = kit
        .as_deref()
        .and_then(|k| k.loadout.as_ref())
        .map_or("survivor", |id| id.as_str());
    let lone_wolf = arsenal.0.entries().len() == 1
        && inventory
            .as_deref()
            .is_some_and(|inv| inv.rank("lone_wolf") > 0);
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

        let mut level = super::super::evolution::effective_level(definition, slot.level(), &build);
        let mut extra_surge_shots = 0_u32;
        let mut surge_reach = 1.0_f32;
        if surge {
            match (hero, definition.id.as_str()) {
                ("survivor", "pistol") => {
                    level.cooldown = (level.cooldown * 0.65).max(0.08);
                    extra_surge_shots = 1;
                }
                ("runner", "sword") => {
                    level.cooldown = (level.cooldown * 0.80).max(0.08);
                    surge_reach = 1.30;
                }
                ("medic", "nova") => {
                    level.cooldown = (level.cooldown * 0.70).max(0.08);
                    extra_surge_shots = 2;
                }
                ("breaker", "scattergun") => {
                    extra_surge_shots = 3;
                }
                ("necromancer", "nova") => {
                    level.cooldown = (level.cooldown * 0.75).max(0.08);
                    extra_surge_shots = 2;
                }
                ("artificer", "pistol" | "scattergun") => {
                    level.cooldown = (level.cooldown * 0.75).max(0.08);
                    extra_surge_shots = 1;
                }
                _ => {}
            }
        }
        if lone_wolf {
            level.damage *= 1.35;
            extra_surge_shots += 2;
        }
        let count = (level.count + build.stat("projectiles") as u32 + extra_surge_shots).min(16);
        let mut shot = projectile.clone();
        let reach_mul = build.value("range").unwrap_or(1.0) * surge_reach;
        let reach = shot.range * reach_mul;
        shot.range = reach;
        shot.lifetime *= reach_mul;
        if !batch.can_spawn(count as usize) {
            batch.reject(count as usize);
            continue;
        }
        let target_priority = match (hero, definition.id.as_str()) {
            ("ghost", _) => TargetPriority::LowestHealth,
            _ => TargetPriority::Nearest,
        };
        let base_angle = match shot.pattern {
            ShotPattern::Aimed => {
                let query = TargetQuery {
                    origin,
                    range: reach,
                    allegiance: Some(super::super::battle::FRIEND),
                    priority: target_priority,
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
                if definition.id.as_str() == "sword"
                    && let Some(facing) = player_facing
                    && facing.0.length_squared() > 0.01
                    && (target.position - origin).normalize_or_zero().dot(facing.0.normalize()) > 0.25
                {
                    facing.0.to_angle()
                } else {
                    (target.position - origin).to_angle()
                }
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
