use super::{
    Collider, Enemy, EnemyKind, Facing, GameplayConfig, Health, InactiveEnemy, OrbitalHitCooldown,
    Player, RunEntity, Velocity, WaveDirector, WavePhase, WorldPosition,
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
                speed: 60.0,
                contact_damage: 25.0,
                experience: 100,
                kind: EnemyKind::Brute,
            },
            Health::new(config.enemies.brute.health * 20.0),
            Collider {
                radius: config.enemies.base_radius * 3.0,
            },
            OrbitalHitCooldown::default(),
            Velocity::default(),
            Facing::default(),
            RunEntity,
            WorldPosition(spawn),
        ),
    );
}

pub fn steer_boss(
    arena: Res<super::map::Arena>,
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
        let before = boss.timer;
        let enraged = health.current < health.max * 0.5;
        boss.timer =
            (boss.timer + time.delta_secs() * if enraged { 1.3 } else { 1.0 }).rem_euclid(7.0);
        if before < 3.0 || boss.timer < 3.0 {
            boss.direction =
                (arena.waypoint(position.0, player.0, 52.0) - position.0).normalize_or_zero();
        }
        let speed = if boss.timer < 3.0 {
            55.0
        } else if boss.timer < 4.0 {
            0.0
        } else if boss.timer < 4.8 {
            460.0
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
