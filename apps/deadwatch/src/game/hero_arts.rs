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
    let waves = count.clamp(10, 22);
    for idx in 0..waves {
        let angle = idx as f32 * (TAU / waves as f32);
        let dir = Vec2::from_angle(angle);
        commands.spawn((
            SoulWave {
                velocity: dir * 470.0,
                remaining: 0.92,
                damage,
                radius: 24.0,
                hit_cooldown: 0.0,
            },
            RunEntity,
            WorldPosition(origin + dir * 18.0),
        ));
    }
}

pub fn spawn_gravity_vortex(commands: &mut Commands, center: Vec2, radius: f32, tick_damage: f32) {
    commands.spawn((
        GravityVortex {
            remaining: 2.5,
            radius,
            pull_speed: 225.0,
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
    if existing.iter().len() >= 4 {
        feedback.clear();
        return;
    }
    let level_bonus = stats.progression.level().saturating_sub(1) as f32;
    let power = build.stat("damage").max(0.5) * (1.0 + level_bonus * 0.12);
    let player_info = players.single().ok();
    for ev in feedback.read() {
        if ev.kind != SkillKind::Meteor || !ev.to.is_finite() {
            continue;
        }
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
                velocity: dir * 235.0,
                remaining: 2.0,
                radius: 74.0,
                tick_timer: 0.0,
                tick_damage: 32.0 * power,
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
        invuln.remaining = invuln.remaining.max(0.22);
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
        slash.timer = 0.095;
        slash.remaining -= 1;

        let origin = player_pos.0;
        let next_target = spatial
            .nearby(origin, 320.0)
            .filter_map(|e| {
                let (ent, pos, hp, boss) = enemies.get(e).ok()?;
                if hp.current <= 0.0 {
                    return None;
                }
                let ratio = hp.current / hp.max.max(1.0);
                let dist = pos.0.distance_squared(origin);
                let score = if boss.is_none() && ratio < 0.42 {
                    dist * 0.25
                } else {
                    dist
                };
                Some((ent, pos.0, ratio, boss.is_some(), score))
            })
            .min_by(|a, b| a.4.total_cmp(&b.4));

        if let Some((target, target_pos, ratio, is_boss, _)) = next_target {
            let execute = !is_boss && ratio < 0.42;
            if execute {
                slash.executed_any = true;
            }
            let offset = (origin - target_pos).normalize_or_zero() * 24.0;
            let dest =
                target_pos + if offset.length_squared() > 0.1 { offset } else { Vec2::X * 24.0 };
            player_pos.0 = arena.as_ref().map_or(dest, |a| a.spawn_position(dest, 20.0));
            damage.write(DamageMessage {
                target,
                amount: if execute { 9999.0 } else { 58.0 * slash.power },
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
            wave.hit_cooldown = 0.085;
            for enemy in spatial.nearby(pos.0, wave.radius + 16.0) {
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
            hole.tick_timer = 0.28;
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
                if dist > 18.0 {
                    let pull = (to_center / dist) * (hole.pull_speed * dt).min(dist - 14.0);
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
            meteor.trail_timer = 0.11;
            vfx.write(ArtVfxEvent::MeteorTrail { pos: pos.0 });
        }
        meteor.tick_timer -= dt;
        if meteor.tick_timer <= 0.0 {
            meteor.tick_timer = 0.22;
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
