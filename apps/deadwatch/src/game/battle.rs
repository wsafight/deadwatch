use super::*;
use bevy::prelude::*;
use survivors_core::{Allegiance, Defense};
use survivors_gameplay::combat::{HitSource, HitTarget, resolve_hit};
use survivors_gameplay::skills::{Barrier, SkillFeedback, SkillKind};
mod rules;

pub const FRIEND: Allegiance = Allegiance {
    team: 1,
    hostile_to: 2,
};
pub const HOSTILE: Allegiance = Allegiance {
    team: 2,
    hostile_to: 1,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Burning,
    Chilled,
    Shocked,
    Marked,
    Fragile,
}

pub type Combatant = survivors_gameplay::combat::Combatant<Status>;

pub use survivors_gameplay::HitFeedback;

#[allow(clippy::type_complexity)]
pub fn attach_combatants(
    mut commands: Commands,
    actors: Query<
        (
            Entity,
            Option<&Player>,
            Option<&Enemy>,
            Option<&Elite>,
            Option<&Boss>,
            Option<&super::EliteAffix>,
        ),
        Or<(Added<Player>, Added<Enemy>)>,
    >,
    config: Res<GameplayConfig>,
) {
    for (entity, player, enemy, elite, boss, affix) in &actors {
        let armored = matches!(affix, Some(super::EliteAffix::Armored));
        let armor = if boss.is_some() {
            config.boss.armor
        } else if armored {
            40.0
        } else if elite.is_some() {
            25.0
        } else if enemy.is_some_and(|e| matches!(e.kind, EnemyKind::Brute)) {
            15.0
        } else {
            0.0
        };
        commands.entity(entity).insert((
            if player.is_some() { FRIEND } else { HOSTILE },
            Combatant {
                defense: Defense {
                    armor,
                    fire_resistance: 0.0,
                },
                ..default()
            },
        ));
    }
}

pub fn tick_effects(
    time: Res<Time<Fixed>>,
    mut actors: Query<(Entity, &mut Combatant, &Health)>,
    mut damage: MessageWriter<DamageMessage>,
    mut pulses: Local<Vec<survivors_core::EffectPulse<Status>>>,
) {
    for (entity, mut actor, health) in &mut actors {
        actor.effects.tick(time.delta_secs(), &mut pulses);
        if health.current <= 0.0 {
            continue;
        }
        for pulse in pulses.iter() {
            if pulse.kind == Status::Burning {
                damage.write(DamageMessage {
                    target: entity,
                    amount: 4.0 * pulse.count as f32 * pulse.stacks as f32,
                    source: DamageSource::Burning,
                });
            }
        }
    }
}

