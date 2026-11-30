use std::f32::consts::TAU;

use bevy::prelude::*;
use survivors_core::spawn_pooled;

use super::super::{
    Collider, Elite, EliteAffix, Enemy, EnemyAction, EnemyKind, Facing, GameplayConfig, Health,
    InactiveEnemy, OrbitalHitCooldown, Player, RunEntity, RunRng, RunStats, SpawnDirector,
    Velocity, WaveDirector, WorldPosition,
};

#[allow(clippy::too_many_arguments)]
pub fn spawn_enemies(
    mut commands: Commands,
    time: Res<Time<Fixed>>,
    config: Res<GameplayConfig>,
    stats: Res<RunStats>,
    mut director: ResMut<WaveDirector>,
    mut spawns: ResMut<SpawnDirector>,
    mut run_rng: ResMut<RunRng>,
    players: Query<&WorldPosition, With<Player>>,
    enemies: Query<Entity, With<Enemy>>,
    inactive_enemies: Query<Entity, With<InactiveEnemy>>,
    arena: Res<super::super::map::Arena>,
) {
    let active_enemies = enemies.iter().count();
    let spawn_count = spawns.poll(
        config.spawning.pacing(),
        time.delta_secs(),
        stats.elapsed,
        active_enemies,
        director.spawning_enabled(),
    );
    if spawn_count == 0 {
        return;
    }

    let Ok(player_position) = players.single() else {
        return;
    };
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

        let initial_timer = match kind {
            EnemyKind::Hunter => run_rng.range_f32(0.0, 1.5),
            EnemyKind::Brute => run_rng.range_f32(0.0, 1.8),
            EnemyKind::Ranged => run_rng.range_f32(0.0, 1.3),
            EnemyKind::Walker | EnemyKind::Exploder => 0.0,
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
            EnemyAction {
                timer: initial_timer,
                phase: 0,
            },
            Collider {
                radius: config.enemies.base_radius * archetype.scale * rank_scale,
            },
            WorldPosition(position),
        );

        let entity =
            spawn_pooled::<InactiveEnemy, _>(&mut commands, &mut pooled_enemies, enemy_bundle);
        if elite {
            commands.entity(entity).insert(Elite);
            commands.entity(entity).insert(match run_rng.index(4) {
                0 => EliteAffix::Armored,
                1 => EliteAffix::Swift,
                2 => EliteAffix::Volatile,
                _ => EliteAffix::Commander,
            });
        }
    }
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn steer_enemies(
    mut commands: Commands,
    arena: Res<super::super::map::Arena>,
    players: Query<(Entity, &WorldPosition, &Health), (With<Player>, Without<Enemy>)>,
    time: Res<Time<Fixed>>,
    mut stats: ResMut<RunStats>,
    mut damage: MessageWriter<super::super::DamageMessage>,
    mut skill_events: MessageWriter<super::super::EnemySkillEvent>,
    mut enemies: Query<
        (
            &WorldPosition,
            &Enemy,
            &Collider,
            &mut Velocity,
            &mut Facing,
            &mut EnemyAction,
            Option<&EliteAffix>,
        ),
        (Without<Player>, Without<super::super::Boss>),
    >,
    mut commanders: Local<Vec<Vec2>>,
) {
    let Ok((player_entity, player_position, player_health)) = players.single() else {
        return;
    };
    let target = player_position.0;
    let dt = time.delta_secs();
    commanders.clear();
    commanders.extend(
        enemies
            .iter()
            .filter_map(|(position, _, _, _, _, _, affix)| {
                matches!(affix, Some(EliteAffix::Commander)).then_some(position.0)
            }),
    );

    for (position, enemy, collider, mut velocity, mut facing, mut action, affix) in &mut enemies {
        let direction =
            (arena.waypoint(position.0, target, collider.radius) - position.0).normalize_or_zero();
        action.timer += dt;
        let (cycle, windup, act, recover) = match enemy.kind {
            EnemyKind::Hunter => (2.5, 0.7, 0.45, 0.8),
            EnemyKind::Brute => (3.2, 0.8, 0.4, 1.0),
            EnemyKind::Ranged => (2.2, 0.7, 0.2, 0.9),
            EnemyKind::Exploder => (999.0, 0.8, 0.1, 0.0),
            EnemyKind::Walker => (999.0, 0.0, 0.0, 0.0),
        };
        if action.timer >= cycle {
            if matches!(enemy.kind, EnemyKind::Ranged)
                && arena.obstacles().blocked(position.0, target, 7.0)
            {
                action.timer = cycle - 0.35;
            } else {
                action.timer = 0.0;
                action.phase = 1;
            }
        }
        let swift = matches!(affix, Some(EliteAffix::Swift));
        let commanded = commanders
            .iter()
            .any(|origin| origin.distance_squared(position.0) < 140.0 * 140.0);
        let speed = enemy.speed
            * if swift { 1.25 } else { 1.0 }
            * if commanded && matches!(enemy.kind, EnemyKind::Walker) {
                1.18
            } else {
                1.0
            };
        let (move_speed, face) = match enemy.kind {
            EnemyKind::Walker => (speed, direction),
            EnemyKind::Ranged if position.0.distance(target) < 280.0 => {
                if action.phase == 1 && action.timer < windup {
                    (0.0, direction)
                } else {
                    (speed * 0.35, direction)
                }
            }
            EnemyKind::Exploder if position.0.distance(target) < 70.0 => {
                if action.phase != 1 {
                    action.phase = 1;
                    action.timer = 0.0;
                }
                (0.0, direction)
            }
            _ if action.phase == 1 && action.timer < windup => (speed * 0.15, direction),
            _ if action.phase == 1 && action.timer < windup + act => (
                speed
                    * if matches!(enemy.kind, EnemyKind::Hunter) {
                        2.4
                    } else {
                        1.8
                    },
                direction,
            ),
            _ if action.phase == 1 && action.timer < windup + act + recover => {
                (speed * 0.35, direction)
            }
            _ => {
                action.phase = 0;
                (speed, direction)
            }
        };
        velocity.0 = face * move_speed;
        if face != Vec2::ZERO {
            facing.0 = face;
        }
        let prev_t = action.timer - dt;
        if action.phase == 1 && prev_t < windup && action.timer >= windup {
            match enemy.kind {
                EnemyKind::Ranged => {
                    commands.spawn((
                        super::super::EnemyBolt {
                            damage: enemy.contact_damage * 1.35,
                            kind: super::super::EnemyBoltKind::ArcaneSpear,
                        },
                        super::super::RunEntity,
                        WorldPosition(position.0),
                        Velocity(direction * 245.0),
                        super::super::Lifetime { remaining: 1.75 },
                        Collider { radius: 7.0 },
                    ));
                    skill_events.write(super::super::EnemySkillEvent::RangedCast {
                        origin: position.0,
                        dir: direction,
                    });
                }
                EnemyKind::Hunter => {
                    skill_events.write(super::super::EnemySkillEvent::HunterLunge {
                        origin: position.0,
                        dir: direction,
                    });
                }
                _ => {}
            }
        }
        if matches!(enemy.kind, EnemyKind::Brute)
            && action.phase == 1
            && prev_t < windup + act
            && action.timer >= windup + act
        {
            let slam_radius = 78.0;
            skill_events.write(super::super::EnemySkillEvent::BruteSlam {
                origin: position.0,
                radius: slam_radius,
            });
            if player_health.current > 0.0
                && position.0.distance_squared(target) <= slam_radius * slam_radius
            {
                stats.pending_hit = "brute_slam".into();
                damage.write(super::super::DamageMessage {
                    target: player_entity,
                    amount: enemy.contact_damage * 1.15,
                    source: super::super::DamageSource::EnemyContact,
                });
            }
        }
        let _ = cycle;
    }
}

fn enemy_kind(config: &GameplayConfig, elapsed: f32, rng: &mut RunRng) -> EnemyKind {
    if elapsed > config.spawning.exploder_start_seconds
        && rng.one_in(config.spawning.exploder_frequency)
    {
        EnemyKind::Exploder
    } else if elapsed > config.spawning.ranged_start_seconds
        && rng.one_in(config.spawning.ranged_frequency)
    {
        EnemyKind::Ranged
    } else if elapsed > config.spawning.hunter_start_seconds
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
