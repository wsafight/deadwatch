use super::{SkillCatalog, SkillLevel, SkillRole};
use crate::content::ContentId;

#[derive(bevy::prelude::Resource, Debug, Clone, Default)]
pub struct Overdrive {
    pub id: Option<ContentId>,
    pub name: String,
    pub level: Option<SkillLevel>,
    pub energy: f32,
    pub stored: u32,
    pub busy: f32,
    pub whiteout: f32,
    pub bulwark: f32,
    pub pending_heal: f32,
}

impl Overdrive {
    pub fn from_catalog(catalog: &SkillCatalog, id: Option<&ContentId>) -> Self {
        let Some(id) = id else {
            return Self::default();
        };
        let Some(definition) = catalog
            .skills
            .iter()
            .find(|s| s.id == *id && s.role == SkillRole::Overdrive)
        else {
            return Self::default();
        };
        Self {
            id: Some(id.clone()),
            name: definition.name.clone(),
            level: definition.levels.first().copied(),
            energy: 0.0,
            stored: 0,
            busy: 0.0,
            whiteout: 0.0,
            bulwark: 0.0,
            pending_heal: 0.0,
        }
    }
    pub fn capacity(cascade: u32) -> u32 {
        match cascade {
            0..=2 => 1,
            3 | 4 => 2,
            _ => 3,
        }
    }
    pub fn tick(&mut self, delta: f32) {
        if delta.is_finite() && delta > 0.0 {
            self.busy = (self.busy - delta).max(0.0);
            self.whiteout = (self.whiteout - delta).max(0.0);
            self.bulwark = (self.bulwark - delta).max(0.0);
        }
    }
    pub fn charge(&mut self, amount: f32, cascade: u32, firing: bool) {
        if amount <= 0.0 || !amount.is_finite() {
            return;
        }
        if firing && cascade == 0 {
            return;
        }
        let mut gain = amount;
        if firing && cascade >= 2 {
            gain *= 1.08;
        }
        self.energy = (self.energy + gain).max(0.0);
        let cap = Self::capacity(cascade);
        while self.energy >= 1.0 && self.stored < cap {
            self.energy -= 1.0;
            self.stored += 1;
        }
        if self.stored >= cap {
            let keep = if cascade >= 4 { 0.5 } else { 0.0 };
            self.energy = if keep > 0.0 {
                (self.energy * keep).min(0.999)
            } else {
                0.0
            };
        }
    }
    pub fn ready(&self) -> bool {
        self.stored > 0 && self.busy <= 0.0 && self.level.is_some()
    }
    pub fn fire(&mut self) -> Option<SkillLevel> {
        if !self.ready() {
            return None;
        }
        self.stored -= 1;
        self.busy = 1.2;
        self.level
    }
    #[must_use]
    pub fn bars(&self, cascade: u32) -> (u32, u32, f32) {
        (
            self.stored,
            Self::capacity(cascade),
            self.energy.clamp(0.0, 1.0),
        )
    }
}
