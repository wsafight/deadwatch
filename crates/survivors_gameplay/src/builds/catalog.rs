use crate::content::{ContentId, ModifierDefinition};
use bevy::prelude::Resource;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AttributeDefinition {
    pub id: ContentId,
    pub base: f32,
    pub min: f32,
    pub max: f32,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpgradeDefinition {
    pub id: ContentId,
    pub name: String,
    pub description: String,
    pub max_rank: u32,
    pub effects: Vec<ModifierDefinition>,
    #[serde(default)]
    pub healing: f32,
}
#[derive(Resource, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuildCatalog {
    pub version: u32,
    pub attributes: Vec<AttributeDefinition>,
    pub upgrades: Vec<UpgradeDefinition>,
}
impl BuildCatalog {
    pub fn upgrade(&self, id: &str) -> Option<&UpgradeDefinition> {
        self.upgrades.iter().find(|d| d.id.as_str() == id)
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.version != 1
            || self.attributes.is_empty()
            || self.attributes.len() > 128
            || self.upgrades.len() > 1024
        {
            return Err("unsupported or oversized build catalog".into());
        }
        let mut attributes = BTreeSet::new();
        for definition in &self.attributes {
            survivors_core::Attribute::new(definition.base, definition.min, definition.max)?;
            if !attributes.insert(&definition.id) {
                return Err("duplicate build attribute".into());
            }
        }
        let mut upgrades = BTreeSet::new();
        for definition in &self.upgrades {
            if !upgrades.insert(&definition.id)
                || definition.name.trim().is_empty()
                || definition.name.len() > 256
                || definition.description.len() > 2048
                || !(1..=1_000_000).contains(&definition.max_rank)
                || definition.effects.len() > 64
                || !definition.healing.is_finite()
                || definition.healing < 0.0
            {
                return Err(format!("invalid upgrade: {}", definition.id));
            }
            for effect in &definition.effects {
                if !attributes.contains(&effect.attribute) {
                    return Err(format!("unknown attribute: {}", effect.attribute));
                }
                effect.at_rank(definition.max_rank)?;
            }
        }
        Ok(())
    }
    pub fn validate_effects(&self, effects: &[ModifierDefinition]) -> Result<(), String> {
        for effect in effects {
            effect.validate()?;
            if !self.attributes.iter().any(|a| a.id == effect.attribute) {
                return Err(format!("unknown attribute: {}", effect.attribute));
            }
        }
        Ok(())
    }
}
