use bevy::prelude::*;

use super::{
    Boss, Collider, DamageApplied, DamageSource, Elite, Enemy, Player, RunStats, WorldPosition,
    map::Arena,
};

type KnockbackEnemyQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static mut WorldPosition,
        &'static Collider,
        Option<&'static Elite>,
        Option<&'static Boss>,
    ),
    (With<Enemy>, Without<Player>),
>;

/// Pushes struck enemies away from the player for crisp hit impact.
pub fn apply_enemy_knockback(
    arena: Option<Res<Arena>>,
    players: Query<&WorldPosition, With<Player>>,
    mut applied: MessageReader<DamageApplied>,
    mut enemies: KnockbackEnemyQuery,
) {
    let Ok(player_pos) = players.single() else {
        applied.clear();
        return;
    };
    for hit in applied.read() {
        if matches!(
            hit.source,
            DamageSource::EnemyContact | DamageSource::Burning
        ) {
            continue;
        }
        let Ok((mut enemy_pos, collider, elite, boss)) = enemies.get_mut(hit.target) else {
            continue;
        };
        if boss.is_some() {
            continue;
        }
        let push = if elite.is_some() { 4.0 } else { 12.5 };
        let dir = (enemy_pos.0 - player_pos.0).normalize_or_zero();
        if dir == Vec2::ZERO {
            continue;
        }
        let start = enemy_pos.0;
        let target = start + dir * push;
        enemy_pos.0 = arena.as_ref().map_or(target, |arena| {
            arena.obstacles().slide_circle(start, target, collider.radius)
        });
    }
}

/// Decays the active kill-streak combo timer during play.
pub fn tick_combo_timer(time: Res<Time<Fixed>>, mut stats: ResMut<RunStats>) {
    if stats.combo == 0 {
        return;
    }
    stats.combo_timer = (stats.combo_timer - time.delta_secs()).max(0.0);
    if stats.combo_timer <= 0.0 {
        stats.combo = 0;
    }
}
