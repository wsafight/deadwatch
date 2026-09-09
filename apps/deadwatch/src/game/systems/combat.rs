use bevy::prelude::*;
use survivors_core::{
    PreviousPosition, SweptCircleTarget, collect_swept_circle_hits, sweep_circles,
};
use survivors_gameplay::weapons::WeaponImpact;

use crate::app_state::GameState;

use super::super::{
    Collider, DamageApplied, DamageMessage, DamageSource, Enemy, EnemySpatialIndex, GameplayConfig,
    Health, Invulnerability, OrbitalHitCooldown, OrbitingWeapon, Player, Projectile, RunStats,
    WorldPosition,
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
    projectiles: Query<
        (
            Entity,
            &WorldPosition,
            &Collider,
            &Projectile,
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
    for (projectile_entity, projectile_position, projectile_collider, projectile, previous) in
        &projectiles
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
        if let Some(hit) = hits.first() {
            release_projectile(&mut commands, projectile_entity);
            impacts.write(WeaponImpact {
                target: hit.target,
                amount: projectile.damage,
                weapon: projectile.weapon,
                orbital: false,
            });
        } else if wall.is_some() {
            release_projectile(&mut commands, projectile_entity);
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
    mut damage_messages: MessageWriter<DamageMessage>,
    mut players: Query<
        (
            Entity,
            &mut WorldPosition,
            &Collider,
            &Health,
            &mut Invulnerability,
            Option<&PreviousPosition>,
        ),
        (With<Player>, Without<Enemy>),
    >,
    enemies: Query<
        (
            &WorldPosition,
            &Collider,
            &Health,
            &Enemy,
            Option<&PreviousPosition>,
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
        let Ok((enemy_position, enemy_collider, enemy_health, enemy, enemy_previous)) =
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

        damage_messages.write(DamageMessage {
            target: player_entity,
            amount: enemy.contact_damage,
            source: DamageSource::EnemyContact,
        });
        invulnerability.remaining = config.player.contact_invulnerability;
        let knockback = (player_position.0 - enemy_position.0).normalize_or_zero() * 24.0;
        player_position.0 += knockback;
        break;
    }
}

pub fn record_damage_stats(
    mut damage_messages: MessageReader<DamageApplied>,
    mut stats: ResMut<RunStats>,
) {
    for damage in damage_messages.read() {
        match damage.source {
            DamageSource::Weapon { .. }
            | DamageSource::Burning
            | DamageSource::Ability
            | DamageSource::Skill { .. } => stats.damage_dealt += damage.amount,
            DamageSource::EnemyContact => stats.damage_taken += damage.amount,
        }
    }
}

pub fn detect_game_over(
    players: Query<&Health, With<Player>>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    let Ok(health) = players.single() else {
        return;
    };
    if health.current <= 0.0 {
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
