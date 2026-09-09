use super::*;
use survivors_core::{DamageKind, DamagePacket, EffectSpec, StackPolicy};
use survivors_gameplay::combat::CombatImpact;
use survivors_gameplay::skills::SkillStatus;

pub(super) fn impact(
    hit: &DamageMessage,
    actor: &Combatant,
    direction: Vec2,
    catalog: &WeaponCatalog,
    build: &PlayerBuild,
    arsenal: &Arsenal,
) -> CombatImpact<Status> {
    let player = hit.source == DamageSource::EnemyContact;
    let weapon = if let DamageSource::Weapon { index, .. } = hit.source {
        catalog.weapons.get(index)
    } else {
        None
    };
    let damage_kind = if let DamageSource::Skill { damage_kind, .. } = hit.source {
        damage_kind.into()
    } else if hit.source == DamageSource::Burning || weapon.is_some_and(|w| w.id == "nova") {
        DamageKind::Fire
    } else {
        DamageKind::Physical
    };
    let mut damage_kind = damage_kind;
    let chilled = actor.effects.get(Status::Chilled).is_some();
    let burning = actor.effects.get(Status::Burning).is_some();
    let shocked = actor.effects.get(Status::Shocked).is_some();
    let marked = actor.effects.get(Status::Marked).is_some();
    let fragile = actor.effects.get(Status::Fragile).is_some();
    let fire = damage_kind == DamageKind::Fire;
    let chain = matches!(hit.source, DamageSource::Skill { .. })
        && build
            .skills
            .skills
            .get(match hit.source {
                DamageSource::Skill { skill, .. } => skill,
                _ => usize::MAX,
            })
            .is_some_and(|s| {
                s.levels.first().is_some_and(|l| {
                    matches!(
                        l.effect.targeting(),
                        Some(survivors_gameplay::skills::SkillTargeting::Chain { .. })
                    )
                })
            });
    let rupture = matches!(hit.source, DamageSource::Skill { skill, .. } if build.skills.skills.get(skill).is_some_and(|s| s.id.as_str() == "rupture"));
    if fire && shocked {
        damage_kind = DamageKind::Pure;
    }
    let mut amount = hit.amount;
    if fire && chilled {
        amount *= 1.40;
    }
    if damage_kind == DamageKind::Pure && chilled {
        amount *= 1.30;
    }
    if fragile {
        amount *= 1.15;
    }
    let _ = crate::game::unique::weakness_multiplier(build, 1.0);
    if marked && rupture {
        amount *= 1.35;
    }
    let mut status = match hit.source {
        DamageSource::Skill {
            status,
            duration_ms,
            ..
        } if (1..=10000).contains(&duration_ms) => status.map(|status| {
            (
                match status {
                    SkillStatus::Chilled => Status::Chilled,
                    SkillStatus::Burning => Status::Burning,
                    SkillStatus::Shocked => Status::Shocked,
                    SkillStatus::Marked => Status::Marked,
                    SkillStatus::Fragile => Status::Fragile,
                },
                duration_ms as f32 / 1000.0,
            )
        }),
        _ => weapon.and_then(|w| match w.id.as_str() {
            "nova" => Some((Status::Burning, 2.0)),
            "blades" | "sword" => Some((Status::Chilled, 2.0)),
            _ => None,
        }),
    };
    if chain && chilled {
        status = Some((Status::Shocked, 1.5));
    }
    let _ = (catalog, arsenal, burning);
    CombatImpact {
        damage: DamagePacket {
            amount,
            kind: damage_kind,
            critical_chance: if player || hit.source == DamageSource::Burning {
                0.0
            } else {
                0.1 + (build.rank("power") as f32 * 0.01).min(0.3)
            },
            critical_multiplier: 1.75,
        },
        effect: status.map(|(kind, duration)| EffectSpec {
            kind,
            duration,
            period: (kind == Status::Burning).then_some(0.5),
            maximum_stacks: 3,
            policy: if kind == Status::Burning {
                StackPolicy::Stack
            } else {
                StackPolicy::Refresh
            },
        }),
        impulse: if !player && hit.source != DamageSource::Burning {
            direction.normalize_or_zero() * 110.0
        } else {
            Vec2::ZERO
        },
        maximum_impulse: 220.0,
    }
}
