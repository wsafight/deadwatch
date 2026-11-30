use std::f32::consts::TAU;

use bevy::prelude::*;
use survivors_gameplay::{
    ActorDefeated,
    skills::{SkillFeedback, SkillKind},
};

use super::{
    Boss, Collider, DamageMessage, DamageSource, Enemy, EnemySpatialIndex, Facing, Health,
    Invulnerability, Player, PlayerBuild, RunEntity, RunStats, WorldPosition, map::Arena,
    unique::UniqueState,
};

// Soul Wave tuning (Breaker signature art).
const SOUL_WAVE_MIN_COUNT: usize = 10;
const SOUL_WAVE_MAX_COUNT: usize = 22;
const SOUL_WAVE_SPEED: f32 = 470.0;
const SOUL_WAVE_LIFETIME: f32 = 0.92;
const SOUL_WAVE_RADIUS: f32 = 24.0;
const SOUL_WAVE_SPAWN_OFFSET: f32 = 18.0;
const SOUL_WAVE_HIT_COOLDOWN: f32 = 0.085;
const SOUL_WAVE_HIT_PADDING: f32 = 16.0;
// Gravity Vortex tuning (Warden signature art).
const VORTEX_LIFETIME: f32 = 2.5;
const VORTEX_PULL_SPEED: f32 = 225.0;
const VORTEX_TICK_INTERVAL: f32 = 0.28;
const VORTEX_PULL_MIN_DISTANCE: f32 = 18.0;
const VORTEX_PULL_STOP_MARGIN: f32 = 14.0;
// Rolling Meteor tuning.
const METEOR_MAX_ACTIVE: usize = 4;
const METEOR_SPEED: f32 = 235.0;
const METEOR_LIFETIME: f32 = 2.0;
const METEOR_RADIUS: f32 = 74.0;
const METEOR_TICK_DAMAGE: f32 = 32.0;
const METEOR_TICK_INTERVAL: f32 = 0.22;
const METEOR_TRAIL_INTERVAL: f32 = 0.11;
// Phantom Slash tuning (Ghost signature art).
const PHANTOM_MIN_INVULN: f32 = 0.22;
const PHANTOM_STEP_INTERVAL: f32 = 0.095;
const PHANTOM_SEEK_RADIUS: f32 = 320.0;
const PHANTOM_EXECUTE_RATIO: f32 = 0.42;
const PHANTOM_EXECUTE_BONUS: f32 = 0.25;
const PHANTOM_TELEPORT_OFFSET: f32 = 24.0;
const PHANTOM_EXECUTE_DAMAGE: f32 = 9999.0;
const PHANTOM_SLASH_DAMAGE: f32 = 58.0;

#[derive(Message, Clone, Copy, Debug)]
pub enum ArtVfxEvent {
    PhantomSlashStep { from: Vec2, to: Vec2, execute: bool },
    FrostChain { from: Vec2, to: Vec2 },
    VortexPulse { center: Vec2, radius: f32 },
    MeteorTrail { pos: Vec2 },
    SkyThunder { target: Vec2 },
    WraithBlast { pos: Vec2, radius: f32 },
    TurretZap { from: Vec2, to: Vec2 },
}

/// Active rapid-teleporting slash art on the player (Ghost signature art).
#[derive(Component)]
pub struct PhantomSlashActive {
    pub remaining: u32,
    pub timer: f32,
    pub power: f32,
    pub executed_any: bool,
}

/// Radial piercing crimson soul wave (Breaker signature art, scales with kills).
#[derive(Component)]
pub struct SoulWave {
    pub velocity: Vec2,
    pub remaining: f32,
    pub damage: f32,
    pub radius: f32,
    pub hit_cooldown: f32,
}

/// Gravitational singularity pulling non-boss enemies inward and dealing void ticks (Warden art).
#[derive(Component)]
pub struct GravityVortex {
    pub remaining: f32,
    pub radius: f32,
    pub pull_speed: f32,
    pub tick_timer: f32,
    pub tick_damage: f32,
}

