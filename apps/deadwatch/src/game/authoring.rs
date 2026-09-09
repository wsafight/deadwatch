use super::framework::FrameworkConfig;
use super::{GameplayConfig, WeaponCatalog};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{io, path::Path};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Content {
    pub gameplay: GameplayConfig,
    pub weapons: WeaponCatalog,
    #[serde(default)]
    pub framework: FrameworkConfig,
}
impl Content {
    pub fn load(directory: &Path) -> io::Result<Self> {
        let read = |name: &str| -> io::Result<Vec<u8>> {
            survivors_tools::content::read_bounded(&directory.join(name), 4 * 1024 * 1024)
        };
        let content = Self {
            gameplay: survivors_core::parse_config(&read("gameplay.ron")?)?,
            weapons: survivors_core::parse_config(&read("weapons.ron")?)?,
            framework: match read("framework.ron") {
                Ok(bytes) => survivors_core::parse_config(&bytes)?,
                Err(error) if error.kind() == io::ErrorKind::NotFound => FrameworkConfig::default(),
                Err(error) => return Err(error),
            },
        };
        content.validate().map_err(io::Error::other)?;
        Ok(content)
    }
    pub fn validate(&self) -> Result<(), String> {
        self.gameplay.validate()?;
        self.weapons.validate()?;
        self.framework.validate()?;
        for weapon in &self.weapons.weapons {
            if let Some(evolution) = &weapon.evolution
                && self
                    .framework
                    .builds
                    .upgrade(evolution.passive.as_str())
                    .is_none_or(|u| evolution.rank > u.max_rank)
            {
                return Err(format!(
                    "unknown or unreachable evolution passive for {}",
                    weapon.id
                ));
            }
        }
        for evolution in &self.framework.evolutions.evolutions {
            if self
                .framework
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
        for loadout in &self.framework.metagame.loadouts {
            for id in &loadout.starting_weapons {
                if self.weapons.find(id).is_none() {
                    return Err(format!("unknown starting weapon {id} on {}", loadout.id));
                }
            }
            for skill in loadout
                .kit_skills()
                .iter()
                .chain(loadout.starting_skills.iter())
            {
                if self.framework.skills.skills.iter().all(|s| s.id != *skill) {
                    return Err(format!("unknown starting skill {skill} on {}", loadout.id));
                }
            }
        }
        Ok(())
    }
    /// Typed JSON-pointer edits are transactional: invalid candidates never replace this draft.
    pub fn edit(&mut self, pointer: &str, value: Value) -> Result<(), String> {
        survivors_tools::content::edit_validated(self, pointer, value, Self::validate)
    }
    pub fn preview(&self) -> Value {
        json!({
            "metagame": self.framework.metagame,
            "quests": self.framework.quests,
            "builds": self.framework.builds,
            "weapons": self.weapons.weapons.iter().map(|w| json!({ "id": w.id,
                "levels": w.levels.iter().enumerate().map(|(i,l)| json!({ "level": i+1, "damage": l.damage,
                    "cooldown": l.cooldown, "count": l.count, "nominal_dps": l.damage * l.count as f32 / l.cooldown })).collect::<Vec<_>>(),
                "evolution": w.evolution })).collect::<Vec<_>>(),
            "waves": { "count": self.gameplay.waves.count,
                "boss_after_seconds": self.gameplay.waves.count as f32 * self.gameplay.waves.duration
                    + self.gameplay.waves.count.saturating_sub(1) as f32 * self.gameplay.waves.intermission_duration },
            "drops": { "healing_probability": if self.gameplay.pickup.heal_drop_frequency == 0 { 0.0 } else { 1.0 / self.gameplay.pickup.heal_drop_frequency as f64 },
                "healing_amount": self.gameplay.pickup.heal_amount, "active_gems": self.gameplay.pickup_budget.gems,
                "active_healing": self.gameplay.pickup_budget.healing }
        })
    }
    pub fn export_new(&self, directory: &Path) -> io::Result<()> {
        self.validate().map_err(io::Error::other)?;
        std::fs::create_dir(directory)?;
        for (name, text) in [
            (
                "gameplay.ron",
                ron::ser::to_string_pretty(&self.gameplay, ron::ser::PrettyConfig::default()),
            ),
            (
                "weapons.ron",
                ron::ser::to_string_pretty(&self.weapons, ron::ser::PrettyConfig::default()),
            ),
            (
                "framework.ron",
                ron::ser::to_string_pretty(&self.framework, ron::ser::PrettyConfig::default()),
            ),
        ] {
            survivors_core::atomic_write(
                &directory.join(name),
                text.map_err(io::Error::other)?.as_bytes(),
            )?;
        }
        Ok(())
    }
}

pub fn stage_draft(
    content: Content,
    pending: &mut super::configuration::PendingConfig,
) -> Result<(), String> {
    content.validate()?;
    pending.gameplay = Some(content.gameplay);
    pending.weapons = Some(content.weapons);
    pending.framework = Some(content.framework);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invalid_edit_leaves_previous_snapshot_untouched() {
        let mut content = Content {
            gameplay: GameplayConfig::default(),
            weapons: WeaponCatalog::default(),
            framework: FrameworkConfig::default(),
        };
        let original = content.clone();
        assert!(content.edit("/gameplay/waves/count", 0.into()).is_err());
        assert_eq!(content, original);
        content
            .edit("/weapons/weapons/0/levels/0/damage", 23.into())
            .unwrap();
        assert_eq!(content.weapons.weapons[0].levels[0].damage, 23.0);
    }

    #[test]
    fn melee_heroes_start_with_sword_and_axe() {
        let content = Content {
            gameplay: GameplayConfig::default(),
            weapons: WeaponCatalog::default(),
            framework: FrameworkConfig::default(),
        };
        content.validate().unwrap();
        assert!(content.weapons.find("sword").is_some());
        assert!(content.weapons.find("axe").is_some());
        assert_eq!(
            content
                .framework
                .metagame
                .loadout("runner")
                .unwrap()
                .starting_weapons,
            ["sword"]
        );
        assert_eq!(
            content
                .framework
                .metagame
                .loadout("warden")
                .unwrap()
                .starting_weapons,
            ["axe"]
        );
    }
}
