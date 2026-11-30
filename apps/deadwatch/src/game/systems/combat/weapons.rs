use bevy::prelude::*;
use survivors_core::{PreviousPosition, SweptCircleTarget, collect_swept_circle_hits};
use survivors_gameplay::weapons::WeaponImpact;

use crate::game::{
    Arsenal, Collider, DamageMessage, DamageSource, Elite, Enemy, EnemyKind, EnemySpatialIndex,
    Facing, GameplayConfig, Health, Lifetime, OrbitalHitCooldown, OrbitingWeapon, Player,
    PlayerBuild, Projectile, RunEntity, Velocity, WeaponCatalog, WorldPosition, evolution,
    identity::SimId, map::Arena, systems::release_projectile, unique::UniqueState,
};

type ProjectileQuery<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static WorldPosition,
        &'static Collider,
        &'static mut Projectile,
        Option<&'static PreviousPosition>,
    ),
    Without<Enemy>,
>;

type EnemyHitQuery<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static WorldPosition,
        &'static Collider,
        &'static Health,
        Option<&'static PreviousPosition>,
    ),
    (With<Enemy>, Without<Projectile>),
>;

type OrbitalEnemyQuery<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static WorldPosition,
        &'static Collider,
        &'static Health,
        &'static mut OrbitalHitCooldown,
    ),
    (With<Enemy>, Without<OrbitingWeapon>),
>;

type EvolutionPlayerQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static WorldPosition,
        &'static Facing,
        Option<&'static mut UniqueState>,
    ),
    With<Player>,
>;

type EvolutionEnemyQuery<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static WorldPosition,
        &'static Health,
        &'static Enemy,
        Option<&'static Elite>,
    ),
    (With<Enemy>, Without<Player>),
>;

#[allow(clippy::too_many_arguments)]
pub fn resolve_projectile_hits(
    mut commands: Commands,
    config: Res<GameplayConfig>,
    spatial_index: Res<EnemySpatialIndex>,
    arena: Option<Res<Arena>>,
    ids: Query<&SimId>,
    mut impacts: MessageWriter<WeaponImpact>,
    mut projectiles: ProjectileQuery,
    enemies: EnemyHitQuery,
    mut hits: Local<Vec<survivors_core::SweptCircleHit<Entity>>>,
) {
    for (projectile_entity, projectile_position, projectile_collider, mut projectile, previous) in
        &mut projectiles
    {
        let start = previous.map_or(projectile_position.0, |p| p.0);
        let center = start.lerp(projectile_position.0, 0.5);
        let search_radius = start.distance(projectile_position.0) * 0.5
            + projectile_collider.radius
            + config.max_enemy_radius()
            + spatial_index.max_travel;
        let wall = arena.as_ref().and_then(|arena| {
            arena
                .obstacles()
                .cast(start, projectile_position.0, projectile_collider.radius)
                .map(|hit| hit.0)
        });
        collect_swept_circle_hits(
            start,
            projectile_position.0,
            projectile_collider.radius,
            spatial_index
                .nearby(center, search_radius)
                .filter_map(|enemy_entity| {
                    let (_, position, collider, health, previous) =
                        enemies.get(enemy_entity).ok()?;
                    (health.current > 0.0).then_some(SweptCircleTarget {
                        target: enemy_entity,
                        stable_id: ids
                            .get(enemy_entity)
                            .map_or(enemy_entity.to_bits(), |id| id.0),
                        start: previous.map_or(position.0, |previous| previous.0),
                        end: position.0,
                        radius: collider.radius,
                    })
                }),
            wall,
            &mut hits,
        );
        if hits.is_empty() {
            if wall.is_some() {
                release_projectile(&mut commands, projectile_entity);
            }
            continue;
        }
        let mut pierce = projectile.pierce;
        for hit in hits.iter() {
            impacts.write(WeaponImpact {
                target: hit.target,
                amount: projectile.damage,
                weapon: projectile.weapon,
                orbital: false,
            });
            if pierce == 0 {
                release_projectile(&mut commands, projectile_entity);
                break;
            }
            pierce -= 1;
            projectile.pierce = pierce;
        }
    }
}

