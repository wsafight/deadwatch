use super::{
    Collider, Enemy, EnemyKind, Facing, GameplayConfig, Health, InactiveEnemy, OrbitalHitCooldown,
    Player, RunEntity, RunStats, Velocity, WaveDirector, WavePhase, WorldPosition,
};
use crate::app_state::GameState;
use bevy::prelude::*;
use survivors_core::spawn_pooled;

#[derive(Component, Default)]
pub struct Boss {
    pub timer: f32,
    pub direction: Vec2,
}
#[derive(Resource, Default)]
pub struct RunObjective {
    pub boss_spawned: bool,
    pub won: bool,
    pub boss_defeated: bool,
    pub settled: bool,
    pub altar_spawned: bool,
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
        .unwrap();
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

pub fn spawn_altars(
    mut commands: Commands,
    stats: Res<RunStats>,
    mut objective: ResMut<RunObjective>,
    players: Query<&WorldPosition, With<Player>>,
    arena: Res<super::map::Arena>,
) {
    if objective.altar_spawned || stats.elapsed < 180.0 {
        return;
    }
    let Ok(player) = players.single() else {
        return;
    };
    objective.altar_spawned = true;
    let position = arena.spawn_position(player.0 + Vec2::new(280.0, -220.0), 24.0);
    commands.spawn((
        super::WorldAltar { heal: 28.0 },
        RunEntity,
        Collider { radius: 22.0 },
        WorldPosition(position),
    ));
}

pub fn steer_boss(
    arena: Res<super::map::Arena>,
    config: Res<GameplayConfig>,
    time: Res<Time<Fixed>>,
    players: Query<&WorldPosition, With<Player>>,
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
    for (position, health, mut boss, mut velocity, mut facing) in &mut bosses {
        let ratio = if health.max > 0.0 {
            health.current / health.max
        } else {
            1.0
        };
        let phase = if ratio <= config.boss.phase3 {
            3
        } else if ratio <= config.boss.phase2 {
            2
        } else {
            1
        };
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
