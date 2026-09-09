use super::{SkillCatalog, SkillDefinition, SkillLevel, SkillStatus, SkillTargeting};
use crate::content::ContentId;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

const SINGLE_OUTPUT_FLOOR: f32 = 1.25;
const GROUP_OUTPUT_FLOOR: f32 = 1.35;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SkillEvolution {
    pub id: ContentId,
    pub name: String,
    pub skill: ContentId,
    pub passive: ContentId,
    pub rank: u32,
    pub level: SkillLevel,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SkillEvolutionCatalog {
    #[serde(default)]
    pub evolutions: Vec<SkillEvolution>,
}

impl SkillEvolutionCatalog {
    pub fn for_skill(&self, skill: &str) -> Option<&SkillEvolution> {
        self.evolutions.iter().find(|e| e.skill.as_str() == skill)
    }
    pub fn validate(&self, skills: &SkillCatalog) -> Result<(), String> {
        if self.evolutions.len() > 64 {
            return Err("too many skill evolutions".into());
        }
        let mut ids = BTreeSet::new();
        let mut skills_seen = BTreeSet::new();
        for evolution in &self.evolutions {
            if !ids.insert(&evolution.id)
                || !skills_seen.insert(&evolution.skill)
                || evolution.name.trim().is_empty()
                || evolution.name.len() > 48
                || evolution.rank == 0
                || !evolution.level.effect.validate()
                || !evolution.level.cooldown.is_finite()
                || !(0.25..=60.0).contains(&evolution.level.cooldown)
            {
                return Err(format!("invalid skill evolution: {}", evolution.id));
            }
            let Some(skill) = skills.skills.iter().find(|s| s.id == evolution.skill) else {
                return Err(format!("invalid skill evolution: {}", evolution.id));
            };
            compare_to_max_rank(skill, evolution)?;
        }
        Ok(())
    }
}

pub fn evolved_skill<'a>(
    definition: &SkillDefinition,
    evolutions: &'a SkillEvolutionCatalog,
    rank: impl Fn(&str) -> u32,
) -> Option<&'a SkillEvolution> {
    evolutions
        .for_skill(definition.id.as_str())
        .filter(|evolution| {
            rank(definition.id.as_str()) as usize == definition.levels.len()
                && rank(evolution.passive.as_str()) >= evolution.rank
        })
}

fn compare_to_max_rank(skill: &SkillDefinition, evolution: &SkillEvolution) -> Result<(), String> {
    let Some(base) = skill.levels.last() else {
        return Err(format!("invalid skill evolution: {}", evolution.id));
    };
    let before = metrics(base);
    let after = metrics(&evolution.level);
    if before.barrier {
        if after.capacity + 0.01 < before.capacity || after.throughput + 0.01 < before.throughput {
            return Err(format!(
                "skill evolution {} reduces shield capacity or throughput",
                evolution.id
            ));
        }
        return Ok(());
    }
    if after.targets < before.targets {
        return Err(format!(
            "skill evolution {} reduces target count",
            evolution.id
        ));
    }
    if let Some(status) = before.status
        && (after.status != Some(status) || after.status_duration + 0.01 < before.status_duration)
    {
        return Err(format!(
            "skill evolution {} drops a core status",
            evolution.id
        ));
    }
    if after.first_dps + 0.01 < before.first_dps {
        return Err(format!(
            "skill evolution {} reduces first-target DPS",
            evolution.id
        ));
    }
    let floor = if before.single {
        SINGLE_OUTPUT_FLOOR
    } else {
        GROUP_OUTPUT_FLOOR
    };
    let output = if before.single {
        after.first_dps
    } else {
        after.group_dps
    };
    let required = if before.single {
        before.first_dps
    } else {
        before.group_dps
    } * floor;
    if output + 0.01 < required {
        return Err(format!(
            "skill evolution {} is weaker than the max-rank skill",
            evolution.id
        ));
    }
    Ok(())
}

struct SkillMetrics {
    first_dps: f32,
    group_dps: f32,
    targets: usize,
    capacity: f32,
    throughput: f32,
    status: Option<SkillStatus>,
    status_duration: f32,
    barrier: bool,
    single: bool,
}

