use std::f32::consts::TAU;

use bevy::prelude::*;
use survivors_gameplay::{
    ActorDefeated,
    skills::{SkillFeedback, SkillKind},
};

use super::{
    Collider, DamageMessage, DamageSource, Enemy, EnemySpatialIndex, ExperienceGem, GameplayConfig,
    GoldPickup, HealingPickup, Health, OrbitingWeapon, PickupAge, Player, Projectile, RunEntity,
    RunRng, RunStats, WaveDirector, WavePhase, WorldPosition, map::Arena, profile::Language,
};

#[derive(Component, Clone, Copy)]
pub struct BreakableProp {
    pub health: f32,
    pub explosive: bool,
}

#[derive(Component, Clone, Copy)]
pub struct MagnetOrb;

#[derive(Resource, Default)]
pub struct MagnetSurge {
    pub remaining: f32,
}

#[derive(Resource, Default)]
pub struct PropSpawnTimer(pub f32);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WaveEventKind {
    BloodRush,
    TreasureCache,
    CursedSurge,
    Encirclement,
    AmbushPack,
}

impl WaveEventKind {
    pub fn banner(self, language: Language) -> &'static str {
        match (self, language) {
            (Self::BloodRush, Language::Chinese) => "【血月狂潮】猎杀加速 · 连击赏金翻倍！",
            (Self::BloodRush, Language::English) => "BLOOD RUSH — Hunt intensifies · Double streak bounty!",
            (Self::TreasureCache, Language::Chinese) => "【秘宝降临】周围出现可击碎地牢木桶与吸铁石！",
            (Self::TreasureCache, Language::English) => "TREASURE CACHE — Breakable barrels & Magnet Orb spawned nearby!",
            (Self::CursedSurge, Language::Chinese) => "【灵魂虹吸】全场经验引力增幅 · 收割时刻！",
            (Self::CursedSurge, Language::English) => "SOUL SIPHON — Arena-wide XP magnet surge!",
            (Self::Encirclement, Language::Chinese) => "【围城死环】亡灵合围，撕开缺口突围！",
            (Self::Encirclement, Language::English) => "ENCIRCLEMENT RING — Break through the closing horde!",
            (Self::AmbushPack, Language::Chinese) => "【猎手伏击】疾风猎手群与稀有秘宝使者现身！",
            (Self::AmbushPack, Language::English) => "HUNTER AMBUSH — Pack & Rare Treasure Carrier spotted!",
        }
    }
}

#[derive(Resource, Default)]
pub struct WaveEventState {
    pub last_wave: u32,
    pub active: Option<WaveEventKind>,
    pub banner_timer: f32,
}

pub fn reset_props_and_events(
    mut surge: ResMut<MagnetSurge>,
    mut timer: ResMut<PropSpawnTimer>,
    mut events: ResMut<WaveEventState>,
) {
    surge.remaining = 0.0;
    timer.0 = 4.0;
    *events = WaveEventState::default();
}