pub fn apply_status_motion(
    time: Res<Time<Fixed>>,
    mut actors: Query<(&mut Combatant, &mut Velocity)>,
) {
    for (mut actor, mut velocity) in &mut actors {
        if actor.effects.get(Status::Chilled).is_some() {
            velocity.0 *= 0.6;
        }
        velocity.0 += actor.impulse;
        actor.impulse *= (-12.0 * time.delta_secs()).exp();
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn resolve_damage(
    mut damage: MessageReader<DamageMessage>,
    mut applied: MessageWriter<DamageApplied>,
    mut feedback: MessageWriter<HitFeedback>,
    mut skill_feedback: MessageWriter<SkillFeedback>,
    mut actors: Query<(
        Entity,
        &mut Health,
        &mut Combatant,
        &Allegiance,
        &WorldPosition,
        &super::identity::SimId,
        Option<&mut Barrier>,
    )>,
    players: Query<&WorldPosition, With<Player>>,
    mut uniques: Query<&mut super::unique::UniqueState, With<Player>>,
    mut rng: ResMut<RunRng>,
    catalog: Res<WeaponCatalog>,
    build: Res<PlayerBuild>,
    arsenal: Res<Arsenal>,
    mut pending: ResMut<survivors_gameplay::skills::OnHitPending>,
    mut stats: ResMut<super::RunStats>,
    overdrive: Res<survivors_gameplay::skills::Overdrive>,
    inventory: Option<Res<survivors_gameplay::metagame::ItemInventory>>,
    mut ordered: Local<Vec<(u64, DamageMessage)>>,
) {
    let origin = players.single().map_or(Vec2::ZERO, |p| p.0);
    let elemental_loop = inventory
        .as_deref()
        .is_some_and(|inv| inv.rank("elemental_loop") > 0);
    ordered.clear();
    ordered.extend(damage.read().map(|hit| {
        (
            actors.get(hit.target).map_or(u64::MAX, |actor| actor.5.0),
            *hit,
        )
    }));
    ordered.sort_unstable_by(|(a_id, a), (b_id, b)| {
        (a_id, a.source)
            .cmp(&(b_id, b.source))
            .then(a.amount.total_cmp(&b.amount))
    });
    for (_, hit) in ordered.drain(..) {
        let Ok((entity, mut health, mut actor, allegiance, position, _, barrier)) =
            actors.get_mut(hit.target)
        else {
            continue;
        };
        let player = hit.source == DamageSource::EnemyContact;
        if health.current <= 0.0 || !(if player { HOSTILE } else { FRIEND }).can_damage(*allegiance)
        {
            continue;
        }
        let (mut impact, reaction) = rules::impact(
            &hit,
            &actor,
            position.0 - origin,
            &catalog,
            &build,
            &arsenal,
        );
        if !player {
            let ratio = if health.max > 0.0 {
                health.current / health.max
            } else {
                1.0
            };
            impact.damage.amount *= super::unique::weakness_multiplier(&build, ratio);
            if let Ok(mut unique) = uniques.single_mut() {
                let area = matches!(
                    hit.source,
                    DamageSource::Skill { .. } | DamageSource::Weapon { .. }
                ) && rules::is_area(&hit, &build, &catalog);
                if area {
                    let bonus = super::unique::gale_area_bonus(&build, &unique);
                    impact.damage.amount *= bonus;
                    if bonus > 1.0 {
                        unique.gale_ready = false;
                    }
                }
            }
        }
        if player && let Ok(mut unique) = uniques.single_mut() {
            let rank = build.rank("iron_wall");
            if rank > 0 && unique.unhurt >= 3.0 {
                let before = impact.damage.amount;
                impact.damage.amount *= 1.0 - super::unique::iron_reduction(rank);
                stats.unique_mitigated += (before - impact.damage.amount).max(0.0);
                if rank >= 3 {
                    unique.reflect = 1.2;
                }
            }
            if overdrive.bulwark > 0.0 {
                impact.damage.amount *= 0.7;
            }
            unique.unhurt = 0.0;
        }
        let barrier_before = barrier.as_ref().map_or(0.0, |b| b.current());
        let mut barrier = barrier;
        let result = resolve_hit(
            HitTarget {
                entity,
                allegiance: *allegiance,
                health: &mut health,
                combatant: &mut actor,
                barrier: if player { barrier.as_deref_mut() } else { None },
            },
            HitSource {
                owner: None,
                allegiance: if player { HOSTILE } else { FRIEND },
                tag: hit.source,
            },
            impact,
            rng.range_f32(0.0, 1.0),
        );
        let Ok(Some(outcome)) = result else {
            continue;
        };
        if player {
            pending.notify(entity);
            if build.rank("first_aid") > 0
                && let Ok(mut unique) = uniques.single_mut()
                && unique.first_aid <= 0.0
                && barrier_before > 0.0
                && barrier.as_ref().is_none_or(|b| b.current() <= 0.0)
            {
                let (heal, cooldown) = super::unique::first_aid_heal(build.rank("first_aid"));
                let healed = health.heal(heal);
                unique.first_aid = cooldown;
                stats.unique_healing += healed;
                stats.healing_received += healed;
            }
        }
        if let Some(id) = reaction {
            stats.last_reaction = id;
            stats.reaction_damage += outcome.amount * 0.2;
            if elemental_loop && let Ok(mut unique) = uniques.single_mut() {
                unique.dodge_recharge = (unique.dodge_recharge - 0.45).max(0.0);
            }
            match id {
                "MELT" => stats.melt += 1,
                "SHATTER" => stats.shatter += 1,
                "OVERLOAD" => stats.overload += 1,
                "RUPTURE" => stats.rupture += 1,
                "FRAGILE" => stats.fragile += 1,
                _ => {}
            }
        }
        if outcome.absorbed > 0.0 {
            stats.absorbed += outcome.absorbed;
            skill_feedback.write(SkillFeedback {
                actor: entity,
                kind: SkillKind::Barrier,
                from: position.0,
                to: position.0,
                radius: 32.0,
            });
        }
        let amount = outcome.amount;
        if amount <= 0.0 {
            continue;
        }
        applied.write(DamageApplied {
            target: hit.target,
            amount,
            source: hit.source,
            fatal: outcome.fatal,
        });
        feedback.write(HitFeedback {
            position: position.0,
            amount,
            critical: outcome.critical,
            player,
        });
    }
}