/// Rolling meteor continuing across the ground after impact, crushing enemies in its path.
#[derive(Component)]
pub struct RollingMeteor {
    pub velocity: Vec2,
    pub remaining: f32,
    pub radius: f32,
    pub tick_timer: f32,
    pub tick_damage: f32,
    pub trail_timer: f32,
}

pub fn spawn_soul_waves(commands: &mut Commands, origin: Vec2, count: usize, damage: f32) {
    let waves = count.clamp(SOUL_WAVE_MIN_COUNT, SOUL_WAVE_MAX_COUNT);
    for idx in 0..waves {
        let angle = idx as f32 * (TAU / waves as f32);
        let dir = Vec2::from_angle(angle);
        commands.spawn((
            SoulWave {
                velocity: dir * SOUL_WAVE_SPEED,
                remaining: SOUL_WAVE_LIFETIME,
                damage,
                radius: SOUL_WAVE_RADIUS,
                hit_cooldown: 0.0,
            },
            RunEntity,
            WorldPosition(origin + dir * SOUL_WAVE_SPAWN_OFFSET),
        ));
    }
}

pub fn spawn_gravity_vortex(commands: &mut Commands, center: Vec2, radius: f32, tick_damage: f32) {
    commands.spawn((
        GravityVortex {
            remaining: VORTEX_LIFETIME,
            radius,
            pull_speed: VORTEX_PULL_SPEED,
            tick_timer: 0.0,
            tick_damage,
        },
        RunEntity,
        WorldPosition(center),
    ));
}