pub fn spawn_breakable_barrels(
    mut commands: Commands,
    time: Res<Time<Fixed>>,
    mut timer: ResMut<PropSpawnTimer>,
    mut rng: ResMut<RunRng>,
    arena: Option<Res<Arena>>,
    players: Query<&WorldPosition, With<Player>>,
    props: Query<(), With<BreakableProp>>,
) {
    timer.0 -= time.delta_secs();
    if timer.0 > 0.0 {
        return;
    }
    timer.0 = 8.5;
    if props.iter().len() >= 6 {
        return;
    }
    let Ok(player_pos) = players.single() else {
        return;
    };
    let angle = rng.range_f32(0.0, TAU);
    let distance = rng.range_f32(230.0, 480.0);
    let raw = player_pos.0 + Vec2::from_angle(angle) * distance;
    let pos = arena.as_ref().map_or(raw, |arena| {
        arena.obstacles().slide_circle(player_pos.0, raw, 22.0)
    });
    let explosive = rng.range_f32(0.0, 1.0) < 0.36;
    commands.spawn((
        BreakableProp {
            health: if explosive { 14.0 } else { 18.0 },
            explosive,
        },
        Collider { radius: 18.0 },
        RunEntity,
        WorldPosition(pos),
    ));
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn resolve_prop_hits(
    mut commands: Commands,
    mut rng: ResMut<RunRng>,
    stats: Res<RunStats>,
    spatial: Res<EnemySpatialIndex>,
    mut damage: MessageWriter<DamageMessage>,
    mut feedback: MessageWriter<SkillFeedback>,
    mut defeated: MessageWriter<ActorDefeated>,
    players: Query<Entity, With<Player>>,
    enemies: Query<&Health, With<Enemy>>,
    projectiles: Query<(&WorldPosition, &Collider, &Projectile), Without<BreakableProp>>,
    orbitals: Query<(&WorldPosition, &Collider, &OrbitingWeapon), Without<BreakableProp>>,
    mut props: Query<(Entity, &WorldPosition, &Collider, &mut BreakableProp)>,
) {
    let player_entity = players.single().ok();
    let blast_damage = 85.0 * (1.0 + stats.progression.level().saturating_sub(1) as f32 * 0.12);
    for (entity, pos, collider, mut prop) in &mut props {
        if prop.health <= 0.0 {
            continue;
        }
        for (p_pos, p_col, proj) in &projectiles {
            let reach = collider.radius + p_col.radius;
            if pos.0.distance_squared(p_pos.0) <= reach * reach {
                prop.health -= proj.damage;
                if prop.health <= 0.0 {
                    break;
                }
            }
        }
        if prop.health > 0.0 {
            for (o_pos, o_col, orb) in &orbitals {
                let reach = collider.radius + o_col.radius;
                if pos.0.distance_squared(o_pos.0) <= reach * reach {
                    prop.health -= orb.damage;
                    if prop.health <= 0.0 {
                        break;
                    }
                }
            }
        }
        if prop.health <= 0.0 {
            let drop_pos = pos.0;
            let explosive = prop.explosive;
            commands.entity(entity).try_despawn();
            defeated.write(ActorDefeated {
                position: drop_pos,
                importance: if explosive { 2 } else { 1 },
            });
            if explosive {
                if let Some(actor) = player_entity {
                    feedback.write(SkillFeedback {
                        actor,
                        kind: SkillKind::Meteor,
                        from: drop_pos,
                        to: drop_pos,
                        radius: 195.0,
                    });
                }
                for enemy in spatial.nearby(drop_pos, 195.0) {
                    if enemies.get(enemy).is_ok_and(|hp| hp.current > 0.0) {
                        damage.write(DamageMessage {
                            target: enemy,
                            amount: blast_damage,
                            source: DamageSource::Ability,
                        });
                    }
                }
            }
            let roll = rng.range_f32(0.0, 1.0);
            if roll < 0.24 {
                commands.spawn((MagnetOrb, RunEntity, WorldPosition(drop_pos)));
            } else if roll < 0.58 {
                commands.spawn((
                    HealingPickup { amount: 24.0 },
                    PickupAge::default(),
                    RunEntity,
                    WorldPosition(drop_pos),
                ));
            } else {
                for idx in 0..3 {
                    let offset = Vec2::from_angle(idx as f32 * (TAU / 3.0)) * 18.0;
                    commands.spawn((
                        GoldPickup { value: 6 },
                        PickupAge::default(),
                        RunEntity,
                        WorldPosition(drop_pos + offset),
                    ));
                }
            }
        }
    }
}

pub fn collect_magnet_orbs(
    mut commands: Commands,
    config: Res<GameplayConfig>,
    mut surge: ResMut<MagnetSurge>,
    mut defeated: MessageWriter<ActorDefeated>,
    players: Query<&WorldPosition, With<Player>>,
    orbs: Query<(Entity, &WorldPosition), With<MagnetOrb>>,
) {
    let Ok(player_pos) = players.single() else {
        return;
    };
    let reach = config.pickup.collect_radius + 16.0;
    for (entity, orb_pos) in &orbs {
        if player_pos.0.distance_squared(orb_pos.0) <= reach * reach {
            commands.entity(entity).try_despawn();
            surge.remaining = 2.8;
            defeated.write(ActorDefeated {
                position: orb_pos.0,
                importance: 1,
            });
        }
    }
}

#[allow(clippy::type_complexity)]
pub fn apply_magnet_surge(
    time: Res<Time<Fixed>>,
    mut surge: ResMut<MagnetSurge>,
    players: Query<&WorldPosition, With<Player>>,
    mut pickups: Query<
        &mut WorldPosition,
        (Or<(With<ExperienceGem>, With<GoldPickup>)>, Without<Player>),
    >,
) {
    if surge.remaining <= 0.0 {
        return;
    }
    let dt = time.delta_secs();
    surge.remaining = (surge.remaining - dt).max(0.0);
    let Ok(player_pos) = players.single() else {
        return;
    };
    let step = 1040.0 * dt;
    for mut pos in &mut pickups {
        let delta = player_pos.0 - pos.0;
        let dist = delta.length();
        if dist > 4.0 {
            pos.0 += delta / dist * step.min(dist);
        }
    }
}

pub fn tick_wave_events(
    mut commands: Commands,
    time: Res<Time<Fixed>>,
    director: Res<WaveDirector>,
    arena: Option<Res<Arena>>,
    mut surge: ResMut<MagnetSurge>,
    mut events: ResMut<WaveEventState>,
    players: Query<&WorldPosition, With<Player>>,
) {
    if events.banner_timer > 0.0 {
        events.banner_timer = (events.banner_timer - time.delta_secs()).max(0.0);
    }
    let snap = director.snapshot();
    if snap.phase != WavePhase::Active || snap.wave < 2 || snap.wave == events.last_wave {
        return;
    }
    events.last_wave = snap.wave;
    let kind = match snap.wave % 3 {
        2 => WaveEventKind::BloodRush,
        0 => WaveEventKind::TreasureCache,
        _ => WaveEventKind::CursedSurge,
    };
    events.active = Some(kind);
    events.banner_timer = 4.5;

    let Ok(player_pos) = players.single() else {
        return;
    };
    match kind {
        WaveEventKind::TreasureCache => {
            for idx in 0..4 {
                let angle = idx as f32 * (TAU / 4.0) + 0.4;
                let raw = player_pos.0 + Vec2::from_angle(angle) * 210.0;
                let pos = arena.as_ref().map_or(raw, |arena| {
                    arena.obstacles().slide_circle(player_pos.0, raw, 22.0)
                });
                commands.spawn((
                    BreakableProp {
                        health: 18.0,
                        explosive: idx % 2 == 1,
                    },
                    Collider { radius: 18.0 },
                    RunEntity,
                    WorldPosition(pos),
                ));
            }
            let orb_raw = player_pos.0 + Vec2::new(0.0, 150.0);
            let orb_pos = arena.as_ref().map_or(orb_raw, |arena| {
                arena.obstacles().slide_circle(player_pos.0, orb_raw, 18.0)
            });
            commands.spawn((MagnetOrb, RunEntity, WorldPosition(orb_pos)));
        }
        WaveEventKind::CursedSurge => {
            surge.remaining = 3.0;
        }
        WaveEventKind::BloodRush | WaveEventKind::Encirclement | WaveEventKind::AmbushPack => {}
    }
}
