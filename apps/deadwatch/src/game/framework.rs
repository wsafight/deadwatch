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
        if self.skills.skills.len() > 4 {
            return Err("game HUD supports four automatic skills".into());
        }
        for skill in &self.skills.skills {
            if self
                .builds
                .upgrade(skill.id.as_str())
                .is_none_or(|u| u.max_rank as usize != skill.levels.len())
            {
                return Err(format!(
                    "skill must match an upgrade and its rank cap: {}",
                    skill.id.as_str()
                ));
            }
        }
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
            ("cooldown", 0.001, 1000.0),
            ("projectiles", 0.0, 16.0),
            ("movement", 0.001, 1000.0),
            ("pickup", 0.0, 1_000_000.0),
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
            assert_eq!(config.metagame.upgrade("health").unwrap().cost(0), Some(25));
            assert_eq!(config.metagame.upgrade("health").unwrap().max_rank, 20);
            assert_eq!(config.builds.upgrade("power").unwrap().effects[0].flat, 6.0);
        }
    }
}