/// Converts Meteor skill impacts into rolling ground meteors that leave fiery trails.
pub fn spawn_rolling_meteors_from_skills(
    mut commands: Commands,
    stats: Res<RunStats>,
    build: Res<PlayerBuild>,
    mut feedback: MessageReader<SkillFeedback>,
    players: Query<(&WorldPosition, &Facing), With<Player>>,
    existing: Query<(), With<RollingMeteor>>,
) {
    if existing.iter().len() >= METEOR_MAX_ACTIVE {
        feedback.clear();
        return;
    }
    let level_bonus = stats.progression.level().saturating_sub(1) as f32;
    let power = build.stat("damage").max(0.5) * (1.0 + level_bonus * 0.12);
    let player_info = players.single().ok();
    // Deferred spawns skip `existing` until the next tick, so track the cap locally.
    let mut live = existing.iter().len();
    for ev in feedback.read() {
        if ev.kind != SkillKind::Meteor || !ev.to.is_finite() || live >= METEOR_MAX_ACTIVE {
            continue;
        }
        live += 1;
        let dir = player_info
            .map(|(p, f)| {
                let d = (ev.to - p.0).normalize_or_zero();
                if d.length_squared() > 0.01 {
                    d
                } else {
                    f.0.normalize_or_zero()
                }
            })
            .filter(|d| d.length_squared() > 0.01)
            .unwrap_or(Vec2::X);
        commands.spawn((
            RollingMeteor {
                velocity: dir * METEOR_SPEED,
                remaining: METEOR_LIFETIME,
                radius: METEOR_RADIUS,
                tick_timer: 0.0,
                tick_damage: METEOR_TICK_DAMAGE * power,
                trail_timer: 0.0,
            },
            RunEntity,
            WorldPosition(ev.to),
        ));
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn tick_phantom_slash(
    mut commands: Commands,
    time: Res<Time<Fixed>>,
    arena: Option<Res<Arena>>,
    spatial: Res<EnemySpatialIndex>,
    mut damage: MessageWriter<DamageMessage>,
    mut vfx: MessageWriter<ArtVfxEvent>,
    mut players: Query<
        (
            Entity,
            &mut WorldPosition,
            &mut Invulnerability,
            &mut UniqueState,
            &mut PhantomSlashActive,
        ),
        (With<Player>, Without<Enemy>),
    >,
    enemies: Query<(Entity, &WorldPosition, &Health, Option<&Boss>), (With<Enemy>, Without<Player>)>,
) {
    let dt = time.delta_secs();
    for (player_entity, mut player_pos, mut invuln, mut unique, mut slash) in &mut players {
        invuln.remaining = invuln.remaining.max(PHANTOM_MIN_INVULN);
        slash.timer -= dt;
        if slash.timer > 0.0 {
            continue;
        }
        if slash.remaining == 0 {
            if slash.executed_any && unique.dodge_charges < unique.dodge_max {
                unique.dodge_charges += 1;
            }
            commands.entity(player_entity).remove::<PhantomSlashActive>();
            continue;
        }
        slash.timer = PHANTOM_STEP_INTERVAL;
        slash.remaining -= 1;

        let origin = player_pos.0;
        let next_target = spatial
            .nearby(origin, PHANTOM_SEEK_RADIUS)
            .filter_map(|e| {
                let (ent, pos, hp, boss) = enemies.get(e).ok()?;
                if hp.current <= 0.0 {
                    return None;
                }
                let ratio = hp.current / hp.max.max(1.0);
                let dist = pos.0.distance_squared(origin);
                let score = if boss.is_none() && ratio < PHANTOM_EXECUTE_RATIO {
                    dist * PHANTOM_EXECUTE_BONUS
                } else {
                    dist
                };
                Some((ent, pos.0, ratio, boss.is_some(), score))
            })
            .min_by(|a, b| a.4.total_cmp(&b.4));

        if let Some((target, target_pos, ratio, is_boss, _)) = next_target {
            let execute = !is_boss && ratio < PHANTOM_EXECUTE_RATIO;
            if execute {
                slash.executed_any = true;
            }
            let offset = (origin - target_pos).normalize_or_zero() * PHANTOM_TELEPORT_OFFSET;
            let dest =
                target_pos + if offset.length_squared() > 0.1 { offset } else { Vec2::X * PHANTOM_TELEPORT_OFFSET };
            player_pos.0 = arena.as_ref().map_or(dest, |a| a.spawn_position(dest, 20.0));
            damage.write(DamageMessage {
                target,
                amount: if execute { PHANTOM_EXECUTE_DAMAGE } else { PHANTOM_SLASH_DAMAGE * slash.power },
                source: DamageSource::Ability,
            });
            vfx.write(ArtVfxEvent::PhantomSlashStep {
                from: origin,
                to: target_pos,
                execute,
            });
        } else {
            commands.entity(player_entity).remove::<PhantomSlashActive>();
        }
    }
}

pub fn tick_soul_waves(
    mut commands: Commands,
    time: Res<Time<Fixed>>,
    spatial: Res<EnemySpatialIndex>,
    mut damage: MessageWriter<DamageMessage>,
    enemies: Query<&Health, With<Enemy>>,
    mut waves: Query<(Entity, &mut WorldPosition, &mut SoulWave)>,
) {
    let dt = time.delta_secs();
    for (entity, mut pos, mut wave) in &mut waves {
        wave.remaining -= dt;
        if wave.remaining <= 0.0 {
            commands.entity(entity).try_despawn();
            continue;
        }
        pos.0 += wave.velocity * dt;
        wave.hit_cooldown -= dt;
        if wave.hit_cooldown <= 0.0 {
            wave.hit_cooldown = SOUL_WAVE_HIT_COOLDOWN;
            for enemy in spatial.nearby(pos.0, wave.radius + SOUL_WAVE_HIT_PADDING) {
                if enemies.get(enemy).is_ok_and(|hp| hp.current > 0.0) {
                    damage.write(DamageMessage {
                        target: enemy,
                        amount: wave.damage,
                        source: DamageSource::Ability,
                    });
                }
            }
        }
    }
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn tick_gravity_vortices(
    mut commands: Commands,
    time: Res<Time<Fixed>>,
    arena: Option<Res<Arena>>,
    spatial: Res<EnemySpatialIndex>,
    mut damage: MessageWriter<DamageMessage>,
    mut vfx: MessageWriter<ArtVfxEvent>,
    mut holes: Query<(Entity, &WorldPosition, &mut GravityVortex)>,
    mut enemies: Query<
        (Entity, &mut WorldPosition, &Collider, &Health, Option<&Boss>),
        (With<Enemy>, Without<GravityVortex>),
    >,
) {
    let dt = time.delta_secs();
    for (entity, hole_pos, mut hole) in &mut holes {
        hole.remaining -= dt;
        if hole.remaining <= 0.0 {
            commands.entity(entity).try_despawn();
            continue;
        }
        hole.tick_timer -= dt;
        let do_damage = hole.tick_timer <= 0.0;
        if do_damage {
            hole.tick_timer = VORTEX_TICK_INTERVAL;
            vfx.write(ArtVfxEvent::VortexPulse {
                center: hole_pos.0,
                radius: hole.radius,
            });
        }
        for e in spatial.nearby(hole_pos.0, hole.radius) {
            let Ok((enemy_ent, mut e_pos, col, hp, boss)) = enemies.get_mut(e) else {
                continue;
            };
            if hp.current <= 0.0 {
                continue;
            }
            if boss.is_none() {
                let to_center = hole_pos.0 - e_pos.0;
                let dist = to_center.length();
                if dist > VORTEX_PULL_MIN_DISTANCE {
                    let pull = (to_center / dist) * (hole.pull_speed * dt).min(dist - VORTEX_PULL_STOP_MARGIN);
                    let start = e_pos.0;
                    let target = start + pull;
                    e_pos.0 = arena.as_ref().map_or(target, |a| {
                        a.obstacles().slide_circle(start, target, col.radius)
                    });
                }
            }
            if do_damage {
                damage.write(DamageMessage {
                    target: enemy_ent,
                    amount: hole.tick_damage,
                    source: DamageSource::Ability,
                });
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn tick_rolling_meteors(
    mut commands: Commands,
    time: Res<Time<Fixed>>,
    spatial: Res<EnemySpatialIndex>,
    mut damage: MessageWriter<DamageMessage>,
    mut defeated: MessageWriter<ActorDefeated>,
    mut vfx: MessageWriter<ArtVfxEvent>,
    enemies: Query<&Health, With<Enemy>>,
    mut meteors: Query<(Entity, &mut WorldPosition, &mut RollingMeteor)>,
) {
    let dt = time.delta_secs();
    for (entity, mut pos, mut meteor) in &mut meteors {
        meteor.remaining -= dt;
        if meteor.remaining <= 0.0 {
            defeated.write(ActorDefeated {
                position: pos.0,
                importance: 1,
            });
            commands.entity(entity).try_despawn();
            continue;
        }
        pos.0 += meteor.velocity * dt;
        meteor.trail_timer -= dt;
        if meteor.trail_timer <= 0.0 {
            meteor.trail_timer = METEOR_TRAIL_INTERVAL;
            vfx.write(ArtVfxEvent::MeteorTrail { pos: pos.0 });
        }
        meteor.tick_timer -= dt;
        if meteor.tick_timer <= 0.0 {
            meteor.tick_timer = METEOR_TICK_INTERVAL;
            for e in spatial.nearby(pos.0, meteor.radius) {
                if enemies.get(e).is_ok_and(|hp| hp.current > 0.0) {
                    damage.write(DamageMessage {
                        target: e,
                        amount: meteor.tick_damage,
                        source: DamageSource::Ability,
                    });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{Collider, RunEntity, unique::UniqueState};
    use std::time::Duration;

    #[test]
    fn soul_waves_spread_radially_and_count_is_clamped() {
        let mut app = App::new();
        app.add_systems(Update, |mut commands: Commands| {
            spawn_soul_waves(&mut commands, Vec2::ZERO, 0, 10.0);
        });
        app.update();
        let count = app
            .world_mut()
            .query::<&SoulWave>()
            .iter(app.world())
            .count();
        assert_eq!(count, 10, "counts below the floor clamp up to 10");

        let mut app = App::new();
        app.add_systems(Update, |mut commands: Commands| {
            spawn_soul_waves(&mut commands, Vec2::ZERO, 100, 10.0);
        });
        app.update();
        let count = app
            .world_mut()
            .query::<&SoulWave>()
            .iter(app.world())
            .count();
        assert_eq!(count, 22, "counts above the cap clamp down to 22");
    }

    #[test]
    fn soul_wave_directions_cover_the_full_circle_evenly() {
        let mut app = App::new();
        app.add_systems(Update, |mut commands: Commands| {
            spawn_soul_waves(&mut commands, Vec2::ZERO, 14, 10.0);
        });
        app.update();
        let mut angles: Vec<f32> = app
            .world_mut()
            .query::<&SoulWave>()
            .iter(app.world())
            .map(|w| w.velocity.y.atan2(w.velocity.x))
            .collect();
        assert_eq!(angles.len(), 14);
        angles.sort_by(f32::total_cmp);
        let step = TAU / 14.0;
        for pair in angles.windows(2) {
            assert!(
                (pair[1] - pair[0] - step).abs() < 1e-4,
                "waves must be evenly spaced"
            );
        }
        for wave in app.world_mut().query::<&SoulWave>().iter(app.world()) {
            assert!(wave.velocity.length() > 400.0);
            assert!(wave.remaining > 0.0);
            assert!(wave.damage.is_finite() && wave.damage > 0.0);
        }
    }

    #[test]
    fn gravity_vortex_spawn_has_positive_lifetime_radius_and_pull() {
        let mut app = App::new();
        app.add_systems(Update, |mut commands: Commands| {
            spawn_gravity_vortex(&mut commands, Vec2::new(5.0, 7.0), 245.0, 24.0);
        });
        app.update();
        let (hole, pos) = app
            .world_mut()
            .query::<(&GravityVortex, &WorldPosition)>()
            .single(app.world())
            .unwrap();
        assert_eq!(hole.remaining, 2.5);
        assert_eq!(hole.radius, 245.0);
        assert!(hole.pull_speed > 0.0);
        assert!(hole.tick_damage > 0.0);
        assert_eq!(pos.0, Vec2::new(5.0, 7.0));
    }

    fn fixed_app() -> App {
        let mut app = App::new();
        app.init_resource::<Time<Fixed>>()
            .init_resource::<EnemySpatialIndex>()
            .add_message::<DamageMessage>()
            .add_message::<ArtVfxEvent>()
            .add_message::<survivors_gameplay::ActorDefeated>();
        app
    }

    #[test]
    fn soul_wave_despawns_after_lifetime_and_damages_live_enemies() {
        let mut app = fixed_app();
        app.add_systems(Update, tick_soul_waves);
        let enemy = app
            .world_mut()
            .spawn((
                crate::game::Enemy {
                    speed: 1.0,
                    contact_damage: 1.0,
                    experience: 1,
                    kind: crate::game::EnemyKind::Walker,
                },
                WorldPosition(Vec2::new(30.0, 0.0)),
                Health::new(100.0),
            ))
            .id();
        app.world_mut()
            .resource_mut::<EnemySpatialIndex>()
            .rebuild(96.0, [(enemy, Vec2::new(30.0, 0.0))].into_iter());
        let wave = app
            .world_mut()
            .spawn((
                SoulWave {
                    velocity: Vec2::ZERO,
                    remaining: 0.5,
                    damage: 15.0,
                    radius: 40.0,
                    hit_cooldown: 0.0,
                },
                RunEntity,
                WorldPosition(Vec2::ZERO),
            ))
            .id();
        app.world_mut()
            .resource_mut::<Time<Fixed>>()
            .advance_by(Duration::from_secs_f32(0.1));
        app.update();
        let hits: Vec<_> = app
            .world_mut()
            .resource_mut::<Messages<DamageMessage>>()
            .drain()
            .collect();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].target, enemy);
        assert_eq!(hits[0].amount, 15.0);
        // Burn down the rest of the lifetime; the wave must despawn itself.
        app.world_mut()
            .resource_mut::<Time<Fixed>>()
            .advance_by(Duration::from_secs_f32(0.5));
        app.update();
        app.update();
        assert!(app.world().get_entity(wave).is_err());
    }

    #[test]
    fn soul_wave_ignores_dead_enemies() {
        let mut app = fixed_app();
        app.add_systems(Update, tick_soul_waves);
        let enemy = app
            .world_mut()
            .spawn((
                crate::game::Enemy {
                    speed: 1.0,
                    contact_damage: 1.0,
                    experience: 1,
                    kind: crate::game::EnemyKind::Walker,
                },
                WorldPosition(Vec2::new(10.0, 0.0)),
                Health {
                    current: 0.0,
                    max: 100.0,
                },
            ))
            .id();
        app.world_mut()
            .resource_mut::<EnemySpatialIndex>()
            .rebuild(96.0, [(enemy, Vec2::new(10.0, 0.0))].into_iter());
        app.world_mut().spawn((
            SoulWave {
                velocity: Vec2::ZERO,
                remaining: 0.5,
                damage: 15.0,
                radius: 40.0,
                hit_cooldown: 0.0,
            },
            RunEntity,
            WorldPosition(Vec2::ZERO),
        ));
        app.world_mut()
            .resource_mut::<Time<Fixed>>()
            .advance_by(Duration::from_secs_f32(0.1));
        app.update();
        assert!(
            app.world().resource::<Messages<DamageMessage>>().is_empty(),
            "dead enemies must not take ability damage"
        );
    }

    #[test]
    fn vortex_pulls_non_boss_enemies_toward_center_and_despawns() {
        let mut app = fixed_app();
        app.add_systems(Update, tick_gravity_vortices);
        let enemy = app
            .world_mut()
            .spawn((
                crate::game::Enemy {
                    speed: 1.0,
                    contact_damage: 1.0,
                    experience: 1,
                    kind: crate::game::EnemyKind::Walker,
                },
                WorldPosition(Vec2::new(100.0, 0.0)),
                Collider { radius: 10.0 },
                Health::new(100.0),
            ))
            .id();
        app.world_mut()
            .resource_mut::<EnemySpatialIndex>()
            .rebuild(96.0, [(enemy, Vec2::new(100.0, 0.0))].into_iter());
        let vortex = app
            .world_mut()
            .spawn((
                GravityVortex {
                    remaining: 1.0,
                    radius: 245.0,
                    pull_speed: 225.0,
                    tick_timer: 0.0,
                    tick_damage: 5.0,
                },
                RunEntity,
                WorldPosition(Vec2::ZERO),
            ))
            .id();
        app.world_mut()
            .resource_mut::<Time<Fixed>>()
            .advance_by(Duration::from_secs_f32(0.1));
        app.update();
        let x = app.world().get::<WorldPosition>(enemy).unwrap().0.x;
        assert!(x < 100.0, "enemy must be pulled inward (x = {x})");
        assert!(x > 0.0, "pull must not overshoot the center");
        let hits: Vec<_> = app
            .world_mut()
            .resource_mut::<Messages<DamageMessage>>()
            .drain()
            .collect();
        assert_eq!(hits.len(), 1, "first tick applies damage immediately");
        // Expire the vortex.
        app.world_mut()
            .resource_mut::<Time<Fixed>>()
            .advance_by(Duration::from_secs_f32(1.0));
        app.update();
        app.update();
        assert!(app.world().get_entity(vortex).is_err());
    }

    #[test]
    fn rolling_meteor_feedback_spawns_at_most_four_per_world() {
        let mut app = fixed_app();
        app.init_resource::<RunStats>()
            .init_resource::<PlayerBuild>()
            .add_message::<SkillFeedback>()
            .add_systems(Update, spawn_rolling_meteors_from_skills);
        app.world_mut().spawn((
            crate::game::Player,
            WorldPosition::default(),
            Facing(Vec2::X),
        ));
        for _ in 0..8 {
            app.world_mut().write_message(SkillFeedback {
                actor: Entity::PLACEHOLDER,
                kind: SkillKind::Meteor,
                from: Vec2::ZERO,
                to: Vec2::new(10.0, 0.0),
                radius: 0.0,
            });
        }
        app.update();
        let count = app
            .world_mut()
            .query::<&RollingMeteor>()
            .iter(app.world())
            .count();
        assert_eq!(
            count, 4,
            "the cap must include meteors spawned in the same tick (got {count})"
        );
    }

    #[test]
    fn rolling_meteor_feedback_skips_non_meteor_and_non_finite() {
        let mut app = fixed_app();
        app.init_resource::<RunStats>()
            .init_resource::<PlayerBuild>()
            .add_message::<SkillFeedback>()
            .add_systems(Update, spawn_rolling_meteors_from_skills);
        app.world_mut().write_message(SkillFeedback {
            actor: Entity::PLACEHOLDER,
            kind: SkillKind::Lightning,
            from: Vec2::ZERO,
            to: Vec2::new(10.0, 0.0),
            radius: 0.0,
        });
        app.world_mut().write_message(SkillFeedback {
            actor: Entity::PLACEHOLDER,
            kind: SkillKind::Meteor,
            from: Vec2::ZERO,
            to: Vec2::new(f32::NAN, 0.0),
            radius: 0.0,
        });
        app.update();
        assert_eq!(
            app.world_mut()
                .query::<&RollingMeteor>()
                .iter(app.world())
                .count(),
            0
        );
    }

    #[test]
    fn phantom_slash_executes_low_health_enemy_and_restores_dodge() {
        let mut app = fixed_app();
        app.add_systems(Update, tick_phantom_slash);
        let player = app
            .world_mut()
            .spawn((
                crate::game::Player,
                WorldPosition::default(),
                Invulnerability { remaining: 0.0 },
                UniqueState {
                    dodge_charges: 0,
                    dodge_max: 2,
                    ..default()
                },
                PhantomSlashActive {
                    remaining: 1,
                    timer: 0.0,
                    power: 1.0,
                    executed_any: false,
                },
            ))
            .id();
        let enemy = app
            .world_mut()
            .spawn((
                crate::game::Enemy {
                    speed: 1.0,
                    contact_damage: 1.0,
                    experience: 1,
                    kind: crate::game::EnemyKind::Walker,
                },
                WorldPosition(Vec2::new(50.0, 0.0)),
                Collider { radius: 10.0 },
                Health {
                    current: 30.0,
                    max: 100.0,
                },
            ))
            .id();
        app.world_mut()
            .resource_mut::<EnemySpatialIndex>()
            .rebuild(96.0, [(enemy, Vec2::new(50.0, 0.0))].into_iter());
        app.world_mut()
            .resource_mut::<Time<Fixed>>()
            .advance_by(Duration::from_secs_f32(0.1));
        app.update();
        let hits: Vec<_> = app
            .world_mut()
            .resource_mut::<Messages<DamageMessage>>()
            .drain()
            .collect();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].target, enemy);
        assert!(
            hits[0].amount >= 9999.0,
            "sub-42% targets must be executed (got {})",
            hits[0].amount
        );
        // With only one slash remaining, the next tick consumes it and completion restores a charge.
        app.world_mut()
            .resource_mut::<Time<Fixed>>()
            .advance_by(Duration::from_secs_f32(0.2));
        app.update();
        assert!(
            app.world()
                .get::<PhantomSlashActive>(player)
                .is_none()
        );
        assert_eq!(
            app.world().get::<UniqueState>(player).unwrap().dodge_charges,
            1,
            "a successful execution restores one dodge charge"
        );
        assert_eq!(
            app.world().get::<WorldPosition>(player).unwrap().0.x,
            26.0,
            "player teleports 24px short of the target"
        );
    }
}
