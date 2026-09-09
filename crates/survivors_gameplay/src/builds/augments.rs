use crate::content::ContentId;
use bevy::prelude::Resource;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AugmentDefinition {
    pub id: ContentId,
    pub name: String,
    #[serde(default)]
    pub damage: f32,
    #[serde(default)]
    pub cooldown: f32,
    #[serde(default)]
    pub radius: f32,
    #[serde(default)]
    pub extra_targets: i32,
    #[serde(default)]
    pub burn: f32,
    #[serde(default)]
    pub chill: f32,
    #[serde(default)]
    pub pure: bool,
    #[serde(default)]
    pub lifesteal: f32,
    #[serde(default)]
    pub echo_chance: f32,
    #[serde(default)]
    pub echo_scale: f32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AugmentCatalog {
    #[serde(default)]
    pub augments: Vec<AugmentDefinition>,
}

#[derive(Resource, Debug, Clone, Default)]
pub struct AugmentState {
    bindings: BTreeMap<ContentId, ContentId>,
}

impl AugmentCatalog {
    pub fn get(&self, id: &str) -> Option<&AugmentDefinition> {
        self.augments.iter().find(|a| a.id.as_str() == id)
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.augments.len() > 32 {
            return Err("too many augments".into());
        }
        let mut ids = BTreeSet::new();
        for augment in &self.augments {
            if !ids.insert(&augment.id) || augment.name.trim().is_empty() || augment.name.len() > 48
            {
                return Err(format!("invalid augment: {}", augment.id));
            }
        }
        Ok(())
    }
}

impl AugmentState {
    pub fn bindings(&self) -> &BTreeMap<ContentId, ContentId> {
        &self.bindings
    }
    pub fn get(&self, skill: &str) -> Option<&ContentId> {
        self.bindings.get(skill)
    }
    pub fn can_bind(&self, skill: &str) -> bool {
        self.bindings.len() < 2 && !self.bindings.contains_key(skill)
    }
    pub fn bind(&mut self, skill: ContentId, id: ContentId) -> Result<(), String> {
        if !self.can_bind(skill.as_str()) {
            return Err("augment cannot bind to this skill".into());
        }
        self.bindings.insert(skill, id);
        Ok(())
    }
}
