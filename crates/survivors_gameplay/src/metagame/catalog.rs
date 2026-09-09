use super::Requirement;
use crate::content::{ContentId, ModifierDefinition};
use bevy::prelude::Resource;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Resource, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MetaCatalog {
    pub version: u32,
    pub currency: ContentId,
    pub counters: Vec<ContentId>,
    pub default_loadout: ContentId,
    pub loadouts: Vec<LoadoutDefinition>,
    pub upgrades: Vec<PermanentUpgrade>,
    pub rewards: RewardDefinition,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LoadoutDefinition {
    pub id: ContentId,
    pub name: String,
    #[serde(default)]
    pub requirement: Requirement,
    #[serde(default)]
    pub effects: Vec<ModifierDefinition>,
    #[serde(default)]
    pub starting_weapons: Vec<String>,
    #[serde(default)]
    pub starting_skills: Vec<ContentId>,
    #[serde(default)]
    pub unique_ability: Option<ContentId>,
    #[serde(default)]
    pub character_skills: Vec<ContentId>,
    #[serde(default)]
    pub overdrive: Option<ContentId>,
    #[serde(default)]
    pub tags: Vec<String>,
}

impl LoadoutDefinition {
    pub fn kit_skills(&self) -> &[ContentId] {
        if self.character_skills.is_empty() {
            &self.starting_skills
        } else {
            &self.character_skills
        }
    }
    pub fn opening_skills(&self) -> &[ContentId] {
        if !self.starting_skills.is_empty() {
            &self.starting_skills
        } else {
            self.character_skills
                .first()
                .map(std::slice::from_ref)
                .unwrap_or(&[])
        }
    }
    pub fn kit_complete(&self, rank: impl Fn(&str) -> u32) -> bool {
        self.unique_ability
            .as_ref()
            .is_none_or(|id| rank(id.as_str()) >= 3)
            && self.kit_skills().iter().all(|id| rank(id.as_str()) >= 5)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PermanentUpgrade {
    pub id: ContentId,
    pub name: String,
    pub max_rank: u32,
    pub first_cost: u64,
    pub cost_increment: u64,
    #[serde(default)]
    pub requirement: Requirement,
    pub effects: Vec<ModifierDefinition>,
}
impl PermanentUpgrade {
    pub fn cost(&self, current_rank: u32) -> Option<u64> {
        if current_rank >= self.max_rank {
            return None;
        }
        self.cost_increment
            .checked_mul(u64::from(current_rank))?
            .checked_add(self.first_cost)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RewardDefinition {
    pub run_counter: ContentId,
    pub victory_counter: ContentId,
    pub metric: ContentId,
    pub units_per_credit: u64,
    pub defeat_credits: u64,
    pub victory_credits: u64,
}

impl MetaCatalog {
    pub fn loadout(&self, id: &str) -> Option<&LoadoutDefinition> {
        self.loadouts.iter().find(|d| d.id.as_str() == id)
    }
    pub fn upgrade(&self, id: &str) -> Option<&PermanentUpgrade> {
        self.upgrades.iter().find(|d| d.id.as_str() == id)
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.version != 1
            || self.loadouts.is_empty()
            || self.loadouts.len() > 1024
            || self.upgrades.len() > 1024
            || self.counters.len() > 128
        {
            return Err("unsupported or oversized metagame catalog".into());
        }
        let mut ids = BTreeSet::new();
        for id in self
            .loadouts
            .iter()
            .map(|v| &v.id)
            .chain(self.upgrades.iter().map(|v| &v.id))
        {
            if !ids.insert(id) {
                return Err(format!("duplicate content ID: {id}"));
            }
        }
        if self.counters.iter().collect::<BTreeSet<_>>().len() != self.counters.len() {
            return Err("duplicate counter".into());
        }
        let rewards = &self.rewards;
        if rewards.run_counter == rewards.victory_counter
            || rewards.metric == rewards.run_counter
            || rewards.metric == rewards.victory_counter
            || [
                &rewards.run_counter,
                &rewards.victory_counter,
                &rewards.metric,
            ]
            .into_iter()
            .any(|id| !self.counters.contains(id))
        {
            return Err("invalid reward counters or conversion".into());
        }
        if self
            .loadout(self.default_loadout.as_str())
            .is_none_or(|d| d.requirement != Requirement::Always)
        {
            return Err("default loadout must exist and be unconditional".into());
        }
        for item in &self.loadouts {
            validate_label(&item.name)?;
            item.requirement.validate(self, 0)?;
            validate_effects(&item.effects, 1)?;
            if item.starting_weapons.len() > 2
                || item.character_skills.len() > 3
                || item.starting_skills.len() > 3
                || item.tags.len() > 8
            {
                return Err(format!("invalid kit size for {}", item.id));
            }
        }
        for item in &self.upgrades {
            validate_label(&item.name)?;
            item.requirement.validate(self, 0)?;
            if !(1..=1_000_000).contains(&item.max_rank) || item.cost(item.max_rank - 1).is_none() {
                return Err(format!("invalid rank/cost for {}", item.id));
            }
            validate_effects(&item.effects, item.max_rank)?;
        }
        // Prerequisite graphs are small cold-path data; reject cycles before execution.
        let mut done = BTreeSet::new();
        let mut visiting = BTreeSet::new();
        for upgrade in &self.upgrades {
            self.visit(&upgrade.id, &mut visiting, &mut done)?;
        }
        Ok(())
    }
    fn visit<'a>(
        &'a self,
        id: &'a ContentId,
        visiting: &mut BTreeSet<&'a ContentId>,
        done: &mut BTreeSet<&'a ContentId>,
    ) -> Result<(), String> {
        if done.contains(id) {
            return Ok(());
        }
        if !visiting.insert(id) {
            return Err(format!("cyclic prerequisite at {id}"));
        }
        let mut dependencies = Vec::new();
        self.upgrade(id.as_str())
            .ok_or("unknown prerequisite")?
            .requirement
            .rank_dependencies(&mut dependencies);
        for dependency in dependencies {
            self.visit(dependency, visiting, done)?;
        }
        visiting.remove(id);
        done.insert(id);
        Ok(())
    }
}
fn validate_label(name: &str) -> Result<(), String> {
    if name.trim().is_empty() || name.len() > 256 {
        return Err("invalid content name".into());
    }
    Ok(())
}
fn validate_effects(effects: &[ModifierDefinition], rank: u32) -> Result<(), String> {
    if effects.len() > 64 {
        return Err("too many attribute effects".into());
    }
    for effect in effects {
        effect.at_rank(rank)?;
    }
    Ok(())
}
