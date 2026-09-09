use super::{SkillCatalog, SkillLevel};
use crate::content::ContentId;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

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
        for evolution in &self.evolutions {
            if !ids.insert(&evolution.id)
                || evolution.name.trim().is_empty()
                || evolution.name.len() > 48
                || evolution.rank == 0
                || !evolution.level.effect.validate()
                || !evolution.level.cooldown.is_finite()
                || !(0.25..=60.0).contains(&evolution.level.cooldown)
                || skills.skills.iter().all(|s| s.id != evolution.skill)
            {
                return Err(format!("invalid skill evolution: {}", evolution.id));
            }
        }
        Ok(())
    }
}
