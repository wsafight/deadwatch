use std::f32::consts::TAU;

use bevy::prelude::*;
use survivors_core::spawn_pooled;

use super::super::{
    Collider, Elite, Enemy, EnemyKind, Facing, GameplayConfig, Health, InactiveEnemy,
    OrbitalHitCooldown, Player, RunEntity, RunRng, RunStats, SpawnClock, Velocity, WaveDirector,
    WorldPosition,
};

#[allow(clippy::too_many_arguments)]
pub fn spawn_enemies(
    mut commands: Commands,
    time: Res<Time<Fixed>>,
    config: Res<GameplayConfig>,
    stats: Res<RunStats>,
    mut director: ResMut<WaveDirector>,
    mut clock: ResMut<SpawnClock>,
    mut run_rng: ResMut<RunRng>,
    players: Query<&WorldPosition, With<Player>>,
    enemies: Query<Entity, With<Enemy>>,
    inactive_enemies: Query<Entity, With<InactiveEnemy>>,
    arena: Res<super::super::map::Arena>,
) {
    if !director.spawning_enabled() {
        clock.cooldown = clock.cooldown.max(config.spawning.minimum_interval);
        return;
    }

    clock.cooldown = (clock.cooldown - time.delta_secs()).max(0.0);
    if clock.cooldown > 0.0 {
        return;
    }

    let active_enemies = enemies.iter().count();
    if active_enemies >= config.spawning.max_enemies {
        return;
    }

    let Ok(player_position) = players.single() else {
        return;
    };
    clock.cooldown = config.spawn_interval(stats.elapsed);

    let available_slots = config.spawning.max_enemies - active_enemies;
    let spawn_count = config.spawn_batch(stats.elapsed).min(available_slots);
    let mut pooled_enemies = inactive_enemies.iter();
    for _ in 0..spawn_count {
        let angle = run_rng.range_f32(0.0, TAU);
        let wobble = run_rng.range_f32(
            -config.spawning.distance_wobble * 0.5,
            config.spawning.distance_wobble * 0.5,
        );
        let offset = Vec2::from_angle(angle) * (config.spawning.spawn_distance + wobble);
        let position = arena.spawn_position(player_position.0 + offset, config.max_enemy_radius());
        if position.distance_squared(player_position.0) < 180.0_f32.powi(2) {
            continue;
        }
        let kind = enemy_kind(&config, stats.elapsed, &mut run_rng);
        let archetype = config.enemy(kind);
        let elite = director.take_pending_elite();
        let rank_scale = if elite {
            config.waves.elite_scale_multiplier
        } else {
            1.0
        };
        let health_scale = 1.0 + stats.elapsed * config.spawning.health_growth_per_second;
        let health_multiplier = if elite {
            config.waves.elite_health_multiplier
        } else {
            1.0
        };
        let speed_multiplier = if elite {
            config.waves.elite_speed_multiplier
        } else {
            1.0
        };
        let damage_multiplier = if elite {
            config.waves.elite_damage_multiplier
        } else {
            1.0
        };
        let experience_multiplier = if elite {
            config.waves.elite_experience_multiplier
        } else {
            1.0
        };

        let enemy_bundle = (
            Enemy {
                speed: (archetype.speed + stats.elapsed * archetype.speed_growth_per_second)
                    * speed_multiplier,
                contact_damage: archetype.contact_damage * damage_multiplier,
                experience: (archetype.experience as f32 * experience_multiplier).round() as u32,
                kind,
            },
            RunEntity,
            Health::new(archetype.health * health_scale * health_multiplier),
            OrbitalHitCooldown::default(),
            Velocity::default(),
            Facing::default(),
            Collider {
                radius: config.enemies.base_radius * archetype.scale * rank_scale,
            },
            WorldPosition(position),
        );

        let entity =
            spawn_pooled::<InactiveEnemy, _>(&mut commands, &mut pooled_enemies, enemy_bundle);
        if elite {
            commands.entity(entity).insert(Elite);
        }
    }
}

#[allow(clippy::type_complexity)]
pub fn steer_enemies(
    arena: Res<super::super::map::Arena>,
    players: Query<&WorldPosition, (With<Player>, Without<Enemy>)>,
    mut enemies: Query<
        (
            &WorldPosition,
            &Enemy,
            &Collider,
            &mut Velocity,
            &mut Facing,
        ),
        (Without<Player>, Without<super::super::Boss>),
    >,
) {
    let Ok(player_position) = players.single() else {
        return;
    };
    let target = player_position.0;

    for (position, enemy, collider, mut velocity, mut facing) in &mut enemies {
        let direction =
            (arena.waypoint(position.0, target, collider.radius) - position.0).normalize_or_zero();
        velocity.0 = direction * enemy.speed;
        if direction != Vec2::ZERO {
            facing.0 = direction;
        }
    }
}

fn enemy_kind(config: &GameplayConfig, elapsed: f32, rng: &mut RunRng) -> EnemyKind {
    if elapsed > config.spawning.hunter_start_seconds
        && rng.one_in(config.spawning.hunter_frequency)
    {
        EnemyKind::Hunter
    } else if elapsed > config.spawning.brute_start_seconds
        && rng.one_in(config.spawning.brute_frequency)
    {
        EnemyKind::Brute
    } else {
        EnemyKind::Walker
    }
}
