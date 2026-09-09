use super::{SkillDefinition, SkillEvolutionCatalog, SkillLevel, SkillStatus, evolved_skill};
use crate::content::ContentId;

#[derive(Debug, Clone, PartialEq)]
pub struct SkillAugment {
    pub id: ContentId,
    pub damage: f32,
    pub cooldown: f32,
    pub radius: f32,
    pub extra_targets: i32,
    pub burn: f32,
    pub chill: f32,
    pub pure: bool,
    pub lifesteal: f32,
    pub echo_chance: f32,
    pub echo_scale: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedSkill {
    pub name: String,
    pub rank: u32,
    pub level: SkillLevel,
    pub evolution: Option<ContentId>,
    pub augment: Option<ContentId>,
}

pub fn resolve_skill_level(
    definition: &SkillDefinition,
    rank: impl Fn(&str) -> u32,
    evolutions: &SkillEvolutionCatalog,
    augment: Option<&SkillAugment>,
    haste: f32,
    range: f32,
) -> Result<Option<ResolvedSkill>, String> {
    if !haste.is_finite() || !(0.001..=1000.0).contains(&haste) {
        return Err("invalid skill haste".into());
    }
    if !range.is_finite() || !(0.1..=10.0).contains(&range) {
        return Err("invalid skill range".into());
    }
    let rank_value = rank(definition.id.as_str()).min(definition.levels.len() as u32);
    if rank_value == 0 {
        return Ok(None);
    }
    let mut name = definition.name.clone();
    let mut evolution = None;
    let mut level = definition.levels[rank_value as usize - 1];
    if let Some(ready) = evolved_skill(definition, evolutions, rank) {
        level = ready.level;
        name = ready.name.clone();
        evolution = Some(ready.id.clone());
    }
    let mut augment_id = None;
    if let Some(applied) = augment {
        level = apply_augment(level, applied)?;
        augment_id = Some(applied.id.clone());
    }
    level.cooldown = (level.cooldown * haste).clamp(0.25, 60.0);
    level.effect = level.effect.scale_range(range);
    if !level.effect.validate()
        || !level.cooldown.is_finite()
        || !(0.25..=60.0).contains(&level.cooldown)
    {
        return Err(format!("resolved skill overflowed: {}", definition.id));
    }
    Ok(Some(ResolvedSkill {
        name,
        rank: rank_value,
        level,
        evolution,
        augment: augment_id,
    }))
}

pub fn apply_augment(mut level: SkillLevel, augment: &SkillAugment) -> Result<SkillLevel, String> {
    let cooldown = 1.0 + augment.cooldown;
    if !cooldown.is_finite() || cooldown <= 0.0 {
        return Err(format!("invalid augment cooldown: {}", augment.id));
    }
    level.cooldown = (level.cooldown * cooldown).clamp(0.25, 60.0);
    let mut damage = 1.0 + augment.damage;
    if augment.echo_chance > 0.0 && augment.echo_scale > 0.0 {
        damage *= 1.0 + augment.echo_chance * augment.echo_scale;
    }
    level.effect = level
        .effect
        .scale_damage(damage)
        .scale_width(1.0 + augment.radius)
        .add_targets(augment.extra_targets);
    if augment.lifesteal != 0.0 {
        level.effect = level.effect.with_lifesteal(augment.lifesteal);
    }
    if augment.pure {
        level.effect = level.effect.with_pure();
    }
    if augment.burn > 0.0 {
        level.effect = level.effect.with_status(SkillStatus::Burning, augment.burn);
    }
    if augment.chill > 0.0 {
        level.effect = level
            .effect
            .with_status(SkillStatus::Chilled, augment.chill);
    }
    if !level.effect.validate() {
        return Err(format!("augment overflowed skill: {}", augment.id));
    }
    Ok(level)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skills::{
        SkillEffect, SkillEvolution, SkillKind, SkillPayload, SkillRole, SkillTargeting,
        SkillTrigger,
    };

    fn lightning() -> SkillDefinition {
        SkillDefinition {
            id: "lightning".parse().unwrap(),
            name: "LIGHTNING".into(),
            levels: vec![
                SkillLevel {
                    cooldown: 2.0,
                    effect: SkillEffect::Lightning {
                        damage: 20.0,
                        range: 200.0,
                        jump_range: 20.0,
                        targets: 3,
                        falloff: 0.8,
                    },
                },
                SkillLevel {
                    cooldown: 1.6,
                    effect: SkillEffect::Lightning {
                        damage: 40.0,
                        range: 240.0,
                        jump_range: 24.0,
                        targets: 4,
                        falloff: 0.85,
                    },
                },
            ],
            role: SkillRole::Active,
            trigger: SkillTrigger::Auto,
        }
    }

    fn evolution() -> SkillEvolution {
        SkillEvolution {
            id: "thunderline".parse().unwrap(),
            name: "THUNDERLINE".into(),
            skill: "lightning".parse().unwrap(),
            passive: "haste".parse().unwrap(),
            rank: 2,
            level: SkillLevel {
                cooldown: 1.2,
                effect: SkillEffect::Lightning {
                    damage: 64.0,
                    range: 280.0,
                    jump_range: 30.0,
                    targets: 5,
                    falloff: 0.9,
                },
            },
        }
    }

    fn sharp() -> SkillAugment {
        SkillAugment {
            id: "sharp".parse().unwrap(),
            damage: 0.20,
            cooldown: 0.10,
            radius: 0.0,
            extra_targets: 0,
            burn: 0.0,
            chill: 0.0,
            pure: false,
            lifesteal: 0.0,
            echo_chance: 0.0,
            echo_scale: 0.0,
        }
    }

    #[test]
    fn pipeline_applies_evolution_then_augment_then_haste_and_range() {
        let skill = lightning();
        let evolutions = SkillEvolutionCatalog {
            evolutions: vec![evolution()],
        };
        let resolved = resolve_skill_level(
            &skill,
            |id| match id {
                "lightning" => 2,
                "haste" => 2,
                _ => 0,
            },
            &evolutions,
            Some(&sharp()),
            0.5,
            2.0,
        )
        .unwrap()
        .unwrap();
        assert_eq!(resolved.name, "THUNDERLINE");
        assert_eq!(
            resolved.evolution.as_ref().map(|id| id.as_str()),
            Some("thunderline")
        );
        assert_eq!(
            resolved.augment.as_ref().map(|id| id.as_str()),
            Some("sharp")
        );
        assert!((resolved.level.cooldown - 0.66).abs() < 0.0001);
        let SkillEffect::Lightning {
            damage,
            range,
            targets,
            ..
        } = resolved.level.effect
        else {
            panic!("expected lightning");
        };
        assert!((damage - 76.8).abs() < 0.0001);
        assert!((range - 560.0).abs() < 0.0001);
        assert_eq!(targets, 5);
    }

    #[test]
    fn missing_passive_or_rank_keeps_the_base_level() {
        let skill = lightning();
        let evolutions = SkillEvolutionCatalog {
            evolutions: vec![evolution()],
        };
        let unresolved = resolve_skill_level(
            &skill,
            |id| u32::from(id == "lightning") * 2,
            &evolutions,
            None,
            1.0,
            1.0,
        )
        .unwrap()
        .unwrap();
        assert_eq!(unresolved.name, "LIGHTNING");
        assert!(unresolved.evolution.is_none());
        let SkillEffect::Lightning { damage, .. } = unresolved.level.effect else {
            panic!("expected lightning");
        };
        assert_eq!(damage, 40.0);
        assert!(
            resolve_skill_level(&skill, |_| 0, &evolutions, None, 1.0, 1.0)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn hot_does_not_replace_an_existing_status() {
        let level = apply_augment(
            SkillLevel {
                cooldown: 2.0,
                effect: SkillEffect::Composed {
                    targeting: SkillTargeting::Single { range: 200.0 },
                    payload: SkillPayload {
                        damage: 10.0,
                        damage_kind: crate::skills::SkillDamage::Physical,
                        status: Some(SkillStatus::Marked),
                        duration: 3.0,
                        lifesteal: 0.0,
                    },
                    visual: SkillKind::Lightning,
                },
            },
            &SkillAugment {
                id: "hot".parse().unwrap(),
                damage: 0.0,
                cooldown: 0.0,
                radius: 0.0,
                extra_targets: 0,
                burn: 1.5,
                chill: 0.0,
                pure: false,
                lifesteal: 0.0,
                echo_chance: 0.0,
                echo_scale: 0.0,
            },
        )
        .unwrap();
        let payload = level.effect.payload().unwrap();
        assert_eq!(payload.status, Some(SkillStatus::Marked));
        assert_eq!(payload.duration, 3.0);
    }
}
