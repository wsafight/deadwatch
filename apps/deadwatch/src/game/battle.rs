use super::*;
use bevy::prelude::*;
use survivors_core::{
    Allegiance, DamageKind, DamagePacket, Defense, EffectSpec, Effects, StackPolicy,
};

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
}

#[derive(Component, Default)]
pub struct Combatant {
    pub defense: Defense,
    pub effects: Effects<Status>,
    pub impulse: Vec2,
}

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
        ),
        Or<(Added<Player>, Added<Enemy>)>,
    >,
) {
    for (entity, player, enemy, elite, boss) in &actors {
        let armor = if boss.is_some() {
            45.0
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
    mut actors: Query<(
        &mut Health,
        &mut Combatant,
        &Allegiance,
        &WorldPosition,
        &super::identity::SimId,
    )>,
    players: Query<&WorldPosition, With<Player>>,
    mut rng: ResMut<RunRng>,
    catalog: Res<WeaponCatalog>,
    build: Res<PlayerBuild>,
    arsenal: Res<Arsenal>,
    mut ordered: Local<Vec<(u64, DamageMessage)>>,
) {
    let origin = players.single().map_or(Vec2::ZERO, |p| p.0);
    ordered.clear();
    ordered.extend(damage.read().map(|hit| {
        (
            actors.get(hit.target).map_or(u64::MAX, |actor| actor.4.0),
            *hit,
        )
    }));
    ordered.sort_unstable_by(|(a_id, a), (b_id, b)| {
        (a_id, a.source)
            .cmp(&(b_id, b.source))
            .then(a.amount.total_cmp(&b.amount))
    });
    for (_, hit) in ordered.drain(..) {
        let Ok((mut health, mut actor, allegiance, position, _)) = actors.get_mut(hit.target)
        else {
            continue;
        };
        let player = hit.source == DamageSource::EnemyContact;
        if health.current <= 0.0 || !(if player { HOSTILE } else { FRIEND }).can_damage(*allegiance)
        {
            continue;
        }
        let weapon = if let DamageSource::Weapon { index, .. } = hit.source {
            catalog.weapons.get(index)
        } else {
            None
        };
        let fire = hit.source == DamageSource::Burning || weapon.is_some_and(|w| w.id == "nova");
        let outcome = DamagePacket {
            amount: hit.amount
                * if fire
                    && actor.effects.get(Status::Chilled).is_some()
                    && super::evolution::elemental_synergy(&arsenal, &catalog)
                {
                    1.25
                } else {
                    1.0
                },
            kind: if fire {
                DamageKind::Fire
            } else {
                DamageKind::Physical
            },
            critical_chance: if player || hit.source == DamageSource::Burning {
                0.0
            } else {
                0.1 + (build.rank("power") as f32 * 0.01).min(0.3)
            },
            critical_multiplier: 1.75,
        }
        .resolve(actor.defense, rng.range_f32(0.0, 1.0));
        let amount = health.damage(outcome.amount);
        if amount <= 0.0 {
            continue;
        }
        if let Some(weapon) = weapon {
            let status = match weapon.id.as_str() {
                "nova" => Some(Status::Burning),
                "blades" => Some(Status::Chilled),
                _ => None,
            };
            if let Some(kind) = status {
                actor
                    .effects
                    .apply(EffectSpec {
                        kind,
                        duration: 2.0,
                        period: (kind == Status::Burning).then_some(0.5),
                        maximum_stacks: 3,
                        policy: if kind == Status::Burning {
                            StackPolicy::Stack
                        } else {
                            StackPolicy::Refresh
                        },
                    })
                    .unwrap();
            }
        }
        if !player && hit.source != DamageSource::Burning {
            actor.impulse = ((position.0 - origin).normalize_or_zero() * 110.0 + actor.impulse)
                .clamp_length_max(220.0);
        }
        applied.write(DamageApplied {
            target: hit.target,
            amount,
            source: hit.source,
            fatal: health.current <= 0.0,
        });
        feedback.write(HitFeedback {
            position: position.0,
            amount,
            critical: outcome.critical,
            player,
        });
    }
}
