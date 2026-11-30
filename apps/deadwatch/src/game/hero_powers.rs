use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use survivors_gameplay::{
    ActorDefeated,
    skills::{SkillFeedback, SkillKind},
};

use super::{
    Boss, Collider, DamageApplied, DamageMessage, DamageSource, Enemy, EnemySpatialIndex, Health,
    Invulnerability, Player, RunKit, RunRng, RunStats, WorldPosition,
    hero_summons::{
        RuneTurret, SoulWraith, spawn_rune_turret, spawn_soul_wraith, trigger_artificer_overclock,
        trigger_necromancer_detonation,
    },
    map::Arena,
    unique::UniqueState,
};

type WraithQuery<'w, 's> = Query<
    'w,
    's,
    (Entity, &'static WorldPosition),
    (With<SoulWraith>, Without<Enemy>, Without<Player>),
>;
type TurretQuery<'w, 's> = Query<
    'w,
    's,
    (Entity, &'static WorldPosition, &'static mut RuneTurret),
    (Without<Enemy>, Without<Player>),
>;

#[derive(SystemParam)]
pub struct SummonQueries<'w, 's> {
    wraiths: WraithQuery<'w, 's>,
    turrets: TurretQuery<'w, 's>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeroArchetype {
    Survivor,
    Runner,
    Medic,
    Breaker,
    Warden,
    Ghost,
    Necromancer,
    Artificer,
}

impl HeroArchetype {
    pub fn from_id(id: &str) -> Self {
        match id {
            "runner" => Self::Runner,
            "medic" => Self::Medic,
            "breaker" => Self::Breaker,
            "warden" => Self::Warden,
            "ghost" => Self::Ghost,
            "necromancer" => Self::Necromancer,
            "artificer" => Self::Artificer,
            _ => Self::Survivor,
        }
    }

    pub fn dodge_distance_mult(self) -> f32 {
        match self {
            Self::Runner => 1.45,
            Self::Ghost => 1.25,
            Self::Warden => 0.72,
            Self::Necromancer => 0.92,
            Self::Artificer => 1.05,
            _ => 1.0,
        }
    }
}

#[derive(Message, Clone, Copy, Debug)]
pub struct HeroSkillTriggered {
    pub hero: HeroArchetype,
    pub origin: Vec2,
    pub destination: Vec2,
}

#[derive(Resource, Default)]
pub struct HeroTraitClock {
    pub medic_pulse: f32,
    pub artificer_turret: f32,
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn resolve_hero_signature_skill(
    mut commands: Commands,
    arena: Option<Res<Arena>>,
    spatial: Res<EnemySpatialIndex>,
    stats: Res<RunStats>,
    build: Res<super::PlayerBuild>,
    mut triggers: MessageReader<HeroSkillTriggered>,
    mut damage: MessageWriter<DamageMessage>,
    mut feedback: MessageWriter<SkillFeedback>,
    mut defeated: MessageWriter<ActorDefeated>,
    mut art_vfx: MessageWriter<super::hero_arts::ArtVfxEvent>,
    mut players: Query<
        (Entity, &mut Health, &mut UniqueState, &mut Invulnerability),
        (With<Player>, Without<Enemy>),
    >,
    mut enemies: Query<
        (
            Entity,
            &mut WorldPosition,
            &Collider,
            &Health,
            Option<&Boss>,
            Option<&super::identity::SimId>,
        ),
        (With<Enemy>, Without<Player>),
    >,
    mut summons: SummonQueries,
) {
    let Ok((player_entity, mut player_hp, mut unique, mut invuln)) = players.single_mut() else {
        triggers.clear();
        return;
    };
    let level_bonus = stats.progression.level().saturating_sub(1) as f32;
    let power = build.stat("damage").max(0.5) * (1.0 + level_bonus * 0.14);
    let push_enemy = |pos: &mut Vec2, center: Vec2, dist: f32, radius: f32| {
        let dir = (*pos - center).normalize_or_zero();
        if dir == Vec2::ZERO {
            return;
        }
        let start = *pos;
        let target = start + dir * dist;
        *pos = arena.as_ref().map_or(target, |a| {
            a.obstacles().slide_circle(start, target, radius)
        });
    };

    for event in triggers.read() {
        unique.weapon_surge = unique.weapon_surge.max(2.6);
        match event.hero {
            HeroArchetype::Survivor => {
                // Thunder Leap: chain lightning strikes up to 5 enemies around landing
                let mut targets: Vec<(Entity, Vec2, f32, u64)> = spatial
                    .nearby(event.destination, 250.0)
                    .filter_map(|e| {
                        let (_, pos, _, hp, _, sim_id) = enemies.get(e).ok()?;
                        (hp.current > 0.0).then_some((
                            e,
                            pos.0,
                            pos.0.distance_squared(event.destination),
                            sim_id.map_or(e.to_bits(), |id| id.0),
                        ))
                    })
                    .collect();
                targets.sort_by(|a, b| a.2.total_cmp(&b.2).then(a.3.cmp(&b.3)));
                let mut prev = event.destination;
                for (entity, pos, _, _) in targets.into_iter().take(5) {
                    damage.write(DamageMessage {
                        target: entity,
                        amount: 44.0 * power,
                        source: DamageSource::Ability,
                    });
                    feedback.write(SkillFeedback {
                        actor: player_entity,
                        kind: SkillKind::Lightning,
                        from: prev,
                        to: pos,
                        radius: 0.0,
                    });
                    prev = pos;
                }
                // Sky Thunder: deterministically strike up to 4 mid-range threats around the player
                let mut sky_targets: Vec<(Entity, Vec2, f32, u64)> = enemies
                    .iter()
                    .filter_map(|(entity, pos, _, hp, _, sim_id)| {
                        let d2 = pos.0.distance_squared(event.destination);
                        (hp.current > 0.0 && d2 > 220.0 * 220.0 && d2 <= 720.0 * 720.0).then_some((
                            entity,
                            pos.0,
                            d2,
                            sim_id.map_or(entity.to_bits(), |id| id.0),
                        ))
                    })
                    .collect();
                sky_targets.sort_by(|a, b| a.2.total_cmp(&b.2).then(a.3.cmp(&b.3)));
                for (entity, pos, _, _) in sky_targets.into_iter().take(4) {
                    damage.write(DamageMessage {
                        target: entity,
                        amount: 52.0 * power,
                        source: DamageSource::Ability,
                    });
                    art_vfx.write(super::hero_arts::ArtVfxEvent::SkyThunder { target: pos });
                }
            }
            HeroArchetype::Runner => {
                // Frost Chain + Frost Blink: rapid zig-zag frost slashes + twin frost novas
                let mut chain_prev = event.origin;
                let sleight_targets: Vec<(Entity, Vec2)> = spatial
                    .nearby(event.destination, 235.0)
                    .filter_map(|e| {
                        let (ent, pos, _, hp, _, _) = enemies.get(e).ok()?;
                        (hp.current > 0.0).then_some((ent, pos.0))
                    })
                    .take(7)
                    .collect();
                for (entity, pos) in sleight_targets {
                    damage.write(DamageMessage {
                        target: entity,
                        amount: 42.0 * power,
                        source: DamageSource::Ability,
                    });
                    art_vfx.write(super::hero_arts::ArtVfxEvent::FrostChain {
                        from: chain_prev,
                        to: pos,
                    });
                    chain_prev = pos;
                }
                for center in [event.origin, event.destination] {
                    feedback.write(SkillFeedback {
                        actor: player_entity,
                        kind: SkillKind::Frost,
                        from: center,
                        to: center,
                        radius: 155.0,
                    });
                    for e in spatial.nearby(center, 155.0) {
                        let Ok((entity, mut pos, col, hp, boss, _)) = enemies.get_mut(e) else {
                            continue;
                        };
                        if hp.current <= 0.0 {
                            continue;
                        }
                        damage.write(DamageMessage {
                            target: entity,
                            amount: 34.0 * power,
                            source: DamageSource::Ability,
                        });
                        if boss.is_none() {
                            push_enemy(&mut pos.0, center, 44.0, col.radius);
                        }
                    }
                }
            }
            HeroArchetype::Medic => {
                // Holy Nova: instant +18 HP heal + holy knockback pulse
                let heal = (18.0 + level_bonus * 1.5).min(42.0);
                player_hp.current = (player_hp.current + heal).min(player_hp.max);
                feedback.write(SkillFeedback {
                    actor: player_entity,
                    kind: SkillKind::Barrier,
                    from: event.destination,
                    to: event.destination,
                    radius: 215.0,
                });
                for e in spatial.nearby(event.destination, 215.0) {
                    let Ok((entity, mut pos, col, hp, boss, _)) = enemies.get_mut(e) else {
                        continue;
                    };
                    if hp.current <= 0.0 {
                        continue;
                    }
                    damage.write(DamageMessage {
                        target: entity,
                        amount: 30.0 * power,
                        source: DamageSource::Ability,
                    });
                    if boss.is_none() {
                        push_enemy(&mut pos.0, event.destination, 72.0, col.radius);
                    }
                }
            }
            HeroArchetype::Breaker => {
                // Soul Requiem: 14-20 radial piercing crimson soul waves (scaled by kills) + blast
                let soul_waves = 14 + ((stats.kills / 25) as usize).min(6);
                super::hero_arts::spawn_soul_waves(
                    &mut commands,
                    event.origin,
                    soul_waves,
                    48.0 * power,
                );
                feedback.write(SkillFeedback {
                    actor: player_entity,
                    kind: SkillKind::Meteor,
                    from: event.origin,
                    to: event.origin,
                    radius: 210.0,
                });
                defeated.write(ActorDefeated {
                    position: event.origin,
                    importance: 2,
                });
                for e in spatial.nearby(event.origin, 210.0) {
                    let Ok((entity, mut pos, col, hp, boss, _)) = enemies.get_mut(e) else {
                        continue;
                    };
                    if hp.current <= 0.0 {
                        continue;
                    }
                    damage.write(DamageMessage {
                        target: entity,
                        amount: 54.0 * power,
                        source: DamageSource::Ability,
                    });
                    if boss.is_none() {
                        push_enemy(&mut pos.0, event.origin, 48.0, col.radius);
                    }
                }
            }
            HeroArchetype::Warden => {
                // Gravity Vortex + Earthshaker Spin: pulls enemies into a 2.5s vortex + axe spin + thorns
                super::hero_arts::spawn_gravity_vortex(
                    &mut commands,
                    event.destination,
                    245.0,
                    24.0 * power,
                );
                unique.axe_spin = unique.axe_spin.max(2.6);
                unique.reflect = unique.reflect.max(3.8);
                invuln.remaining = invuln.remaining.max(0.75);
                for e in spatial.nearby(event.destination, 200.0) {
                    let Ok((entity, _, _, hp, _, _)) = enemies.get(e) else {
                        continue;
                    };
                    if hp.current <= 0.0 {
                        continue;
                    }
                    damage.write(DamageMessage {
                        target: entity,
                        amount: 52.0 * power,
                        source: DamageSource::Ability,
                    });
                }
            }
            HeroArchetype::Ghost => {
                // Phantom Slash: 7 rapid invulnerable teleporting slashes executing <42% HP foes
                invuln.remaining = invuln.remaining.max(1.0);
                commands
                    .entity(player_entity)
                    .insert(super::hero_arts::PhantomSlashActive {
                        remaining: 7,
                        timer: 0.0,
                        power,
                        executed_any: false,
                    });
            }
            HeroArchetype::Necromancer => {
                let wraith_positions: Vec<_> =
                    summons.wraiths.iter().map(|(e, p)| (e, p.0)).collect();
                trigger_necromancer_detonation(
                    &mut commands,
                    event.destination,
                    build.rank("soul_harvest") as f32,
                    power,
                    &wraith_positions,
                    &spatial,
                    |e| enemies.get(e).is_ok_and(|(_, _, _, hp, _, _)| hp.current > 0.0),
                    &mut damage,
                    &mut defeated,
                    &mut art_vfx,
                );
            }
            HeroArchetype::Artificer => {
                let mut positions: Vec<Vec2> = Vec::new();
                for (_, tpos, mut turret) in &mut summons.turrets {
                    turret.overclock = turret.overclock.max(3.5);
                    turret.remaining = turret.remaining.max(8.0);
                    positions.push(tpos.0);
                }
                trigger_artificer_overclock(
                    &mut commands,
                    event.destination,
                    build.rank("overclock"),
                    power,
                    &mut positions,
                    &spatial,
                    |e| enemies.get(e).is_ok_and(|(_, _, _, hp, _, _)| hp.current > 0.0),
                    &mut damage,
                    &mut art_vfx,
                );
            }
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn tick_hero_passive_traits(
    mut commands: Commands,
    time: Res<Time<Fixed>>,
    kit: Res<RunKit>,
    build: Res<super::PlayerBuild>,
    spatial: Res<EnemySpatialIndex>,
    mut clock: ResMut<HeroTraitClock>,
    mut rng: ResMut<RunRng>,
    mut stats: ResMut<RunStats>,
    mut applied: MessageReader<DamageApplied>,
    mut damage: MessageWriter<DamageMessage>,
    mut defeated: MessageWriter<ActorDefeated>,
    mut players: Query<(&WorldPosition, &mut Health, &mut UniqueState), (With<Player>, Without<Enemy>)>,
    enemies: Query<(&WorldPosition, &Health), With<Enemy>>,
    summons: SummonQueries,
) {
    let hero = HeroArchetype::from_id(kit.loadout.as_ref().map_or("survivor", |id| id.as_str()));
    let Ok((player_pos, mut player_hp, mut unique)) = players.single_mut() else {
        applied.clear();
        return;
    };
    let dt = time.delta_secs();
    let power = build.stat("damage").max(0.5)
        * (1.0 + stats.progression.level().saturating_sub(1) as f32 * 0.12);

    match hero {
        HeroArchetype::Runner => {
            unique.dodge_recharge = (unique.dodge_recharge - dt * 0.45).max(0.0);
        }
        HeroArchetype::Medic => {
            clock.medic_pulse += dt;
            if clock.medic_pulse >= 5.0 {
                clock.medic_pulse = 0.0;
                if player_hp.current > 0.0 && player_hp.current < player_hp.max {
                    player_hp.current = (player_hp.current + 4.0).min(player_hp.max);
                    stats.unique_healing += 4.0;
                }
            }
        }
        HeroArchetype::Warden => {
            unique.reflect = unique.reflect.max(0.5);
        }
        HeroArchetype::Artificer => {
            let oc_rank = build.rank("overclock");
            let cap = 3 + oc_rank as usize;
            clock.artificer_turret += dt;
            if clock.artificer_turret >= 8.0 {
                clock.artificer_turret = 0.0;
                if summons.turrets.iter().len() < cap {
                    spawn_rune_turret(
                        &mut commands,
                        player_pos.0 + Vec2::new(28.0, 0.0),
                        (24.0 + oc_rank as f32 * 6.0) * power,
                    );
                }
            }
        }
        _ => {}
    }

    let mut wraith_count = summons.wraiths.iter().len();
    let wraith_cap = 5 + build.rank("soul_harvest") as usize * 2;
    let wraith_dmg = (42.0 + build.rank("soul_harvest") as f32 * 10.0) * power;
    for hit in applied.read() {
        if matches!(hit.source, DamageSource::EnemyContact) {
            continue;
        }
        if hit.fatal && hero == HeroArchetype::Survivor {
            unique.dodge_recharge = (unique.dodge_recharge - 0.35).max(0.0);
        } else if hit.fatal
            && hero == HeroArchetype::Necromancer
            && wraith_count < wraith_cap
            && rng.range_f32(0.0, 1.0) < 0.35
            && let Ok((pos, _)) = enemies.get(hit.target)
        {
            spawn_soul_wraith(&mut commands, pos.0, wraith_dmg);
            wraith_count += 1;
        } else if hit.fatal && hero == HeroArchetype::Breaker && rng.range_f32(0.0, 1.0) < 0.28 {
            if let Ok((pos, _)) = enemies.get(hit.target) {
                defeated.write(ActorDefeated {
                    position: pos.0,
                    importance: 1,
                });
                for near in spatial.nearby(pos.0, 125.0) {
                    if near != hit.target
                        && enemies.get(near).is_ok_and(|(_, hp)| hp.current > 0.0)
                    {
                        damage.write(DamageMessage {
                            target: near,
                            amount: 36.0,
                            source: DamageSource::Ability,
                        });
                    }
                }
            }
        } else if !hit.fatal
            && hero == HeroArchetype::Ghost
            && let Ok((_, hp)) = enemies.get(hit.target)
            && hp.current > 0.0
            && (hp.current / hp.max.max(1.0)) < 0.50
            && matches!(hit.source, DamageSource::Weapon { .. })
        {
            damage.write(DamageMessage {
                target: hit.target,
                amount: hit.amount * 0.30,
                source: DamageSource::Ability,
            });
        }
    }
}
