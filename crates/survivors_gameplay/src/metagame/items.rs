use super::Requirement;
use crate::content::{ContentId, ModifierDefinition};
use bevy::prelude::Resource;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemDefinition {
    pub id: ContentId,
    pub name: String,
    #[serde(default)]
    pub tags: Vec<ContentId>,
    #[serde(default)]
    pub requirement: Requirement,
    #[serde(default)]
    pub unique: bool,
    #[serde(default)]
    pub effects: Vec<ModifierDefinition>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemSetBonus {
    pub tag: ContentId,
    pub count: u32,
    pub effects: Vec<ModifierDefinition>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemCatalog {
    #[serde(default)]
    pub items: Vec<ItemDefinition>,
    #[serde(default)]
    pub sets: Vec<ItemSetBonus>,
}

impl ItemDefinition {
    pub fn is_effective(&self) -> bool {
        self.effects.iter().any(ModifierDefinition::is_effective)
    }
}

impl ItemSetBonus {
    pub fn is_effective(&self) -> bool {
        self.effects.iter().any(ModifierDefinition::is_effective)
    }
}

impl ItemCatalog {
    pub fn get(&self, id: &str) -> Option<&ItemDefinition> {
        self.items.iter().find(|item| item.id.as_str() == id)
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.items.len() > 128 || self.sets.len() > 32 {
            return Err("oversized item catalog".into());
        }
        let mut ids = BTreeSet::new();
        for item in &self.items {
            if !ids.insert(&item.id)
                || item.name.trim().is_empty()
                || item.name.len() > 48
                || item.tags.len() > 8
                || item.effects.len() > 16
            {
                return Err(format!("invalid item: {}", item.id));
            }
            for effect in &item.effects {
                effect.validate()?;
            }
        }
        for bonus in &self.sets {
            if ![2, 4, 6].contains(&bonus.count) || bonus.effects.is_empty() {
                return Err(format!("invalid set bonus: {}", bonus.tag));
            }
            for effect in &bonus.effects {
                effect.validate()?;
            }
        }
        Ok(())
    }
}

pub fn stack_scale(rank: u32) -> f32 {
    match rank {
        0 => 0.0,
        1 => 1.0,
        2 => 1.6,
        _ => 2.1,
    }
}

#[derive(Resource, Debug, Clone, Default)]
pub struct ItemInventory {
    pub slots: usize,
    stacks: BTreeMap<ContentId, u32>,
}

impl ItemInventory {
    pub fn with_slots(slots: usize) -> Self {
        Self {
            slots: slots.clamp(1, 12),
            stacks: BTreeMap::new(),
        }
    }
    pub fn stacks(&self) -> &BTreeMap<ContentId, u32> {
        &self.stacks
    }
    pub fn occupied(&self) -> usize {
        self.stacks.len()
    }
    pub fn rank(&self, id: &str) -> u32 {
        self.stacks.get(id).copied().unwrap_or(0)
    }
    pub fn full(&self) -> bool {
        self.stacks.len() >= self.slots
    }
    pub fn add(&mut self, id: ContentId, unique: bool) -> Result<u32, String> {
        let rank = self.rank(id.as_str());
        if rank > 0 {
            if unique || rank >= 3 {
                return Err("item cannot stack further".into());
            }
            self.stacks.insert(id, rank + 1);
            return Ok(rank + 1);
        }
        if self.full() {
            return Err("inventory is full".into());
        }
        self.stacks.insert(id, 1);
        Ok(1)
    }
    pub fn replace(
        &mut self,
        drop: &ContentId,
        add: ContentId,
        unique: bool,
    ) -> Result<u32, String> {
        self.stacks.remove(drop);
        self.add(add, unique)
    }
    pub fn sell(&mut self, id: &str) -> bool {
        self.stacks.remove(id).is_some()
    }
    pub fn modifiers(&self, catalog: &ItemCatalog) -> Vec<ModifierDefinition> {
        let mut effects = Vec::new();
        let mut tags: BTreeMap<&str, u32> = BTreeMap::new();
        for (id, rank) in &self.stacks {
            let Some(item) = catalog.get(id.as_str()) else {
                continue;
            };
            let scale = stack_scale(*rank);
            for effect in item.effects.iter().filter(|effect| effect.is_effective()) {
                effects.push(ModifierDefinition {
                    attribute: effect.attribute.clone(),
                    flat: effect.flat * scale,
                    percent: effect.percent * scale,
                    multiplier: 1.0 + (effect.multiplier - 1.0) * scale,
                });
            }
            for tag in &item.tags {
                *tags.entry(tag.as_str()).or_insert(0) += 1;
            }
        }
        for bonus in &catalog.sets {
            let count = tags.get(bonus.tag.as_str()).copied().unwrap_or(0);
            if count >= bonus.count && bonus.is_effective() {
                effects.extend(
                    bonus
                        .effects
                        .iter()
                        .filter(|effect| effect.is_effective())
                        .cloned(),
                );
            }
        }
        effects
    }
}