fn metrics(level: &SkillLevel) -> SkillMetrics {
    let cooldown = level.cooldown.max(0.001);
    if let Some(capacity) = level.effect.barrier_capacity() {
        return SkillMetrics {
            first_dps: 0.0,
            group_dps: 0.0,
            targets: 0,
            capacity,
            throughput: capacity / cooldown,
            status: None,
            status_duration: 0.0,
            barrier: true,
            single: false,
        };
    }
    let payload = level.effect.payload();
    let damage = payload.map(|p| p.damage).unwrap_or(0.0);
    let targeting = level.effect.targeting();
    let targets = targeting.map(SkillTargeting::maximum_targets).unwrap_or(0);
    let first_dps = damage / cooldown;
    let group_dps = match targeting {
        Some(SkillTargeting::Chain {
            targets, falloff, ..
        }) => chain_total(damage, targets, falloff) / cooldown,
        _ => first_dps,
    };
    SkillMetrics {
        first_dps,
        group_dps,
        targets,
        capacity: 0.0,
        throughput: 0.0,
        status: payload.and_then(|p| p.status),
        status_duration: payload.map(|p| p.duration).unwrap_or(0.0),
        barrier: false,
        single: targets <= 1,
    }
}

fn chain_total(damage: f32, targets: u8, falloff: f32) -> f32 {
    let mut total = 0.0;
    let mut next = damage;
    for _ in 0..targets {
        total += next;
        next *= falloff;
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skills::{SkillEffect, SkillKind, SkillPayload, SkillRole, SkillTrigger};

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

    fn ready_evolution() -> SkillEvolution {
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

    #[test]
    fn evolved_skill_requires_max_rank_and_passive() {
        let skill = lightning();
        let catalog = SkillEvolutionCatalog {
            evolutions: vec![ready_evolution()],
        };
        assert!(evolved_skill(&skill, &catalog, |_| 1).is_none());
        assert!(
            evolved_skill(&skill, &catalog, |id| match id {
                "lightning" => 2,
                _ => 1,
            })
            .is_none()
        );
        assert!(
            evolved_skill(&skill, &catalog, |id| match id {
                "lightning" => 2,
                "haste" => 2,
                _ => 0,
            })
            .is_some()
        );
    }

    #[test]
    fn validate_rejects_a_clear_downgrade() {
        let skills = SkillCatalog {
            skills: vec![lightning()],
        };
        let mut catalog = SkillEvolutionCatalog {
            evolutions: vec![SkillEvolution {
                id: "thunderline".parse().unwrap(),
                name: "THUNDERLINE".into(),
                skill: "lightning".parse().unwrap(),
                passive: "haste".parse().unwrap(),
                rank: 2,
                level: SkillLevel {
                    cooldown: 2.6,
                    effect: SkillEffect::Lightning {
                        damage: 31.0,
                        range: 240.0,
                        jump_range: 24.0,
                        targets: 5,
                        falloff: 0.9,
                    },
                },
            }],
        };
        let error = catalog.validate(&skills).unwrap_err();
        assert!(
            error.contains("thunderline")
                && (error.contains("DPS") || error.contains("weaker") || error.contains("reduces")),
            "{error}"
        );
        catalog.evolutions[0] = ready_evolution();
        catalog.validate(&skills).unwrap();
    }

    #[test]
    fn validate_rejects_lost_status_or_targets() {
        let skills = SkillCatalog {
            skills: vec![SkillDefinition {
                id: "storm".parse().unwrap(),
                name: "STORM".into(),
                levels: vec![SkillLevel {
                    cooldown: 1.9,
                    effect: SkillEffect::Composed {
                        targeting: SkillTargeting::Chain {
                            range: 560.0,
                            jump_range: 220.0,
                            targets: 7,
                            falloff: 0.9,
                        },
                        payload: SkillPayload {
                            damage: 50.0,
                            damage_kind: crate::skills::SkillDamage::Physical,
                            status: Some(SkillStatus::Chilled),
                            duration: 1.6,
                            lifesteal: 0.0,
                        },
                        visual: SkillKind::Lightning,
                    },
                }],
                role: SkillRole::Active,
                trigger: SkillTrigger::Auto,
            }],
        };
        let catalog = SkillEvolutionCatalog {
            evolutions: vec![SkillEvolution {
                id: "tempest_coil".parse().unwrap(),
                name: "TEMPEST COIL".into(),
                skill: "storm".parse().unwrap(),
                passive: "magnet".parse().unwrap(),
                rank: 2,
                level: SkillLevel {
                    cooldown: 1.5,
                    effect: SkillEffect::Lightning {
                        damage: 70.0,
                        range: 600.0,
                        jump_range: 240.0,
                        targets: 8,
                        falloff: 0.92,
                    },
                },
            }],
        };
        assert!(catalog.validate(&skills).unwrap_err().contains("status"));
    }
}
