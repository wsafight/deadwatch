use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use survivors_core::ConfigData;
use survivors_gameplay::{builds::BuildCatalog, metagame::MetaCatalog};

#[derive(Resource, TypePath, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FrameworkConfig {
    pub version: u32,
    pub metagame: MetaCatalog,
    pub builds: BuildCatalog,
    #[serde(default)]
    pub quests: survivors_gameplay::quests::QuestCatalog,
    #[serde(default)]
    pub skills: survivors_gameplay::skills::SkillCatalog,
    #[serde(default)]
    pub migration: survivors_gameplay::content::ContentMigration,
    #[serde(default)]
    pub items: survivors_gameplay::metagame::ItemCatalog,
    #[serde(default)]
    pub chests: survivors_gameplay::builds::ChestCatalog,
    #[serde(default)]
    pub evolutions: survivors_gameplay::skills::SkillEvolutionCatalog,
    #[serde(default)]
    pub augments: survivors_gameplay::builds::AugmentCatalog,
}
impl Default for FrameworkConfig {
    fn default() -> Self {
        survivors_core::parse_config(include_bytes!("defaults/framework.ron"))
            .expect("valid bundled framework configuration")
    }
}
impl FrameworkConfig {
    pub fn validate(&self) -> Result<(), String> {
        if self.version != 1 {
            return Err("unsupported framework configuration version".into());
        }
        self.metagame.validate()?;
        self.migration.validate()?;
        self.quests.validate(&self.metagame)?;
        self.builds.validate()?;
        self.skills.validate()?;
        self.items.validate()?;
        self.chests.validate()?;
        self.evolutions.validate(&self.skills)?;
        for evolution in &self.evolutions.evolutions {
            if self
                .builds
                .upgrade(evolution.passive.as_str())
                .is_none_or(|u| evolution.rank > u.max_rank)
            {
                return Err(format!(
                    "unknown or unreachable skill evolution passive: {}",
                    evolution.id
                ));
            }
        }
        self.augments.validate()?;
        validate_skills(self)?;
        validate_kits(self)?;
        for effects in self
            .metagame
            .loadouts
            .iter()
            .map(|d| d.effects.as_slice())
            .chain(self.metagame.upgrades.iter().map(|d| d.effects.as_slice()))
        {
            self.builds.validate_effects(effects)?;
        }
        for (required, minimum, maximum) in [
            ("damage", 0.0, 1_000_000.0),
            ("skill_damage", 0.1, 5.0),
            ("global_damage", 0.1, 5.0),
            ("critical_chance", 0.0, 0.6),
            ("cooldown", 0.001, 1000.0),
            ("projectiles", 0.0, 16.0),
            ("movement", 0.001, 1000.0),
            ("pickup", 0.0, 1_000_000.0),
            ("range", 0.1, 10.0),
            ("health", 0.0, 100_000_000.0),
        ] {
            if self
                .builds
                .attributes
                .iter()
                .find(|a| a.id.as_str() == required)
                .is_none_or(|a| a.min < minimum || a.max > maximum)
            {
                return Err(format!(
                    "missing or out-of-range game attribute: {required}"
                ));
            }
        }
        for (id, max) in [
            ("regeneration", 10.0),
            ("armor", 200.0),
            ("lifesteal", 0.25),
            ("pulse", 200.0),
            ("gold_find", 10.0),
            ("xp_find", 10.0),
            ("overdrive_charge", 10.0),
            ("dodge_charges", 6.0),
        ] {
            if self
                .builds
                .attributes
                .iter()
                .find(|a| a.id.as_str() == id)
                .is_some_and(|a| a.min < 0.0 || a.max > max)
            {
                return Err(format!("out-of-range ability attribute: {id}"));
            }
        }
        Ok(())
    }
}

impl ConfigData for FrameworkConfig {
    fn validate(&self) -> Result<(), String> {
        self.validate()
    }
}

fn validate_skills(config: &FrameworkConfig) -> Result<(), String> {
    use survivors_gameplay::skills::SkillRole;
    for skill in &config.skills.skills {
        match skill.role {
            SkillRole::Active => {
                if config
                    .builds
                    .upgrade(skill.id.as_str())
                    .is_none_or(|u| u.max_rank as usize != skill.levels.len())
                {
                    return Err(format!(
                        "skill must match an upgrade and its rank cap: {}",
                        skill.id
                    ));
                }
            }
            SkillRole::Overdrive => {
                if config.builds.upgrade(skill.id.as_str()).is_some() {
                    return Err(format!("overdrive cannot be an upgrade: {}", skill.id));
                }
            }
            SkillRole::Unique => {
                return Err(format!("unique abilities are not HUD skills: {}", skill.id));
            }
        }
    }
    Ok(())
}

