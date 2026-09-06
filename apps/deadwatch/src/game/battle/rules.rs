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
    let fire = damage_kind == DamageKind::Fire;
    let status = match hit.source {
        DamageSource::Skill {
            status,
            duration_ms,
            ..
        } if (1..=10000).contains(&duration_ms) => status.map(|status| {
            (
                match status {
                    SkillStatus::Chilled => Status::Chilled,
                    SkillStatus::Burning => Status::Burning,
                },
                duration_ms as f32 / 1000.0,
            )
        }),
        _ => weapon.and_then(|w| match w.id.as_str() {
            "nova" => Some((Status::Burning, 2.0)),
            "blades" => Some((Status::Chilled, 2.0)),
            _ => None,
        }),
    };
    CombatImpact {
        damage: DamagePacket {
            amount: hit.amount
                * if fire
                    && actor.effects.get(Status::Chilled).is_some()
                    && super::super::evolution::elemental_synergy(arsenal, catalog)
                {
                    1.25
                } else {
                    1.0
                },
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
