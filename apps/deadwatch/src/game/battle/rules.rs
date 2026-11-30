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
) -> (CombatImpact<Status>, Option<&'static str>) {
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
    let reaction = primary_reaction(
        fire,
        damage_kind,
        chilled,
        shocked,
        marked,
        fragile,
        rupture,
    );
    if reaction.is_some_and(|r| r.convert_pure) {
        damage_kind = DamageKind::Pure;
    }
    let global = build.value("global_damage").unwrap_or(1.0);
    let mut amount = hit.amount * global;
    if matches!(hit.source, DamageSource::Skill { .. }) {
        amount *= build.value("skill_damage").unwrap_or(1.0);
    }
    if let Some(reaction) = reaction {
        amount *= reaction.multiplier;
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
            "nova" => {
                let extra = crate::game::evolution::evolved(w, arsenal.level(w), build)
                    .is_some_and(|e| e.burn_zone);
                Some((Status::Burning, if extra { 3.5 } else { 2.0 }))
            }
            "scattergun" => {
                let evolved = crate::game::evolution::evolved(w, arsenal.level(w), build).is_some();
                Some((Status::Burning, if evolved { 2.6 } else { 1.5 }))
            }
            "blades" | "sword" => {
                let extra = crate::game::evolution::evolved(w, arsenal.level(w), build)
                    .map_or(0.0, |e| e.chill_bonus);
                Some((Status::Chilled, 2.0 + extra))
            }
            "axe" => Some((Status::Fragile, 2.0)),
            "pistol" => crate::game::evolution::evolved(w, arsenal.level(w), build)
                .map(|_| (Status::Shocked, 1.5)),
            _ => None,
        }),
    };
    if chain && chilled {
        status = Some((Status::Shocked, 1.5));
    }
    let _ = (catalog, arsenal, burning);
    let reaction_id = reaction.map(|r| r.id);
    (
        CombatImpact {
            damage: DamagePacket {
                amount,
                kind: damage_kind,
                critical_chance: if player || hit.source == DamageSource::Burning {
                    0.0
                } else {
                    build
                        .value("critical_chance")
                        .unwrap_or(0.10)
                        .clamp(0.0, 0.6)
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
        },
        reaction_id,
    )
}

#[derive(Clone, Copy)]
pub struct Reaction {
    pub id: &'static str,
    pub multiplier: f32,
    pub convert_pure: bool,
}

pub fn primary_reaction(
    fire: bool,
    kind: DamageKind,
    chilled: bool,
    shocked: bool,
    marked: bool,
    fragile: bool,
    rupture: bool,
) -> Option<Reaction> {
    if fire && chilled {
        Some(Reaction {
            id: "MELT",
            multiplier: 1.40,
            convert_pure: false,
        })
    } else if kind == DamageKind::Pure && chilled {
        Some(Reaction {
            id: "SHATTER",
            multiplier: 1.30,
            convert_pure: false,
        })
    } else if fire && shocked {
        Some(Reaction {
            id: "OVERLOAD",
            multiplier: 1.25,
            convert_pure: true,
        })
    } else if marked && rupture {
        Some(Reaction {
            id: "RUPTURE",
            multiplier: 1.35,
            convert_pure: false,
        })
    } else if fragile {
        Some(Reaction {
            id: "FRAGILE",
            multiplier: 1.15,
            convert_pure: false,
        })
    } else {
        None
    }
}

pub(super) fn is_area(hit: &DamageMessage, build: &PlayerBuild, catalog: &WeaponCatalog) -> bool {
    match hit.source {
        DamageSource::Skill { skill, .. } => build.skills.skills.get(skill).is_some_and(|s| {
            s.levels.first().is_some_and(|level| {
                matches!(
                    level.effect.targeting(),
                    Some(
                        survivors_gameplay::skills::SkillTargeting::Area { .. }
                            | survivors_gameplay::skills::SkillTargeting::TargetArea { .. }
                    )
                ) || matches!(
                    level.effect,
                    survivors_gameplay::skills::SkillEffect::Frost { .. }
                        | survivors_gameplay::skills::SkillEffect::Meteor { .. }
                )
            })
        }),
        DamageSource::Weapon { index, .. } => catalog
            .weapons
            .get(index)
            .is_some_and(|w| matches!(w.id.as_str(), "nova" | "blades" | "axe")),
        _ => false,
    }
}
