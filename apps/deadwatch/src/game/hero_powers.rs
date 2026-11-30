use bevy::prelude::*;
use survivors_gameplay::{
    ActorDefeated,
    skills::{SkillFeedback, SkillKind},
};

use super::{
    Boss, Collider, DamageApplied, DamageMessage, DamageSource, Enemy, EnemySpatialIndex, Health,
    Invulnerability, Player, RunKit, RunRng, RunStats, WorldPosition, map::Arena,
    unique::UniqueState,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeroArchetype {
    Survivor,
    Runner,
    Medic,
    Breaker,
    Warden,
    Ghost,
}

impl HeroArchetype {
    pub fn from_id(id: &str) -> Self {
        match id {
            "runner" => Self::Runner,
            "medic" => Self::Medic,
            "breaker" => Self::Breaker,
            "warden" => Self::Warden,
            "ghost" => Self::Ghost,
            _ => Self::Survivor,
        }
    }

    pub fn dodge_distance_mult(self) -> f32 {
        match self {
            Self::Runner => 1.45,
            Self::Ghost => 1.25,
            Self::Warden => 0.72,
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
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn resolve_hero_signature_skill(
    arena: Option<Res<Arena>>,
    spatial: Res<EnemySpatialIndex>,
    stats: Res<RunStats>,
    build: Res<super::PlayerBuild>,
    mut triggers: MessageReader<HeroSkillTriggered>,
    mut damage: MessageWriter<DamageMessage>,
    mut feedback: MessageWriter<SkillFeedback>,
    mut defeated: MessageWriter<ActorDefeated>,
    mut players: Query<
        (Entity, &mut Health, &mut UniqueState, &mut Invulnerability),
        (With<Player>, Without<Enemy>),
    >,
    mut enemies: Query<
        (Entity, &mut WorldPosition, &Collider, &Health, Option<&Boss>),
        (With<Enemy>, Without<Player>),
    >,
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
        match event.hero {
            HeroArchetype::Survivor => {
                // Thunder Leap: chain lightning strikes up to 5 enemies around landing
                let mut targets: Vec<(Entity, Vec2, f32)> = spatial
                    .nearby(event.destination, 250.0)
                    .filter_map(|e| {
                        let (_, pos, _, hp, _) = enemies.get(e).ok()?;
                        (hp.current > 0.0).then_some((e, pos.0, pos.0.distance_squared(event.destination)))
                    })
                    .collect();
                targets.sort_by(|a, b| a.2.total_cmp(&b.2));
                let mut prev = event.destination;
                for (entity, pos, _) in targets.into_iter().take(5) {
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
            }
            HeroArchetype::Runner => {
                // Frost Blink: twin ice shockwaves at both origin and destination
                for center in [event.origin, event.destination] {
                    feedback.write(SkillFeedback {
                        actor: player_entity,
                        kind: SkillKind::Frost,
                        from: center,
                        to: center,
                        radius: 155.0,
                    });
                    for e in spatial.nearby(center, 155.0) {
                        let Ok((entity, mut pos, col, hp, boss)) = enemies.get_mut(e) else {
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
                    let Ok((entity, mut pos, col, hp, boss)) = enemies.get_mut(e) else {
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
                // Scorched Nova: massive fire blast left at origin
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
                    let Ok((entity, mut pos, col, hp, boss)) = enemies.get_mut(e) else {
                        continue;
                    };
                    if hp.current <= 0.0 {
                        continue;
                    }
                    damage.write(DamageMessage {
                        target: entity,
                        amount: 68.0 * power,
                        source: DamageSource::Ability,
                    });
                    if boss.is_none() {
                        push_enemy(&mut pos.0, event.origin, 54.0, col.radius);
                    }
                }
            }
            HeroArchetype::Warden => {
                // Earthshaker Spin: heavy ground slam + 2.4s axe spin + 3.5s thorns + 0.65s invuln
                unique.axe_spin = unique.axe_spin.max(2.4);
                unique.reflect = unique.reflect.max(3.5);
                invuln.remaining = invuln.remaining.max(0.65);
                for e in spatial.nearby(event.destination, 195.0) {
                    let Ok((entity, mut pos, col, hp, boss)) = enemies.get_mut(e) else {
                        continue;
                    };
                    if hp.current <= 0.0 {
                        continue;
                    }
                    damage.write(DamageMessage {
                        target: entity,
                        amount: 58.0 * power,
                        source: DamageSource::Ability,
                    });
                    if boss.is_none() {
                        push_enemy(&mut pos.0, event.destination, 66.0, col.radius);
                    }
                }
            }
            HeroArchetype::Ghost => {
                // Shadow Reap: 1.25s stealth invuln + executes <45% HP enemies & refunds charge
                invuln.remaining = invuln.remaining.max(1.25);
                let mut executed = false;
                for e in spatial.nearby(event.destination, 225.0) {
                    let Ok((entity, _, _, hp, boss)) = enemies.get(e) else {
                        continue;
                    };
                    if hp.current <= 0.0 {
                        continue;
                    }
                    let low_hp = boss.is_none() && (hp.current / hp.max.max(1.0)) < 0.45;
                    if low_hp {
                        executed = true;
                    }
                    damage.write(DamageMessage {
                        target: entity,
                        amount: if low_hp { 9999.0 } else { 46.0 * power },
                        source: DamageSource::Ability,
                    });
                }
                if executed && unique.dodge_charges < unique.dodge_max {
                    unique.dodge_charges += 1;
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn tick_hero_passive_traits(
    time: Res<Time<Fixed>>,
    kit: Res<RunKit>,
    spatial: Res<EnemySpatialIndex>,
    mut clock: ResMut<HeroTraitClock>,
    mut rng: ResMut<RunRng>,
    mut stats: ResMut<RunStats>,
    mut applied: MessageReader<DamageApplied>,
    mut damage: MessageWriter<DamageMessage>,
    mut defeated: MessageWriter<ActorDefeated>,
    mut players: Query<(&mut Health, &mut UniqueState), (With<Player>, Without<Enemy>)>,
    enemies: Query<(&WorldPosition, &Health), With<Enemy>>,
) {
    let hero = HeroArchetype::from_id(kit.loadout.as_ref().map_or("survivor", |id| id.as_str()));
    let Ok((mut player_hp, mut unique)) = players.single_mut() else {
        applied.clear();
        return;
    };
    let dt = time.delta_secs();

    match hero {
        HeroArchetype::Runner => {
            // Permanent faster skill cooldown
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
            // Permanent baseline thorns aura
            unique.reflect = unique.reflect.max(0.5);
        }
        _ => {}
    }

    for hit in applied.read() {
        if matches!(hit.source, DamageSource::EnemyContact) {
            continue;
        }
        if hit.fatal && hero == HeroArchetype::Survivor {
            unique.dodge_recharge = (unique.dodge_recharge - 0.35).max(0.0);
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
