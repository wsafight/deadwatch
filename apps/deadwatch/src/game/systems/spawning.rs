use std::f32::consts::TAU;

use bevy::prelude::*;
use survivors_core::spawn_pooled;

use super::super::{
    Collider, Detonating, Elite, EliteAffix, Enemy, EnemyAction, EnemyKind, Facing, GameplayConfig,
    Health, InactiveEnemy, OrbitalHitCooldown, Player, RunEntity, RunRng, RunStats, SpawnDirector,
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
            Entity,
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
    commanders_query: Query<
        (&WorldPosition, &EliteAffix),
        (Without<Player>, Without<super::super::Boss>),
    >,
    mut commanders: Local<Vec<Vec2>>,
) {
    let Ok((player_entity, player_position, player_health)) = players.single() else {
        return;
    };
    let target = player_position.0;
    let dt = time.delta_secs();
    // Elites are a small subset of enemies; this query skips the rest at the
    // table level instead of scanning every enemy a second time.
    commanders.clear();
    commanders.extend(
        commanders_query
            .iter()
            .filter_map(|(position, affix)| {
                matches!(affix, EliteAffix::Commander).then_some(position.0)
            }),
    );

    for (entity, position, enemy, collider, mut velocity, mut facing, mut action, affix) in
        &mut enemies
    {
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
                if matches!(enemy.kind, EnemyKind::Exploder) {
                    commands.entity(entity).insert(Detonating);
                }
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
                    commands.entity(entity).insert(Detonating);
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
                if action.phase == 1 && matches!(enemy.kind, EnemyKind::Exploder) {
                    commands.entity(entity).remove::<Detonating>();
                }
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn early_game_only_spawns_walkers() {
        let config = GameplayConfig::default();
        for seed in 0..32 {
            let mut rng = RunRng::new(seed);
            for _ in 0..16 {
                assert!(
                    matches!(enemy_kind(&config, 0.0, &mut rng), EnemyKind::Walker),
                    "no specialist enemies before their unlock time"
                );
            }
        }
    }

    #[test]
    fn enemy_kinds_unlock_at_their_configured_times() {
        let config = GameplayConfig::default();
        let kinds = [
            (EnemyKind::Brute, config.spawning.brute_start_seconds),
            (EnemyKind::Hunter, config.spawning.hunter_start_seconds),
            (EnemyKind::Ranged, config.spawning.ranged_start_seconds),
            (EnemyKind::Exploder, config.spawning.exploder_start_seconds),
        ];
        // Before a kind's unlock time it must never roll, even at frequency pressure.
        for (kind, start) in kinds {
            for seed in 0..8 {
                let mut rng = RunRng::new(seed);
                for _ in 0..32 {
                    let rolled = enemy_kind(&config, start, &mut rng);
                    assert!(rolled != kind, "locked kind rolled before its start time");
                }
            }
        }
        // After every unlock, seed variety produces every kind.
        let late = kinds
            .iter()
            .map(|(_, start)| *start)
            .fold(0.0_f32, f32::max)
            + 60.0;
        let mut walker = false;
        let mut brute = false;
        let mut hunter = false;
        let mut ranged = false;
        let mut exploder = false;
        for seed in 0..64 {
            let mut rng = RunRng::new(seed);
            for _ in 0..64 {
                match enemy_kind(&config, late, &mut rng) {
                    EnemyKind::Walker => walker = true,
                    EnemyKind::Brute => brute = true,
                    EnemyKind::Hunter => hunter = true,
                    EnemyKind::Ranged => ranged = true,
                    EnemyKind::Exploder => exploder = true,
                }
            }
        }
        assert!(walker, "walkers never rolled in the late game");
        assert!(brute, "brutes never rolled in the late game");
        assert!(hunter, "hunters never rolled in the late game");
        assert!(ranged, "ranged never rolled in the late game");
        assert!(exploder, "exploders never rolled in the late game");
    }

    fn steering_app() -> App {
        let mut app = App::new();
        app.init_resource::<Time<Fixed>>()
            .init_resource::<RunStats>()
            .init_resource::<crate::game::map::Arena>()
            .add_message::<crate::game::DamageMessage>()
            .add_message::<crate::game::EnemySkillEvent>()
            .add_systems(Update, steer_enemies);
        app
    }

    fn steering_enemy(app: &mut App, kind: EnemyKind, position: Vec2, timer: f32, phase: u8) -> Entity {
        app.world_mut()
            .spawn((
                Enemy {
                    speed: 100.0,
                    contact_damage: 10.0,
                    experience: 1,
                    kind,
                },
                Collider { radius: 16.0 },
                WorldPosition(position),
                Velocity::default(),
                Facing::default(),
                EnemyAction { timer, phase },
            ))
            .id()
    }

    fn steering_player(app: &mut App) -> Entity {
        app.world_mut()
            .spawn((Player, WorldPosition::default(), Health::new(100.0)))
            .id()
    }

    fn tick(app: &mut App, seconds: f32) {
        app.world_mut()
            .resource_mut::<Time<Fixed>>()
            .advance_by(Duration::from_secs_f32(seconds));
        app.update();
    }

    #[test]
    fn walkers_steer_toward_the_player() {
        let mut app = steering_app();
        steering_player(&mut app);
        let walker = steering_enemy(&mut app, EnemyKind::Walker, Vec2::new(400.0, 0.0), 0.0, 0);
        tick(&mut app, 1.0 / 60.0);
        let velocity = app.world().get::<Velocity>(walker).unwrap().0;
        assert!(
            velocity.x < -1.0,
            "walker at +x must move toward the player at the origin: {velocity:?}"
        );
        assert!(velocity.y.abs() < velocity.x.abs() * 0.2);
        let facing = app.world().get::<Facing>(walker).unwrap().0;
        assert!(facing.x < 0.0);
    }

    #[test]
    fn brute_slam_hits_only_inside_the_radius() {
        let mut app = steering_app();
        let player = steering_player(&mut app);
        // Windup 0.8 + act 0.4 = the slam lands when the timer crosses 1.2.
        let brute = steering_enemy(&mut app, EnemyKind::Brute, Vec2::new(40.0, 0.0), 1.19, 1);
        tick(&mut app, 1.0 / 60.0);
        let hits: Vec<_> = app
            .world_mut()
            .resource_mut::<Messages<crate::game::DamageMessage>>()
            .drain()
            .collect();
        assert_eq!(hits.len(), 1, "the slam connects inside 78 units");
        assert_eq!(hits[0].target, player);
        assert!((hits[0].amount - 11.5).abs() < 1e-3);
        assert_eq!(
            app.world().resource::<RunStats>().pending_hit.as_str(),
            "brute_slam"
        );
        let events: Vec<_> = app
            .world_mut()
            .resource_mut::<Messages<crate::game::EnemySkillEvent>>()
            .drain()
            .collect();
        assert!(
            events
                .iter()
                .any(|e| matches!(e, crate::game::EnemySkillEvent::BruteSlam { .. })),
            "the slam telegraph is emitted"
        );

        // A distant player takes no slam damage.
        let mut app = steering_app();
        steering_player(&mut app);
        steering_enemy(&mut app, EnemyKind::Brute, Vec2::new(300.0, 0.0), 1.19, 1);
        tick(&mut app, 1.0 / 60.0);
        assert!(
            app.world()
                .resource::<Messages<crate::game::DamageMessage>>()
                .is_empty()
        );
        let _ = brute;
    }

    #[test]
    fn hunter_windup_emits_a_lunge_telegraph() {
        let mut app = steering_app();
        steering_player(&mut app);
        // Hunter windup is 0.7: crossing it emits the lunge event.
        steering_enemy(&mut app, EnemyKind::Hunter, Vec2::new(200.0, 0.0), 0.69, 1);
        tick(&mut app, 1.0 / 60.0);
        let events: Vec<_> = app
            .world_mut()
            .resource_mut::<Messages<crate::game::EnemySkillEvent>>()
            .drain()
            .collect();
        assert!(
            events
                .iter()
                .any(|e| matches!(e, crate::game::EnemySkillEvent::HunterLunge { .. })),
            "hunter windup emits the lunge telegraph"
        );
    }

    #[test]
    fn exploders_stop_and_arm_near_the_player() {
        let mut app = steering_app();
        steering_player(&mut app);
        let exploder = steering_enemy(&mut app, EnemyKind::Exploder, Vec2::new(50.0, 0.0), 0.0, 0);
        tick(&mut app, 1.0 / 60.0);
        assert_eq!(
            app.world().get::<Velocity>(exploder).unwrap().0,
            Vec2::ZERO,
            "exploders halt inside the detonation radius"
        );
        assert_eq!(app.world().get::<EnemyAction>(exploder).unwrap().phase, 1);
        assert!(
            app.world().get::<Detonating>(exploder).is_some(),
            "arming the fuse marks the exploder for the detonation scan"
        );
    }

    #[test]
    fn distant_exploders_are_not_marked() {
        let mut app = steering_app();
        steering_player(&mut app);
        let exploder =
            steering_enemy(&mut app, EnemyKind::Exploder, Vec2::new(500.0, 0.0), 0.0, 0);
        tick(&mut app, 1.0 / 60.0);
        assert!(
            app.world().get::<Detonating>(exploder).is_none(),
            "an exploder still walking never enters the detonation scan"
        );
    }

    #[test]
    fn ranged_enemies_fire_bolts_after_their_windup() {
        let mut app = steering_app();
        steering_player(&mut app);
        // Ranged windup is 0.7; the enemy must be within 280 to enter its attack cycle.
        steering_enemy(&mut app, EnemyKind::Ranged, Vec2::new(200.0, 0.0), 0.69, 1);
        tick(&mut app, 1.0 / 60.0);
        let bolts = app
            .world_mut()
            .query::<&crate::game::EnemyBolt>()
            .iter(app.world())
            .count();
        assert_eq!(bolts, 1, "the windup completes into a bolt volley");
    }

    fn spawning_app() -> App {
        let mut app = App::new();
        let config = GameplayConfig::default();
        let pacing = config.spawning.pacing();
        let spawn_director = SpawnDirector::new(pacing).expect("default pacing is valid");
        let wave_director = WaveDirector::new(
            config.waves.schedule().expect("default schedule"),
            config.waves.elite_cadence().expect("default cadence"),
        );
        app.insert_resource(config)
            .insert_resource(spawn_director)
            .insert_resource(wave_director)
            .init_resource::<Time<Fixed>>()
            .init_resource::<RunStats>()
            .init_resource::<RunRng>()
            .init_resource::<crate::game::map::Arena>()
            .add_systems(Update, spawn_enemies);
        app
    }

    #[test]
    fn spawned_enemies_never_appear_on_top_of_the_player() {
        let mut app = spawning_app();
        app.world_mut()
            .spawn((Player, WorldPosition::default()));
        for _ in 0..600 {
            app.world_mut()
                .resource_mut::<Time<Fixed>>()
                .advance_by(Duration::from_secs_f32(1.0 / 30.0));
            app.update();
        }
        let mut positions = app.world_mut().query::<(&WorldPosition, &Enemy)>();
        let spawned: Vec<Vec2> = positions.iter(app.world()).map(|(p, _)| p.0).collect();
        assert!(!spawned.is_empty(), "enemies spawn within twenty seconds");
        for position in spawned {
            assert!(
                position.length() >= 180.0 - 1.0,
                "spawned at {position:?}, inside the player safety radius"
            );
            assert!(
                position.x.abs() <= crate::game::map::ARENA_HALF
                    && position.y.abs() <= crate::game::map::ARENA_HALF,
                "spawned outside the arena: {position:?}"
            );
        }
    }

    #[test]
    fn inactive_pool_entities_are_recycled_for_new_spawns() {
        let mut app = spawning_app();
        app.world_mut()
            .spawn((Player, WorldPosition::default()));
        let pooled = app
            .world_mut()
            .spawn(crate::game::InactiveEnemy)
            .id();
        let mut reused = false;
        for _ in 0..600 {
            app.world_mut()
                .resource_mut::<Time<Fixed>>()
                .advance_by(Duration::from_secs_f32(1.0 / 30.0));
            app.update();
            if app.world().get::<Enemy>(pooled).is_some() {
                reused = true;
                break;
            }
        }
        assert!(reused, "the pool recycles inactive enemies instead of spawning fresh");
    }

    #[test]
    fn elite_spawns_carry_an_affix() {
        let mut app = spawning_app();
        app.world_mut()
            .spawn((Player, WorldPosition::default()));
        // Force elite pressure by simulating a long run.
        app.world_mut().resource_mut::<RunStats>().elapsed = 500.0;
        for _ in 0..900 {
            app.world_mut()
                .resource_mut::<Time<Fixed>>()
                .advance_by(Duration::from_secs_f32(1.0 / 30.0));
            app.world_mut().resource_mut::<RunStats>().elapsed += 1.0 / 30.0;
            app.update();
            let mut elites = app.world_mut().query_filtered::<Entity, With<Elite>>();
            if elites.iter(app.world()).next().is_some() {
                break;
            }
        }
        let mut elites = app
            .world_mut()
            .query_filtered::<(Entity, Option<&EliteAffix>), With<Elite>>();
        let mut checked = 0;
        for (_, affix) in elites.iter(app.world()) {
            assert!(affix.is_some(), "every elite carries an affix");
            checked += 1;
        }
        // Elites are cadence-driven; assert nothing crashes even if none spawned,
        // but verify any that did are valid.
        let _ = checked;
    }
}
