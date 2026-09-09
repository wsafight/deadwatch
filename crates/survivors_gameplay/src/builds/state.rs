use super::BuildCatalog;
use crate::content::{ContentId, ModifierDefinition};
use bevy::prelude::Resource;
use std::collections::BTreeMap;
use survivors_core::{Attribute, StatModifier};

#[derive(Resource, Debug, Clone)]
pub struct BuildState {
    catalog: BuildCatalog,
    ranks: BTreeMap<ContentId, u32>,
    attributes: BTreeMap<ContentId, Attribute>,
}
#[derive(Debug, Clone, PartialEq)]
pub struct UpgradeApplied {
    pub id: ContentId,
    pub rank: u32,
    pub healing: f32,
}
impl BuildState {
    pub fn new(catalog: BuildCatalog, initial: &[ModifierDefinition]) -> Result<Self, String> {
        catalog.validate()?;
        if initial.len() > 65_600 {
            return Err("too many initial modifiers".into());
        }
        catalog.validate_effects(initial)?;
        let mut state = Self {
            attributes: catalog
                .attributes
                .iter()
                .map(|a| Ok((a.id.clone(), Attribute::new(a.base, a.min, a.max)?)))
                .collect::<Result<_, String>>()?,
            catalog,
            ranks: BTreeMap::new(),
        };
        let first = (state.catalog.upgrades.len() as u64 + 1) * 64;
        for (index, effect) in initial.iter().enumerate() {
            state.set(first + index as u64, effect)?;
        }
        Ok(state)
    }
    pub fn catalog(&self) -> &BuildCatalog {
        &self.catalog
    }
    pub fn ranks(&self) -> &BTreeMap<ContentId, u32> {
        &self.ranks
    }
    pub fn rank(&self, id: &str) -> u32 {
        self.ranks.get(id).copied().unwrap_or(0)
    }
    pub fn value(&self, id: &str) -> Option<f32> {
        self.attributes.get(id).map(Attribute::value)
    }
    pub fn available(&self, id: &str) -> bool {
        let Some(definition) = self.catalog.upgrade(id) else {
            return false;
        };
        if self.rank(id) >= definition.max_rank {
            return false;
        }
        if definition.healing > 0.0 {
            return true;
        }
        let mut candidate = self.clone();
        candidate.apply_unchecked(id).is_ok()
            && self
                .attributes
                .iter()
                .any(|(id, value)| candidate.value(id.as_str()) != Some(value.value()))
    }
    pub fn upgrade(&mut self, id: &str) -> Result<UpgradeApplied, String> {
        if !self.available(id) {
            return Err("upgrade is unavailable".into());
        }
        let mut candidate = self.clone();
        let applied = candidate.apply_unchecked(id)?;
        *self = candidate;
        Ok(applied)
    }
    fn apply_unchecked(&mut self, id: &str) -> Result<UpgradeApplied, String> {
        let (index, definition) = self
            .catalog
            .upgrades
            .iter()
            .enumerate()
            .find(|(_, u)| u.id.as_str() == id)
            .ok_or("unknown upgrade")?;
        let definition = definition.clone();
        let rank = self
            .rank(id)
            .checked_add(1)
            .ok_or("upgrade rank overflow")?;
        if rank > definition.max_rank {
            return Err("upgrade at maximum rank".into());
        }
        for (effect_index, effect) in definition.effects.iter().enumerate() {
            self.set(
                index as u64 * 64 + effect_index as u64,
                &effect.at_rank(rank)?,
            )?;
        }
        self.ranks.insert(definition.id.clone(), rank);
        Ok(UpgradeApplied {
            id: definition.id,
            rank,
            healing: definition.healing,
        })
    }
    pub fn apply_item_modifiers(&mut self, effects: &[ModifierDefinition]) -> Result<(), String> {
        const ITEM_SOURCE: u64 = 1_000_000;
        if effects.len() > 256 {
            return Err("too many item modifiers".into());
        }
        self.catalog.validate_effects(effects)?;
        for attribute in self.attributes.values_mut() {
            attribute.remove_from(ITEM_SOURCE);
        }
        for (index, effect) in effects.iter().enumerate() {
            self.set(ITEM_SOURCE + index as u64, effect)?;
        }
        Ok(())
    }
    fn set(&mut self, source: u64, effect: &ModifierDefinition) -> Result<(), String> {
        self.attributes
            .get_mut(effect.attribute.as_str())
            .ok_or("unknown modifier attribute")?
            .set(
                source,
                StatModifier {
                    flat: effect.flat,
                    percent: effect.percent,
                    multiplier: effect.multiplier,
                },
            )?;
        Ok(())
    }
}