pub fn resolve_orbital_hits(
    config: Res<GameplayConfig>,
    spatial_index: Res<EnemySpatialIndex>,
    mut impacts: MessageWriter<WeaponImpact>,
    orbitals: Query<(&WorldPosition, &Collider, &OrbitingWeapon), Without<Enemy>>,
    mut enemies: OrbitalEnemyQuery,
) {
    for (orbital_position, orbital_collider, orbital) in &orbitals {
        let search_radius = orbital_collider.radius + config.max_enemy_radius();
        for enemy_entity in spatial_index.nearby(orbital_position.0, search_radius) {
            let Ok((_, enemy_position, enemy_collider, health, mut cooldown)) =
                enemies.get_mut(enemy_entity)
            else {
                continue;
            };
            if health.current <= 0.0
                || cooldown
                    .weapons
                    .iter()
                    .any(|(weapon, remaining)| *weapon == orbital.weapon && *remaining > 0.0)
            {
                continue;
            }
            let radius = orbital_collider.radius + enemy_collider.radius;
            if orbital_position.0.distance_squared(enemy_position.0) > radius * radius {
                continue;
            }

            impacts.write(WeaponImpact {
                target: enemy_entity,
                amount: orbital.damage,
                weapon: orbital.weapon,
                orbital: true,
            });
            if let Some((_, remaining)) = cooldown
                .weapons
                .iter_mut()
                .find(|(weapon, _)| *weapon == orbital.weapon)
            {
                *remaining = orbital.hit_cooldown;
            } else {
                cooldown
                    .weapons
                    .push((orbital.weapon, orbital.hit_cooldown));
            }
        }
    }
}

pub fn forward_weapon_impacts(
    mut impacts: MessageReader<WeaponImpact>,
    mut damage: MessageWriter<DamageMessage>,
) {
    for impact in impacts.read() {
        damage.write(DamageMessage {
            target: impact.target,
            amount: impact.amount,
            source: DamageSource::Weapon {
                index: impact.weapon,
                orbital: impact.orbital,
            },
        });
    }
}

#[allow(clippy::too_many_arguments)]
pub fn proc_weapon_evolutions(
    mut commands: Commands,
    mut impacts: MessageReader<WeaponImpact>,
    mut damage: MessageWriter<DamageMessage>,
    catalog: Res<WeaponCatalog>,
    arsenal: Res<Arsenal>,
    build: Res<PlayerBuild>,
    spatial_index: Res<EnemySpatialIndex>,
    mut players: EvolutionPlayerQuery,
    enemies: EvolutionEnemyQuery,
) {
    let Ok((player_pos, facing, mut qi)) = players.single_mut() else {
        return;
    };
    for impact in impacts.read() {
        let Some(weapon) = catalog.weapons.get(impact.weapon) else {
            continue;
        };
        let Some(evo) = evolution::evolved(weapon, arsenal.level(weapon), &build) else {
            continue;
        };
        if evo.qi_every > 0
            && let Some(state) = qi.as_deref_mut()
        {
            state.qi_hits = state.qi_hits.saturating_add(1);
            if state.qi_hits % evo.qi_every == 0 {
                let dir = if facing.0.length_squared() > 0.01 {
                    facing.0.normalize()
                } else {
                    Vec2::Y
                };
                commands.spawn((
                    Projectile {
                        damage: impact.amount * 0.85,
                        weapon: impact.weapon,
                        pierce: 2,
                    },
                    RunEntity,
                    WorldPosition(player_pos.0),
                    Velocity(dir * 720.0),
                    Lifetime { remaining: 0.55 },
                    Collider { radius: 8.0 },
                ));
            }
        }
        if evo.cleave {
            let Ok((_, origin, _, enemy, elite)) = enemies.get(impact.target) else {
                continue;
            };
            if !matches!(enemy.kind, EnemyKind::Brute) && elite.is_none() {
                continue;
            }
            for nearby in spatial_index.nearby(origin.0, 92.0) {
                if nearby == impact.target {
                    continue;
                }
                let Ok((_, position, health, _, _)) = enemies.get(nearby) else {
                    continue;
                };
                if health.current <= 0.0 || position.0.distance_squared(origin.0) > 92.0 * 92.0 {
                    continue;
                }
                damage.write(DamageMessage {
                    target: nearby,
                    amount: impact.amount * 0.55,
                    source: DamageSource::Weapon {
                        index: impact.weapon,
                        orbital: true,
                    },
                });
            }
        }
    }
}
