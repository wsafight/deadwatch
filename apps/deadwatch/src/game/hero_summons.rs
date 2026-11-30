use bevy::prelude::*;
use std::f32::consts::TAU;
use survivors_gameplay::{
    ActorDefeated,
    summons::{AutoTurret, HomingMinion, MinionStep, TurretStep},
};

use super::{
    DamageMessage, DamageSource, Enemy, EnemySpatialIndex, Health, RunEntity, WorldPosition,
    hero_arts::ArtVfxEvent, identity::SimId,
};

pub type SoulWraith = HomingMinion;
pub type RuneTurret = AutoTurret;

pub fn spawn_soul_wraith(commands: &mut Commands, origin: Vec2, damage: f32) {
    commands.spawn((
        SoulWraith {
            remaining: 8.5,
            speed: 225.0,
            seek_radius: 440.0,
            contact_radius: 28.0,
            blast_radius: 108.0,
            blast_damage: damage,
        },
        RunEntity,
        WorldPosition(origin),
    ));
}

pub fn spawn_rune_turret(commands: &mut Commands, origin: Vec2, damage: f32) {
    commands.spawn((
        RuneTurret {
            remaining: 18.0,
            fire_timer: 0.25,
            fire_interval: 0.58,
            overclock: 0.0,
            range: 360.0,
            damage,
        },
        RunEntity,
        WorldPosition(origin),
    ));
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn tick_soul_wraiths(
    mut commands: Commands,
    time: Res<Time<Fixed>>,
    spatial: Res<EnemySpatialIndex>,
    mut damage: MessageWriter<DamageMessage>,
    mut defeated: MessageWriter<ActorDefeated>,
    mut vfx: MessageWriter<ArtVfxEvent>,
    enemies: Query<(Entity, &WorldPosition, &Health, Option<&SimId>), (With<Enemy>, Without<SoulWraith>)>,
    mut wraiths: Query<(Entity, &mut WorldPosition, &mut SoulWraith)>,
) {
    let dt = time.delta_secs();
    for (entity, mut pos, mut wraith) in &mut wraiths {
        let nearest = spatial
            .nearby(pos.0, wraith.seek_radius)
            .filter_map(|e| {
                let (_, epos, hp, id) = enemies.get(e).ok()?;
                (hp.current > 0.0).then_some((
                    epos.0,
                    epos.0.distance_squared(pos.0),
                    id.map_or(e.to_bits(), |s| s.0),
                ))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1).then(a.2.cmp(&b.2)))
            .map(|(p, _, _)| p);

        match wraith.step(pos.0, nearest, dt) {
            MinionStep::Move(delta) => pos.0 += delta,
            MinionStep::Detonate => detonate_wraith(
                &mut commands,
                entity,
                pos.0,
                wraith.blast_radius,
                wraith.blast_damage,
                &spatial,
                &enemies,
                &mut damage,
                &mut defeated,
                &mut vfx,
            ),
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn detonate_wraith(
    commands: &mut Commands,
    entity: Entity,
    origin: Vec2,
    radius: f32,
    blast_damage: f32,
    spatial: &EnemySpatialIndex,
    enemies: &Query<(Entity, &WorldPosition, &Health, Option<&SimId>), (With<Enemy>, Without<SoulWraith>)>,
    damage: &mut MessageWriter<DamageMessage>,
    defeated: &mut MessageWriter<ActorDefeated>,
    vfx: &mut MessageWriter<ArtVfxEvent>,
) {
    commands.entity(entity).try_despawn();
    vfx.write(ArtVfxEvent::WraithBlast { pos: origin, radius });
    defeated.write(ActorDefeated {
        position: origin,
        importance: 1,
    });
    for e in spatial.nearby(origin, radius) {
        if enemies.get(e).is_ok_and(|(_, _, hp, _)| hp.current > 0.0) {
            damage.write(DamageMessage {
                target: e,
                amount: blast_damage,
                source: DamageSource::Ability,
            });
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn tick_rune_turrets(
    mut commands: Commands,
    time: Res<Time<Fixed>>,
    spatial: Res<EnemySpatialIndex>,
    mut damage: MessageWriter<DamageMessage>,
    mut vfx: MessageWriter<ArtVfxEvent>,
    enemies: Query<(Entity, &WorldPosition, &Health, Option<&SimId>), (With<Enemy>, Without<RuneTurret>)>,
    mut turrets: Query<(Entity, &WorldPosition, &mut RuneTurret)>,
) {
    let dt = time.delta_secs();
    for (entity, pos, mut turret) in &mut turrets {
        let TurretStep::ReadyToFire { damage: dmg } = turret.step(dt) else {
            if turret.remaining <= 0.0 {
                commands.entity(entity).try_despawn();
            }
            continue;
        };
        let target = spatial
            .nearby(pos.0, turret.range)
            .filter_map(|e| {
                let (ent, epos, hp, id) = enemies.get(e).ok()?;
                (hp.current > 0.0).then_some((
                    ent,
                    epos.0,
                    epos.0.distance_squared(pos.0),
                    id.map_or(ent.to_bits(), |s| s.0),
                ))
            })
            .min_by(|a, b| a.2.total_cmp(&b.2).then(a.3.cmp(&b.3)));
        let Some((target_ent, target_pos, _, _)) = target else {
            turret.retry_soon();
            continue;
        };
        turret.consume_shot();
        damage.write(DamageMessage {
            target: target_ent,
            amount: dmg,
            source: DamageSource::Ability,
        });
        vfx.write(ArtVfxEvent::TurretZap {
            from: pos.0,
            to: target_pos,
        });
    }
}

#[allow(clippy::too_many_arguments)]
pub fn trigger_necromancer_detonation(
    commands: &mut Commands,
    destination: Vec2,
    harvest_rank: f32,
    power: f32,
    wraith_positions: &[(Entity, Vec2)],
    spatial: &EnemySpatialIndex,
    is_alive: impl Fn(Entity) -> bool,
    damage: &mut MessageWriter<DamageMessage>,
    defeated: &mut MessageWriter<ActorDefeated>,
    art_vfx: &mut MessageWriter<ArtVfxEvent>,
) {
    let blast_dmg = (58.0 + harvest_rank * 14.0) * power;
    for &(wraith_ent, wpos) in wraith_positions {
        commands.entity(wraith_ent).try_despawn();
        art_vfx.write(ArtVfxEvent::WraithBlast {
            pos: wpos,
            radius: 155.0,
        });
        defeated.write(ActorDefeated {
            position: wpos,
            importance: 1,
        });
        for e in spatial.nearby(wpos, 155.0) {
            if is_alive(e) {
                damage.write(DamageMessage {
                    target: e,
                    amount: blast_dmg,
                    source: DamageSource::Ability,
                });
            }
        }
    }
    for idx in 0..3 {
        let angle = idx as f32 * (TAU / 3.0);
        let pos = destination + Vec2::from_angle(angle) * 44.0;
        spawn_soul_wraith(commands, pos, (44.0 + harvest_rank * 10.0) * power);
    }
}

#[allow(clippy::too_many_arguments)]
pub fn trigger_artificer_overclock(
    commands: &mut Commands,
    destination: Vec2,
    oc_rank: u32,
    power: f32,
    positions: &mut Vec<Vec2>,
    spatial: &EnemySpatialIndex,
    is_alive: impl Fn(Entity) -> bool,
    damage: &mut MessageWriter<DamageMessage>,
    art_vfx: &mut MessageWriter<ArtVfxEvent>,
) {
    let cap = 3 + oc_rank as usize;
    if positions.len() < cap {
        spawn_rune_turret(
            commands,
            destination,
            (26.0 + oc_rank as f32 * 6.0) * power,
        );
        positions.push(destination);
    }
    for pair in positions.windows(2) {
        art_vfx.write(ArtVfxEvent::TurretZap {
            from: pair[0],
            to: pair[1],
        });
        let mid = pair[0].lerp(pair[1], 0.5);
        let half = pair[0].distance(pair[1]) * 0.5 + 32.0;
        for e in spatial.nearby(mid, half.min(280.0)) {
            if is_alive(e) {
                damage.write(DamageMessage {
                    target: e,
                    amount: 46.0 * power,
                    source: DamageSource::Ability,
                });
            }
        }
    }
}
