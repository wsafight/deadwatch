use super::{
    AltarKind, Collider, Enemy, EnemyBolt, EnemyKind, Facing, GameplayConfig, Health,
    InactiveEnemy, Lifetime, OrbitalHitCooldown, Player, RunEntity, RunStats, Velocity,
    WaveDirector, WavePhase, WorldAltar, WorldPosition,
};
use crate::app_state::GameState;
use bevy::prelude::*;
use std::f32::consts::TAU;
use survivors_core::spawn_pooled;

const ALTAR_INTERVAL_SECS: f32 = 90.0;
const MAX_ACTIVE_ALTARS: usize = 2;

#[derive(Component, Default)]
pub struct Boss {
    pub timer: f32,
    pub direction: Vec2,
}

impl Boss {
    pub fn phase(health: &Health, config: &GameplayConfig) -> u8 {
        let ratio = if health.max > 0.0 {
            health.current / health.max
        } else {
            1.0
        };
        if ratio <= config.boss.phase3 {
            3
        } else if ratio <= config.boss.phase2 {
            2
        } else {
            1
        }
    }
}
#[derive(Resource, Default)]
pub struct RunObjective {
    pub boss_spawned: bool,
    pub won: bool,
    pub boss_defeated: bool,
    pub settled: bool,
    pub altars_spawned: u32,
}

pub fn spawn_boss(
    mut commands: Commands,
    config: Res<GameplayConfig>,
    director: Res<WaveDirector>,
    mut objective: ResMut<RunObjective>,
    players: Query<&WorldPosition, With<Player>>,
    inactive: Query<Entity, With<InactiveEnemy>>,
    arena: Res<super::map::Arena>,
) {
    if objective.boss_spawned || director.snapshot().phase != WavePhase::Complete {
        return;
    }
    let Ok(player) = players.single() else {
        return;
    };
    objective.boss_spawned = true;
    let spawn = [Vec2::Y, Vec2::X, -Vec2::Y, -Vec2::X]
        .into_iter()
        .map(|direction| {
            arena.spawn_position(player.0 + direction * 420.0, config.max_enemy_radius())
        })
        .max_by(|a, b| {
            a.distance_squared(player.0)
                .total_cmp(&b.distance_squared(player.0))
        })
        .unwrap_or(player.0 + Vec2::Y * 420.0);
    spawn_pooled::<InactiveEnemy, _>(
        &mut commands,
        &mut inactive.iter(),
        (
            Boss::default(),
            Enemy {
                speed: config.boss.speed,
                contact_damage: config.boss.contact_damage,
                experience: 100,
                kind: EnemyKind::Brute,
            },
            Health::new(config.boss.health),
            Collider {
                radius: config.enemies.base_radius * 3.0,
            },
            OrbitalHitCooldown::default(),
            Velocity::default(),
            Facing::default(),
            super::EnemyAction::default(),
            RunEntity,
            WorldPosition(spawn),
        ),
    );
}

pub fn altar_for_index(index: u32) -> WorldAltar {
    match index % 3 {
        0 => WorldAltar {
            kind: AltarKind::Healing,
            value: 30.0,
        },
        1 => WorldAltar {
            kind: AltarKind::Overdrive,
            value: 0.65,
        },
        _ => WorldAltar {
            kind: AltarKind::Greed,
            value: 45.0,
        },
    }
}

