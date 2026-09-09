use bevy::prelude::*;
use survivors_core::{
    PreviousPosition, SweptCircleTarget, collect_swept_circle_hits, sweep_circles,
};
use survivors_gameplay::weapons::WeaponImpact;

use crate::app_state::GameState;

use super::super::{
    Collider, DamageApplied, DamageMessage, DamageSource, Enemy, EnemySpatialIndex, GameplayConfig,
    Health, Invulnerability, OrbitalHitCooldown, OrbitingWeapon, Player, Projectile, RunStats,
    WeaponCatalog, WorldPosition,
};

use super::release_projectile;

pub use survivors_gameplay::weapons::tick_orbital_hit_cooldowns;

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn resolve_projectile_hits(
    mut commands: Commands,
    config: Res<GameplayConfig>,
    spatial_index: Res<EnemySpatialIndex>,
    arena: Option<Res<super::super::map::Arena>>,
    ids: Query<&super::super::identity::SimId>,
    mut impacts: MessageWriter<WeaponImpact>,
    mut projectiles: Query<
        (
            Entity,
            &WorldPosition,
            &Collider,
            &mut Projectile,
            Option<&PreviousPosition>,
        ),
        Without<Enemy>,
    >,
    enemies: Query<
        (
            Entity,
            &WorldPosition,
            &Collider,
            &Health,
            Option<&PreviousPosition>,
        ),
        (With<Enemy>, Without<Projectile>),
    >,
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

#[allow(clippy::type_complexity)]
pub fn resolve_orbital_hits(
    config: Res<GameplayConfig>,
    spatial_index: Res<EnemySpatialIndex>,
    mut impacts: MessageWriter<WeaponImpact>,
    orbitals: Query<(&WorldPosition, &Collider, &OrbitingWeapon), Without<Enemy>>,
    mut enemies: Query<
        (
            Entity,
            &WorldPosition,
            &Collider,
            &Health,
            &mut OrbitalHitCooldown,
        ),
        (With<Enemy>, Without<OrbitingWeapon>),
    >,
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

#[allow(clippy::type_complexity)]
pub fn resolve_enemy_contact(
    config: Res<GameplayConfig>,
    spatial_index: Res<EnemySpatialIndex>,
    mut stats: ResMut<RunStats>,
    mut damage_messages: MessageWriter<DamageMessage>,
    mut players: Query<
        (
            Entity,
            &mut WorldPosition,
            &Collider,
            &Health,
            &mut Invulnerability,
            Option<&PreviousPosition>,
            Option<&crate::game::unique::UniqueState>,
        ),
        (With<Player>, Without<Enemy>),
    >,
    overdrive: Res<survivors_gameplay::skills::Overdrive>,
    enemies: Query<
        (
            &WorldPosition,
            &Collider,
            &Health,
            &Enemy,
            Option<&PreviousPosition>,
            Option<&crate::game::Boss>,
        ),
        Without<Player>,
    >,
) {
    let Ok((
        player_entity,
        mut player_position,
        player_collider,
        health,
        mut invulnerability,
        previous,
        unique,
    )) = players.single_mut()
    else {
        return;
    };
    if health.current <= 0.0 || invulnerability.remaining > 0.0 {
        return;
    }

    let start = previous.map_or(player_position.0, |p| p.0);
    let search_radius = player_collider.radius
        + config.max_enemy_radius()
        + spatial_index.max_travel
        + start.distance(player_position.0);
    for enemy_entity in spatial_index.nearby(player_position.0, search_radius) {
        let Ok((enemy_position, enemy_collider, enemy_health, enemy, enemy_previous, boss)) =
            enemies.get(enemy_entity)
        else {
            continue;
        };
        if enemy_health.current <= 0.0 {
            continue;
        }
        if sweep_circles(
            start,
            player_position.0,
            player_collider.radius,
            enemy_previous.map_or(enemy_position.0, |p| p.0),
            enemy_position.0,
            enemy_collider.radius,
        )
        .is_none()
        {
            continue;
        }

        stats.pending_hit = if boss.is_some() {
            "boss".into()
        } else {
            match enemy.kind {
                crate::game::EnemyKind::Walker => "walker",
                crate::game::EnemyKind::Brute => "brute",
                crate::game::EnemyKind::Hunter => "hunter",
                crate::game::EnemyKind::Ranged => "ranged",
                crate::game::EnemyKind::Exploder => "exploder",
            }
            .into()
        };
        damage_messages.write(DamageMessage {
            target: player_entity,
            amount: enemy.contact_damage,
            source: DamageSource::EnemyContact,
        });
        if unique.is_some_and(|state| state.reflect > 0.0) || overdrive.bulwark > 0.0 {
            damage_messages.write(DamageMessage {
                target: enemy_entity,
                amount: enemy.contact_damage * 0.45,
                source: DamageSource::Ability,
            });
        }
        invulnerability.remaining = config.player.contact_invulnerability;
        let knockback = (player_position.0 - enemy_position.0).normalize_or_zero() * 24.0;
        player_position.0 += knockback;
        break;
    }
}

pub fn resolve_enemy_bolts(
    mut commands: Commands,
    mut stats: ResMut<RunStats>,
    mut damage: MessageWriter<DamageMessage>,
    players: Query<(Entity, &WorldPosition, &Collider, &Health), With<Player>>,
    bolts: Query<(Entity, &WorldPosition, &Collider, &crate::game::EnemyBolt)>,
) {
    let Ok((player, position, collider, health)) = players.single() else {
        return;
    };
    if health.current <= 0.0 {
        return;
    }
    for (entity, bolt_pos, bolt_collider, bolt) in &bolts {
        let reach = collider.radius + bolt_collider.radius;
        if position.0.distance_squared(bolt_pos.0) <= reach * reach {
            stats.pending_hit = "bolt".into();
            damage.write(DamageMessage {
                target: player,
                amount: bolt.damage,
                source: DamageSource::EnemyContact,
            });
            commands.entity(entity).try_despawn();
        }
    }
}

pub fn resolve_exploder_bursts(
    mut stats: ResMut<RunStats>,
    mut damage: MessageWriter<DamageMessage>,
    players: Query<(Entity, &WorldPosition, &Health), (With<Player>, Without<Enemy>)>,
    mut enemies: Query<
        (
            &WorldPosition,
            &Enemy,
            &mut Health,
            &crate::game::EnemyAction,
        ),
        (With<Enemy>, Without<Player>),
    >,
) {
    let Ok((player, player_pos, player_health)) = players.single() else {
        return;
    };
    if player_health.current <= 0.0 {
        return;
    }
    for (position, enemy, mut health, action) in &mut enemies {
        if !matches!(enemy.kind, crate::game::EnemyKind::Exploder)
            || health.current <= 0.0
            || action.phase != 1
            || action.timer < 0.8
        {
            continue;
        }
        if position.0.distance_squared(player_pos.0) < 96.0 * 96.0 {
            stats.pending_hit = "exploder".into();
            damage.write(DamageMessage {
                target: player,
                amount: enemy.contact_damage * 2.4,
                source: DamageSource::EnemyContact,
            });
        }
        health.current = 0.0;
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn proc_weapon_evolutions(
    mut commands: Commands,
    mut impacts: MessageReader<WeaponImpact>,
    mut damage: MessageWriter<DamageMessage>,
    catalog: Res<WeaponCatalog>,
    arsenal: Res<super::super::Arsenal>,
    build: Res<super::super::PlayerBuild>,
    spatial_index: Res<EnemySpatialIndex>,
    mut players: Query<
        (
            &WorldPosition,
            &crate::game::Facing,
            Option<&mut crate::game::unique::UniqueState>,
        ),
        With<Player>,
    >,
    enemies: Query<
        (
            Entity,
            &WorldPosition,
            &Health,
            &Enemy,
            Option<&crate::game::Elite>,
        ),
        (With<Enemy>, Without<Player>),
    >,
) {
    let Ok((player_pos, facing, mut qi)) = players.single_mut() else {
        return;
    };
    for impact in impacts.read() {
        let Some(weapon) = catalog.weapons.get(impact.weapon) else {
            continue;
        };
        let Some(evo) = crate::game::evolution::evolved(weapon, arsenal.level(weapon), &build)
        else {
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
                    crate::game::RunEntity,
                    WorldPosition(player_pos.0),
                    crate::game::Velocity(dir * 720.0),
                    crate::game::Lifetime { remaining: 0.55 },
                    Collider { radius: 8.0 },
                ));
            }
        }
        if evo.cleave {
            let Ok((_, origin, _, enemy, elite)) = enemies.get(impact.target) else {
                continue;
            };
            if !matches!(enemy.kind, crate::game::EnemyKind::Brute) && elite.is_none() {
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

pub fn record_damage_stats(
    mut damage_messages: MessageReader<DamageApplied>,
    mut stats: ResMut<RunStats>,
) {
    for damage in damage_messages.read() {
        match damage.source {
            DamageSource::Weapon { .. } => {
                stats.damage_dealt += damage.amount;
                stats.weapon_damage += damage.amount;
                stats.weapon_hits = stats.weapon_hits.saturating_add(1);
            }
            DamageSource::Skill { .. } => {
                stats.damage_dealt += damage.amount;
                stats.skill_damage += damage.amount;
            }
            DamageSource::Ability | DamageSource::Burning => stats.damage_dealt += damage.amount,
            DamageSource::EnemyContact => {
                stats.damage_taken += damage.amount;
                if !stats.pending_hit.is_empty() {
                    stats.death_source = stats.pending_hit.clone();
                } else if stats.death_source.is_empty() {
                    stats.death_source = "contact".into();
                }
            }
        }
    }
}

pub fn detect_game_over(
    players: Query<&Health, With<Player>>,
    director: Res<crate::game::WaveDirector>,
    mut stats: ResMut<RunStats>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    let Ok(health) = players.single() else {
        return;
    };
    if health.current <= 0.0 {
        stats.death_wave = director.snapshot().wave;
        if stats.death_source.is_empty() {
            stats.death_source = if stats.pending_hit.is_empty() {
                "contact".into()
            } else {
                stats.pending_hit.clone()
            };
        }
        next_state.set(GameState::GameOver);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projectiles_damage_enemies_but_never_the_player() {
        let mut app = App::new();
        app.init_resource::<GameplayConfig>()
            .init_resource::<EnemySpatialIndex>()
            .init_resource::<RunStats>()
            .add_message::<DamageMessage>()
            .add_message::<DamageApplied>()
            .add_message::<WeaponImpact>()
            .add_systems(
                Update,
                (
                    crate::game::systems::rebuild_enemy_spatial_index,
                    resolve_projectile_hits,
                    forward_weapon_impacts,
                    survivors_core::apply_damage::<DamageSource>,
                    record_damage_stats,
                )
                    .chain(),
            );

        let player = app
            .world_mut()
            .spawn((
                Player,
                Health::new(100.0),
                Collider { radius: 20.0 },
                WorldPosition::default(),
            ))
            .id();
        let enemy = app
            .world_mut()
            .spawn((
                Enemy {
                    speed: 0.0,
                    contact_damage: 0.0,
                    experience: 0,
                    kind: crate::game::EnemyKind::Walker,
                },
                Health::new(30.0),
                Collider { radius: 17.0 },
                WorldPosition::default(),
            ))
            .id();
        app.world_mut().spawn((
            Projectile {
                damage: 10.0,
                weapon: 0,
                pierce: 0,
            },
            Collider { radius: 5.0 },
            WorldPosition::default(),
        ));

        app.update();

        assert_eq!(app.world().get::<Health>(player).unwrap().current, 100.0);
        assert_eq!(app.world().get::<Health>(enemy).unwrap().current, 20.0);
    }

    #[test]
    fn damage_messages_are_applied_and_clamped() {
        let mut app = App::new();
        app.init_resource::<RunStats>()
            .add_message::<DamageMessage>()
            .add_message::<DamageApplied>()
            .add_systems(
                Update,
                (
                    survivors_core::apply_damage::<DamageSource>,
                    record_damage_stats,
                )
                    .chain(),
            );
        let target = app.world_mut().spawn(Health::new(12.0)).id();
        app.world_mut()
            .resource_mut::<Messages<DamageMessage>>()
            .write(DamageMessage {
                target,
                amount: 20.0,
                source: DamageSource::Weapon {
                    index: 0,
                    orbital: false,
                },
            });

        app.update();

        assert_eq!(app.world().get::<Health>(target).unwrap().current, 0.0);
        assert_eq!(app.world().resource::<RunStats>().damage_dealt, 12.0);
    }
}
