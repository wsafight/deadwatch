use super::{SkillCatalog, SkillEffect, SkillLevel, SkillRole, SkillTrigger};
use crate::content::ContentId;
use bevy::prelude::*;

#[derive(Debug, Clone)]
pub struct SkillSlot {
    /// Index into the synchronized catalog, independent of learned-slot compaction.
    pub catalog_index: usize,
    pub id: ContentId,
    pub name: String,
    pub rank: u32,
    pub level: SkillLevel,
    pub trigger: SkillTrigger,
    remaining: f32,
}
impl SkillSlot {
    pub fn remaining(&self) -> f32 {
        self.remaining
    }
    pub fn tick(&mut self, delta: f32) {
        if delta.is_finite() && delta > 0.0 {
            self.remaining = (self.remaining - delta).max(0.0);
        }
    }
    pub fn ready(&self) -> bool {
        self.remaining <= 0.0
    }
    pub fn trigger(&mut self, cast: bool) {
        self.remaining = if cast { self.level.cooldown } else { 0.1 };
    }
}
#[derive(Component, Debug, Default)]
#[require(crate::combat::Barrier)]
pub struct SkillBook {
    slots: Vec<SkillSlot>,
}
impl SkillBook {
    pub fn slots(&self) -> &[SkillSlot] {
        &self.slots
    }
    pub fn slots_mut(&mut self) -> &mut [SkillSlot] {
        &mut self.slots
    }
    /// Sync only when the host's build changes; preserve cooldowns across upgrades.
    pub fn synchronize(
        &mut self,
        catalog: &SkillCatalog,
        rank: impl Fn(&str) -> u32,
        haste: f32,
        range: f32,
    ) -> Result<(), String> {
        catalog.validate()?;
        if !haste.is_finite() || !(0.001..=1000.0).contains(&haste) {
            return Err("invalid skill haste".into());
        }
        if !range.is_finite() || !(0.1..=10.0).contains(&range) {
            return Err("invalid skill range".into());
        }
        let mut next = Vec::with_capacity(catalog.skills.len());
        for (catalog_index, definition) in catalog.skills.iter().enumerate() {
            if definition.role != SkillRole::Active {
                continue;
            }
            let rank = rank(definition.id.as_str()).min(definition.levels.len() as u32);
            if rank == 0 {
                continue;
            }
            let mut level = definition.levels[rank as usize - 1];
            level.cooldown = (level.cooldown * haste).clamp(0.25, 60.0);
            level.effect = level.effect.scale_range(range);
            let remaining = self
                .slots
                .iter()
                .find(|s| s.id == definition.id)
                .map_or(0.0, |s| s.remaining.min(level.cooldown));
            next.push(SkillSlot {
                catalog_index,
                id: definition.id.clone(),
                name: definition.name.clone(),
                rank,
                level,
                trigger: definition.trigger,
                remaining,
            });
        }
        self.slots = next;
        Ok(())
    }
    pub fn barrier_capacity(&self) -> f32 {
        self.slots
            .iter()
            .filter_map(|s| match s.level.effect {
                SkillEffect::Barrier { capacity } => Some(capacity),
                SkillEffect::Composed {
                    visual: super::SkillKind::Barrier,
                    payload,
                    ..
                } => Some(payload.damage),
                _ => None,
            })
            .fold(0.0, f32::max)
    }
}