pub fn spawn_altars(
    mut commands: Commands,
    stats: Res<RunStats>,
    mut objective: ResMut<RunObjective>,
    players: Query<&WorldPosition, With<Player>>,
    existing: Query<(), With<WorldAltar>>,
    arena: Res<super::map::Arena>,
) {
    let next_time = (objective.altars_spawned + 1) as f32 * ALTAR_INTERVAL_SECS;
    if stats.elapsed < next_time || existing.iter().len() >= MAX_ACTIVE_ALTARS {
        return;
    }
    let Ok(player) = players.single() else {
        return;
    };
    let index = objective.altars_spawned;
    objective.altars_spawned += 1;
    let angle = index as f32 * 2.15 + 0.65;
    let offset = Vec2::from_angle(angle) * 340.0;
    let position = arena.spawn_position(player.0 + offset, 24.0);
    commands.spawn((
        altar_for_index(index),
        RunEntity,
        Collider { radius: 22.0 },
        WorldPosition(position),
    ));
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn steer_boss(
    mut commands: Commands,
    arena: Res<super::map::Arena>,
    config: Res<GameplayConfig>,
    time: Res<Time<Fixed>>,
    mut skill_events: MessageWriter<super::EnemySkillEvent>,
    players: Query<&WorldPosition, With<Player>>,
    active_enemies: Query<(), (With<Enemy>, Without<InactiveEnemy>)>,
    mut bosses: Query<
        (
            &WorldPosition,
            &Health,
            &mut Boss,
            &mut Velocity,
            &mut Facing,
        ),
        Without<Player>,
    >,
) {
    let Ok(player) = players.single() else {
        return;
    };
    let mut enemy_count = active_enemies.iter().len();
    for (position, health, mut boss, mut velocity, mut facing) in &mut bosses {
        let phase = Boss::phase(health, &config);
        let cycle = match phase {
            3 => 8.5,
            2 => 7.5,
            _ => 7.0,
        };
        let rate = match phase {
            3 => 1.15,
            2 => 1.2,
            _ => 1.0,
        };
        let before = boss.timer;
        boss.timer = (boss.timer + time.delta_secs() * rate).rem_euclid(cycle);
        if before < 3.0 || boss.timer < 3.0 {
            boss.direction =
                (arena.waypoint(position.0, player.0, 52.0) - position.0).normalize_or_zero();
        } else if phase == 3 && before < 5.2 && boss.timer >= 5.2 {
            boss.direction = Vec2::from_angle(boss.direction.to_angle() + 1.8);
            skill_events.write(super::EnemySkillEvent::BossChargeStart {
                origin: position.0,
                dir: boss.direction,
            });
        }
        if before < 4.0 && boss.timer >= 4.0 {
            skill_events.write(super::EnemySkillEvent::BossChargeStart {
                origin: position.0,
                dir: boss.direction,
            });
        }

        // Phase 2 & 3 radial bolt barrage after the primary charge.
        if phase >= 2 && before < 4.8 && boss.timer >= 4.8 {
            let count = if phase == 3 { 12 } else { 8 };
            let base_angle = boss.direction.to_angle();
            spawn_boss_barrage(
                &mut commands,
                position.0,
                count,
                base_angle,
                235.0,
                config.boss.contact_damage * 0.72,
                super::EnemyBoltKind::BossCursedOrb,
            );
            skill_events.write(super::EnemySkillEvent::BossBarrage {
                origin: position.0,
                spiral: false,
            });
        }

        // Phase 3 secondary spiral barrage + Hunter escort summon after second charge.
        if phase == 3 && before < 6.0 && boss.timer >= 6.0 {
            let base_angle = boss.direction.to_angle() + TAU / 16.0;
            spawn_boss_barrage(
                &mut commands,
                position.0,
                8,
                base_angle,
                265.0,
                config.boss.contact_damage * 0.78,
                super::EnemyBoltKind::BossSpiralOrb,
            );
            skill_events.write(super::EnemySkillEvent::BossBarrage {
                origin: position.0,
                spiral: true,
            });
            for side in [-1.0_f32, 1.0] {
                if enemy_count >= config.spawning.max_enemies {
                    break;
                }
                let perp = Vec2::new(-boss.direction.y, boss.direction.x) * side;
                let spawn_pos = arena.spawn_position(
                    position.0 + perp * 95.0,
                    config.enemies.base_radius * config.enemies.hunter.scale,
                );
                let hunter = &config.enemies.hunter;
                commands.spawn((
                    Enemy {
                        speed: hunter.speed * 1.15,
                        contact_damage: hunter.contact_damage,
                        experience: hunter.experience,
                        kind: EnemyKind::Hunter,
                    },
                    Health::new(hunter.health * 1.6),
                    Collider {
                        radius: config.enemies.base_radius * hunter.scale,
                    },
                    OrbitalHitCooldown::default(),
                    Velocity::default(),
                    Facing::default(),
                    super::EnemyAction::default(),
                    RunEntity,
                    WorldPosition(spawn_pos),
                ));
                skill_events.write(super::EnemySkillEvent::BossSummon { pos: spawn_pos });
                enemy_count += 1;
            }
        }

        let speed = if boss.timer < 3.0 {
            config.boss.speed
        } else if boss.timer < 4.0 {
            0.0
        } else if boss.timer < 4.8 {
            460.0
        } else if phase >= 2 && boss.timer < 5.2 {
            40.0
        } else if phase == 3 && boss.timer < 6.0 {
            420.0
        } else {
            30.0
        };
        velocity.0 = boss.direction * speed;
        facing.0 = boss.direction;
    }
}

fn spawn_boss_barrage(
    commands: &mut Commands,
    origin: Vec2,
    count: usize,
    base_angle: f32,
    speed: f32,
    damage: f32,
    kind: super::EnemyBoltKind,
) {
    for i in 0..count {
        let angle = base_angle + TAU * (i as f32 / count as f32);
        let dir = Vec2::from_angle(angle);
        commands.spawn((
            EnemyBolt { damage, kind },
            RunEntity,
            WorldPosition(origin + dir * 28.0),
            Velocity(dir * speed),
            Lifetime { remaining: 2.3 },
            Collider { radius: 8.5 },
        ));
    }
}

pub fn detect_victory(
    objective: Res<RunObjective>,
    players: Query<&Health, With<Player>>,
    mut next: ResMut<NextState<GameState>>,
) {
    if objective.boss_spawned
        && objective.boss_defeated
        && players.single().is_ok_and(|health| health.current > 0.0)
    {
        next.set(GameState::Victory);
    }
}
pub fn mark_victory(mut objective: ResMut<RunObjective>) {
    objective.won = true;
}
pub fn reset_objective(mut objective: ResMut<RunObjective>, players: Query<(), With<Player>>) {
    if players.is_empty() {
        *objective = RunObjective::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn altars_cycle_healing_overdrive_greed() {
        assert_eq!(altar_for_index(0).kind, AltarKind::Healing);
        assert_eq!(altar_for_index(1).kind, AltarKind::Overdrive);
        assert_eq!(altar_for_index(2).kind, AltarKind::Greed);
        assert_eq!(altar_for_index(3).kind, AltarKind::Healing);
    }

    #[test]
    fn boss_phase_follows_health_ratio_thresholds() {
        let config = GameplayConfig::default();
        let health_at = |ratio: f32| Health {
            current: 100.0 * ratio,
            max: 100.0,
        };
        assert_eq!(Boss::phase(&health_at(1.0), &config), 1);
        assert_eq!(Boss::phase(&health_at(config.boss.phase2 + 0.01), &config), 1);
        assert_eq!(Boss::phase(&health_at(config.boss.phase2), &config), 2);
        assert_eq!(Boss::phase(&health_at(config.boss.phase3 + 0.01), &config), 2);
        assert_eq!(Boss::phase(&health_at(config.boss.phase3), &config), 3);
        assert_eq!(Boss::phase(&health_at(0.0), &config), 3);
    }

    #[test]
    fn boss_phase_treats_zero_max_health_as_full() {
        let config = GameplayConfig::default();
        let broken = Health {
            current: 0.0,
            max: 0.0,
        };
        assert_eq!(
            Boss::phase(&broken, &config),
            1,
            "a zero-max boss must not divide by zero or report phase 3"
        );
    }

    #[test]
    fn victory_requires_both_flags_and_a_living_player() {
        let mut app = App::new();
        app.init_resource::<NextState<GameState>>()
            .insert_resource(RunObjective {
                boss_spawned: true,
                boss_defeated: true,
                ..default()
            })
            .add_systems(Update, detect_victory);
        // No player at all: no victory.
        app.update();
        assert!(matches!(
            app.world().resource::<NextState<GameState>>(),
            NextState::Unchanged
        ));
        // Dead player: no victory.
        app.world_mut().spawn((
            Player,
            Health {
                current: 0.0,
                max: 100.0,
            },
        ));
        app.update();
        assert!(matches!(
            app.world().resource::<NextState<GameState>>(),
            NextState::Unchanged
        ));
        // Living player: victory.
        app.world_mut()
            .query_filtered::<&mut Health, With<Player>>()
            .single_mut(app.world_mut())
            .unwrap()
            .current = 50.0;
        app.update();
        assert!(matches!(
            app.world().resource::<NextState<GameState>>(),
            NextState::Pending(GameState::Victory)
        ));
    }

    #[test]
    fn reset_objective_only_fires_without_players() {
        let mut app = App::new();
        app.insert_resource(RunObjective {
            boss_spawned: true,
            boss_defeated: true,
            altars_spawned: 4,
            ..default()
        })
        .add_systems(Update, reset_objective);
        app.world_mut().spawn(Player);
        app.update();
        assert!(app.world().resource::<RunObjective>().boss_spawned);
        let player = app
            .world_mut()
            .query_filtered::<Entity, With<Player>>()
            .single(app.world())
            .unwrap();
        app.world_mut().entity_mut(player).despawn();
        app.update();
        let objective = app.world().resource::<RunObjective>();
        assert!(!objective.boss_spawned);
        assert!(!objective.boss_defeated);
        assert_eq!(objective.altars_spawned, 0);
    }
}
