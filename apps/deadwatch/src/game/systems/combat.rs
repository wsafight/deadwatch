use bevy::prelude::*;
use survivors_core::{PreviousPosition, sweep_circles};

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
    mut damage_messages: MessageWriter<DamageMessage>,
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
        let mut nearest: Option<(f32, Entity)> = None;
        let wall = arena.as_ref().and_then(|arena| {
            arena
                .obstacles
                .cast(start, projectile_position.0, projectile_collider.radius)
                .map(|hit| hit.0)
        });
        for enemy_entity in spatial_index.nearby(center, search_radius) {
            let Ok((_, enemy_position, enemy_collider, health, enemy_previous)) =
                enemies.get(enemy_entity)
            else {
                continue;
            };
            if health.current <= 0.0 {
                continue;
            }

            if let Some(impact) = sweep_circles(
                start,
                projectile_position.0,
                projectile_collider.radius,
                enemy_previous.map_or(enemy_position.0, |p| p.0),
                enemy_position.0,
                enemy_collider.radius,
            ) && nearest.is_none_or(|(time, id)| {
                let key = |entity: Entity| ids.get(entity).map_or(entity.to_bits(), |id| id.0);
                impact
                    .total_cmp(&time)
                    .then(key(enemy_entity).cmp(&key(id)))
                    .is_lt()
            }) {
                nearest = Some((impact, enemy_entity));
            }
        }
        if wall.is_some_and(|wall| nearest.is_none_or(|(time, _)| wall <= time)) {
            release_projectile(&mut commands, projectile_entity);
        } else if let Some((_, enemy_entity)) = nearest {
            release_projectile(&mut commands, projectile_entity);
            damage_messages.write(DamageMessage {
                target: enemy_entity,
                amount: projectile.damage,
                source: DamageSource::Weapon {
                    index: projectile.weapon,
                    orbital: false,
                },
            });
        }
    }
}

#[allow(clippy::type_complexity)]
pub fn resolve_orbital_hits(
    config: Res<GameplayConfig>,
    spatial_index: Res<EnemySpatialIndex>,
    mut damage_messages: MessageWriter<DamageMessage>,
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

            damage_messages.write(DamageMessage {
                target: enemy_entity,
                amount: orbital.damage,
                source: DamageSource::Weapon {
                    index: orbital.weapon,
                    orbital: true,
                },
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
            .add_systems(
                Update,
                (
                    crate::game::systems::rebuild_enemy_spatial_index,
                    resolve_projectile_hits,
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
