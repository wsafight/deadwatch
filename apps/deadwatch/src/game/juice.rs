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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::EnemyKind;
    use std::time::Duration;

    fn spawn_enemy(app: &mut App, position: Vec2, elite: bool, boss: bool) -> Entity {
        let mut entity = app.world_mut().spawn((
            Enemy {
                speed: 1.0,
                contact_damage: 1.0,
                experience: 1,
                kind: EnemyKind::Walker,
            },
            WorldPosition(position),
            Collider { radius: 10.0 },
        ));
        if elite {
            entity.insert(Elite);
        }
        if boss {
            entity.insert(Boss::default());
        }
        entity.id()
    }

    fn knockback_harness() -> App {
        let mut app = App::new();
        app.add_message::<DamageApplied>()
            .add_systems(Update, apply_enemy_knockback);
        app.world_mut()
            .spawn((Player, WorldPosition(Vec2::ZERO)));
        app
    }

    fn hit(app: &mut App, target: Entity, source: DamageSource) {
        app.world_mut().write_message(DamageApplied {
            target,
            amount: 5.0,
            source,
            fatal: false,
        });
    }

    #[test]
    fn weapon_hits_push_enemies_away_from_the_player() {
        let mut app = knockback_harness();
        let enemy = spawn_enemy(&mut app, Vec2::new(100.0, 0.0), false, false);
        hit(&mut app, enemy, DamageSource::Weapon { index: 0, orbital: false });
        app.update();
        let pos = app.world().get::<WorldPosition>(enemy).unwrap().0;
        assert!(pos.x > 100.0, "knockback must push outward: {pos:?}");
        assert!(pos.x <= 112.6, "push is capped without an arena: {pos:?}");
    }

    #[test]
    fn elites_are_pushed_less_and_bosses_not_at_all() {
        let mut app = knockback_harness();
        let elite = spawn_enemy(&mut app, Vec2::new(100.0, 0.0), true, false);
        let boss = spawn_enemy(&mut app, Vec2::new(0.0, 100.0), false, true);
        hit(&mut app, elite, DamageSource::Weapon { index: 0, orbital: false });
        hit(&mut app, boss, DamageSource::Weapon { index: 0, orbital: false });
        app.update();
        let elite_pos = app.world().get::<WorldPosition>(elite).unwrap().0;
        assert!(elite_pos.x > 100.0);
        assert!(elite_pos.x < 105.0, "elite push is the small shove");
        assert_eq!(app.world().get::<WorldPosition>(boss).unwrap().0, Vec2::new(0.0, 100.0));
    }

    #[test]
    fn contact_and_burning_damage_never_knock_back() {
        let mut app = knockback_harness();
        for (offset, source) in [
            (Vec2::new(100.0, 0.0), DamageSource::EnemyContact),
            (Vec2::new(0.0, 100.0), DamageSource::Burning),
        ] {
            let enemy = spawn_enemy(&mut app, offset, false, false);
            hit(&mut app, enemy, source);
        }
        app.update();
        let mut query = app.world_mut().query_filtered::<&WorldPosition, With<Enemy>>();
        let positions: Vec<Vec2> = query.iter(app.world()).map(|p| p.0).collect();
        assert!(positions.contains(&Vec2::new(100.0, 0.0)));
        assert!(positions.contains(&Vec2::new(0.0, 100.0)));
    }

    #[test]
    fn hits_on_despawned_enemies_are_ignored_without_panicking() {
        let mut app = knockback_harness();
        let enemy = spawn_enemy(&mut app, Vec2::new(100.0, 0.0), false, false);
        hit(&mut app, enemy, DamageSource::Weapon { index: 0, orbital: false });
        app.world_mut().entity_mut(enemy).despawn();
        app.update();
    }

    #[test]
    fn enemies_on_top_of_the_player_do_not_produce_nan() {
        let mut app = knockback_harness();
        let enemy = spawn_enemy(&mut app, Vec2::ZERO, false, false);
        hit(&mut app, enemy, DamageSource::Weapon { index: 0, orbital: false });
        app.update();
        let pos = app.world().get::<WorldPosition>(enemy).unwrap().0;
        assert!(pos.is_finite(), "position became non-finite: {pos:?}");
    }

    #[test]
    fn combo_timer_expiry_resets_the_streak() {
        let mut app = App::new();
        app.init_resource::<Time<Fixed>>()
            .init_resource::<RunStats>()
            .add_systems(Update, tick_combo_timer);
        {
            let mut stats = app.world_mut().resource_mut::<RunStats>();
            stats.combo = 5;
            stats.combo_timer = 0.1;
        }
        app.world_mut()
            .resource_mut::<Time<Fixed>>()
            .advance_by(Duration::from_secs_f32(0.05));
        app.update();
        assert_eq!(app.world().resource::<RunStats>().combo, 5);
        app.world_mut()
            .resource_mut::<Time<Fixed>>()
            .advance_by(Duration::from_secs_f32(0.1));
        app.update();
        assert_eq!(app.world().resource::<RunStats>().combo, 0);
        assert_eq!(app.world().resource::<RunStats>().combo_timer, 0.0);
    }

    #[test]
    fn combo_timer_never_goes_negative() {
        let mut app = App::new();
        app.init_resource::<Time<Fixed>>()
            .init_resource::<RunStats>()
            .add_systems(Update, tick_combo_timer);
        {
            let mut stats = app.world_mut().resource_mut::<RunStats>();
            stats.combo = 3;
            stats.combo_timer = 0.001;
        }
        app.world_mut()
            .resource_mut::<Time<Fixed>>()
            .advance_by(Duration::from_secs_f32(60.0));
        app.update();
        assert_eq!(app.world().resource::<RunStats>().combo_timer, 0.0);
    }
}
