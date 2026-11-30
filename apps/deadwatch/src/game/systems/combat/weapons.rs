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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::InactiveProjectile;

    fn projectile_app() -> App {
        let mut app = App::new();
        app.init_resource::<GameplayConfig>()
            .init_resource::<EnemySpatialIndex>()
            .add_message::<WeaponImpact>()
            .add_systems(
                Update,
                (
                    crate::game::systems::rebuild_enemy_spatial_index,
                    resolve_projectile_hits,
                )
                    .chain(),
            );
        app
    }

    fn enemy_at(app: &mut App, position: Vec2, health: f32) -> Entity {
        app.world_mut()
            .spawn((
                Enemy {
                    speed: 0.0,
                    contact_damage: 1.0,
                    experience: 1,
                    kind: EnemyKind::Walker,
                },
                Health::new(health),
                Collider { radius: 14.0 },
                WorldPosition(position),
            ))
            .id()
    }

    fn projectile_at(app: &mut App, position: Vec2, pierce: u32) -> Entity {
        app.world_mut()
            .spawn((
                Projectile {
                    damage: 10.0,
                    weapon: 0,
                    pierce,
                },
                Collider { radius: 6.0 },
                WorldPosition(position),
            ))
            .id()
    }

    fn impacts(app: &mut App) -> Vec<WeaponImpact> {
        app.world_mut()
            .resource_mut::<Messages<WeaponImpact>>()
            .drain()
            .collect()
    }

    #[test]
    fn projectile_without_pierce_despawns_after_the_first_hit() {
        let mut app = projectile_app();
        enemy_at(&mut app, Vec2::ZERO, 50.0);
        enemy_at(&mut app, Vec2::new(5.0, 0.0), 50.0);
        let projectile = projectile_at(&mut app, Vec2::ZERO, 0);
        app.update();
        assert!(
            app.world().get::<InactiveProjectile>(projectile).is_some(),
            "non-piercing projectiles return to the pool after one hit"
        );
    }

    #[test]
    fn piercing_projectile_strikes_every_enemy_in_its_sweep() {
        let mut app = projectile_app();
        let first = enemy_at(&mut app, Vec2::new(0.0, 0.0), 50.0);
        let second = enemy_at(&mut app, Vec2::new(12.0, 0.0), 50.0);
        let projectile = projectile_at(&mut app, Vec2::ZERO, 2);
        app.update();
        let hits = impacts(&mut app);
        assert_eq!(hits.len(), 2, "pierce 2 reaches both overlapping enemies");
        assert!(hits.iter().any(|h| h.target == first));
        assert!(hits.iter().any(|h| h.target == second));
        assert!(
            app.world().get::<InactiveProjectile>(projectile).is_none(),
            "remaining pierce keeps the projectile active"
        );
    }

    #[test]
    fn dead_enemies_are_never_hit_by_projectiles() {
        let mut app = projectile_app();
        enemy_at(&mut app, Vec2::ZERO, 0.0);
        projectile_at(&mut app, Vec2::ZERO, 0);
        app.update();
        assert!(
            impacts(&mut app).is_empty(),
            "corpses do not absorb projectiles"
        );
    }

    #[test]
    fn projectiles_miss_enemies_outside_the_sweep() {
        let mut app = projectile_app();
        enemy_at(&mut app, Vec2::new(400.0, 0.0), 50.0);
        projectile_at(&mut app, Vec2::ZERO, 0);
        app.update();
        assert!(impacts(&mut app).is_empty());
    }

    #[test]
    fn forward_weapon_impacts_preserves_attribution() {
        let mut app = App::new();
        app.add_message::<WeaponImpact>()
            .add_message::<DamageMessage>()
            .add_systems(Update, forward_weapon_impacts);
        let target = app.world_mut().spawn_empty().id();
        app.world_mut()
            .resource_mut::<Messages<WeaponImpact>>()
            .write(WeaponImpact {
                target,
                amount: 17.5,
                weapon: 3,
                orbital: true,
            });
        app.update();
        let damage: Vec<_> = app
            .world_mut()
            .resource_mut::<Messages<DamageMessage>>()
            .drain()
            .collect();
        assert_eq!(damage.len(), 1);
        assert_eq!(damage[0].target, target);
        assert!((damage[0].amount - 17.5).abs() < 1e-6);
        assert_eq!(
            damage[0].source,
            DamageSource::Weapon {
                index: 3,
                orbital: true
            }
        );
    }

    fn orbital_app() -> App {
        let mut app = App::new();
        app.init_resource::<GameplayConfig>()
            .init_resource::<EnemySpatialIndex>()
            .add_message::<WeaponImpact>()
            .add_systems(
                Update,
                (
                    crate::game::systems::rebuild_enemy_spatial_index,
                    resolve_orbital_hits,
                )
                    .chain(),
            );
        app
    }

    #[test]
    fn orbital_hits_respect_their_per_enemy_cooldown() {
        let mut app = orbital_app();
        let enemy = enemy_at(&mut app, Vec2::ZERO, 50.0);
        app.world_mut()
            .entity_mut(enemy)
            .insert(OrbitalHitCooldown::default());
        app.world_mut().spawn((
            OrbitingWeapon {
                weapon: 0,
                slot: 0,
                count: 1,
                angle: 0.0,
                angular_speed: 1.0,
                orbit_radius: 10.0,
                damage: 8.0,
                hit_cooldown: 0.5,
            },
            Collider { radius: 10.0 },
            WorldPosition::default(),
        ));
        app.update();
        let first = impacts(&mut app);
        assert_eq!(first.len(), 1);
        assert_eq!(first[0].target, enemy);
        assert!(first[0].orbital);
        // The cooldown has not ticked: the same overlap cannot double-hit.
        app.update();
        assert!(
            impacts(&mut app).is_empty(),
            "orbital hit cooldown prevents same-frame-style re-hits"
        );
    }

    #[test]
    fn orbitals_skip_dead_enemies_and_out_of_range_targets() {
        let mut app = orbital_app();
        let corpse = enemy_at(&mut app, Vec2::ZERO, 0.0);
        app.world_mut()
            .entity_mut(corpse)
            .insert(OrbitalHitCooldown::default());
        let distant = enemy_at(&mut app, Vec2::new(300.0, 0.0), 50.0);
        app.world_mut()
            .entity_mut(distant)
            .insert(OrbitalHitCooldown::default());
        app.world_mut().spawn((
            OrbitingWeapon {
                weapon: 0,
                slot: 0,
                count: 1,
                angle: 0.0,
                angular_speed: 1.0,
                orbit_radius: 10.0,
                damage: 8.0,
                hit_cooldown: 0.5,
            },
            Collider { radius: 10.0 },
            WorldPosition::default(),
        ));
        app.update();
        assert!(impacts(&mut app).is_empty());
    }
}