fn validate_kits(config: &FrameworkConfig) -> Result<(), String> {
    use survivors_gameplay::skills::SkillRole;
    for loadout in &config.metagame.loadouts {
        if loadout.kit_skills().len() > 3 {
            return Err(format!("HUD kit exceeds three skills: {}", loadout.id));
        }
        for skill in loadout
            .kit_skills()
            .iter()
            .chain(loadout.starting_skills.iter())
        {
            let found = config.skills.skills.iter().find(|s| s.id == *skill);
            if found.is_none_or(|s| s.role != SkillRole::Active) {
                return Err(format!("unknown kit skill {skill} on {}", loadout.id));
            }
        }
        if let Some(id) = &loadout.overdrive
            && config
                .skills
                .skills
                .iter()
                .find(|s| s.id == *id)
                .is_none_or(|s| s.role != SkillRole::Overdrive)
        {
            return Err(format!("unknown overdrive {id} on {}", loadout.id));
        }
        if let Some(id) = &loadout.unique_ability
            && config
                .builds
                .upgrade(id.as_str())
                .is_none_or(|u| u.max_rank != 3)
        {
            return Err(format!("unique ability {id} must be a 3-rank upgrade"));
        }
        for item in &config.items.items {
            item.requirement.validate(&config.metagame, 0)?;
            config.builds.validate_effects(&item.effects)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shipped_framework_files_parse_and_keep_the_current_progression() {
        for bytes in [
            include_bytes!("defaults/framework.ron").as_slice(),
            include_bytes!("../../assets/config/framework.ron").as_slice(),
        ] {
            let config: FrameworkConfig = survivors_core::parse_config(bytes).unwrap();
            config.validate().unwrap();
            assert_eq!(config.metagame.upgrade("health").unwrap().max_rank, 20);
            assert_eq!(config.metagame.loadouts.len(), 8);
            assert_eq!(
                config.metagame.loadout("runner").unwrap().requirement,
                survivors_gameplay::metagame::Requirement::Always
            );
            assert!(config.metagame.upgrade("range").is_some());
            assert_eq!(config.builds.upgrade("power").unwrap().effects[0].flat, 6.0);
        }
    }

    #[test]
    fn validation_rejects_unsupported_versions() {
        for version in [0, 2] {
            let config = FrameworkConfig {
                version,
                ..FrameworkConfig::default()
            };
            assert!(config.validate().is_err());
        }
        assert!(FrameworkConfig::default().validate().is_ok());
    }

    #[test]
    fn validation_catches_skill_rank_mismatches() {
        let config = FrameworkConfig::default();
        let original = config.skills.skills.len();
        assert!(original > 0);
        // An active skill whose level count disagrees with its upgrade rank cap
        // must fail validation rather than desynchronizing HUD and build state.
        let mut broken = config.clone();
        if let Some(skill) = broken
            .skills
            .skills
            .iter_mut()
            .find(|s| s.role == survivors_gameplay::skills::SkillRole::Active)
        {
            skill.levels.truncate(1);
        }
        assert!(broken.validate().is_err());
    }

    #[test]
    fn validation_catches_unknown_kit_skills() {
        let mut broken = FrameworkConfig::default();
        let loadout = broken
            .metagame
            .loadouts
            .iter_mut()
            .find(|l| !l.starting_skills.is_empty())
            .expect("a loadout with starting skills");
        loadout.starting_skills[0] = "not-a-real-skill".parse().unwrap();
        assert!(broken.validate().is_err());
    }

    #[test]
    fn validation_catches_out_of_range_attributes() {
        let mut broken = FrameworkConfig::default();
        let attribute = broken
            .builds
            .attributes
            .iter_mut()
            .find(|a| a.id.as_str() == "critical_chance")
            .expect("critical_chance attribute");
        attribute.max = 0.99; // beyond the 0.6 ceiling the balance contract allows
        assert!(broken.validate().is_err());
    }

    #[test]
    fn defaults_match_between_bundled_and_shipped_files() {
        let bundled: FrameworkConfig =
            survivors_core::parse_config(include_bytes!("defaults/framework.ron")).unwrap();
        let shipped: FrameworkConfig =
            survivors_core::parse_config(include_bytes!("../../assets/config/framework.ron"))
                .unwrap();
        assert_eq!(bundled, shipped, "bundled defaults must match shipped config");
    }
}
