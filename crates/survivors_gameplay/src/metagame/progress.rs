use super::{MetaCatalog, MetaRequest};
use crate::content::{ContentId, ContentMigration, ModifierDefinition};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MetaProgress {
    credits: u64,
    ranks: BTreeMap<ContentId, u32>,
    counters: BTreeMap<ContentId, u64>,
    selected: ContentId,
    issued_run: u64,
    settled_run: u64,
    #[serde(default)]
    grants: BTreeSet<ContentId>,
    #[serde(default)]
    mastery: BTreeMap<ContentId, u32>,
    #[serde(default)]
    items: ItemProgress,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemProgress {
    #[serde(default)]
    pub unlocked: BTreeSet<ContentId>,
    #[serde(default)]
    pub starting: Vec<ContentId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MetaChange {
    Purchased { id: ContentId, rank: u32, cost: u64 },
    Selected(ContentId),
    ItemsChanged,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunOutcome {
    pub won: bool,
    pub metrics: BTreeMap<ContentId, u64>,
    pub gold: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settlement {
    pub run: u64,
    pub credits: u64,
    pub newly_unlocked: Vec<ContentId>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RunLoadout {
    pub selected: ContentId,
    pub effects: Vec<ModifierDefinition>,
    pub mastery: u32,
    pub rerolls: u32,
    pub cascade: u32,
    pub pockets: u32,
    pub starting_items: Vec<ContentId>,
}

#[derive(Debug, Clone)]
pub struct UpgradeView {
    pub id: ContentId,
    pub name: String,
    pub rank: u32,
    pub max_rank: u32,
    pub next_cost: Option<u64>,
    pub unlocked: bool,
    pub affordable: bool,
}

impl MetaProgress {
    pub fn new(selected: ContentId) -> Self {
        Self {
            credits: 0,
            ranks: BTreeMap::new(),
            counters: BTreeMap::new(),
            selected,
            issued_run: 0,
            settled_run: 0,
            grants: BTreeSet::new(),
            mastery: BTreeMap::new(),
            items: ItemProgress::default(),
        }
    }
    pub fn mastery(&self, id: &str) -> u32 {
        self.mastery.get(id).copied().unwrap_or(0)
    }
    pub fn items(&self) -> &ItemProgress {
        &self.items
    }
    pub fn unlock_item(&mut self, id: ContentId) -> Result<(), String> {
        self.validate()?;
        if self.items.unlocked.len() >= 1024 && !self.items.unlocked.contains(&id) {
            return Err("item collection capacity exceeded".into());
        }
        self.items.unlocked.insert(id);
        Ok(())
    }
    pub fn credits(&self) -> u64 {
        self.credits
    }
    /// Hosts must authorize rewards and persist their receipt in the same transaction.
    pub fn grant_credits(&mut self, amount: u64) -> Result<(), String> {
        self.credits = self.credits.checked_add(amount).ok_or("wallet overflow")?;
        Ok(())
    }
    pub fn selected(&self) -> &ContentId {
        &self.selected
    }
    pub fn rank(&self, id: &str) -> u32 {
        self.ranks.get(id).copied().unwrap_or(0)
    }
    pub fn counter(&self, id: &str) -> u64 {
        self.counters.get(id).copied().unwrap_or(0)
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.settled_run > self.issued_run
            || self.ranks.len() > 1024
            || self.counters.len() > 128
            || self.grants.len() > 1024
            || self.mastery.len() > 1024
            || self.items.unlocked.len() > 1024
            || self.items.starting.len() > 3
            || self.ranks.values().any(|rank| *rank > 1_000_000)
            || self.mastery.values().any(|rank| *rank > 10)
        {
            return Err("invalid metagame progress".into());
        }
        Ok(())
    }

    /// Applies explicit aliases to owned IDs. Unknown keys are kept; collisions fail.
    pub fn remap_ids(&mut self, migration: &ContentMigration) -> Result<(), String> {
        self.validate()?;
        self.ranks = migration.remap_map(std::mem::take(&mut self.ranks))?;
        self.counters = migration.remap_map(std::mem::take(&mut self.counters))?;
        self.grants = migration.remap_set(std::mem::take(&mut self.grants))?;
        self.mastery = migration.remap_map(std::mem::take(&mut self.mastery))?;
        self.items.unlocked = migration.remap_set(std::mem::take(&mut self.items.unlocked))?;
        let mut starting = Vec::new();
        for id in std::mem::take(&mut self.items.starting) {
            let next = migration.remap(&id);
            if !starting.contains(&next) {
                starting.push(next);
            }
        }
        self.items.starting = starting;
        self.selected = migration.remap(&self.selected);
        self.validate()
    }

    /// Records a durable content grant. Hosts persist this in the same profile transaction.
    pub fn grant(&mut self, id: ContentId) -> Result<(), String> {
        self.validate()?;
        if self.grants.len() >= 1024 && !self.grants.contains(&id) {
            return Err("unlock grant capacity exceeded".into());
        }
        self.grants.insert(id);
        Ok(())
    }

    pub fn granted(&self, id: &str) -> bool {
        self.grants.contains(id)
    }
    /// Catalog changes do not silently delete or clamp owned progress.
    pub fn validate_catalog(&self, catalog: &MetaCatalog) -> Result<(), String> {
        self.validate()?;
        catalog.validate()?;
        if self.counter(catalog.rewards.victory_counter.as_str())
            > self.counter(catalog.rewards.run_counter.as_str())
        {
            return Err("victory counter exceeds completed runs".into());
        }
        if self.ranks.iter().any(|(id, rank)| {
            catalog
                .upgrade(id.as_str())
                .is_none_or(|d| *rank > d.max_rank)
        }) || self
            .counters
            .keys()
            .any(|id| !catalog.counters.contains(id))
            || !self.unlocked(catalog, self.selected.as_str())
        {
            return Err(
                "profile and catalog are incompatible; an explicit migration is required".into(),
            );
        }
        Ok(())
    }
    pub fn unlocked(&self, catalog: &MetaCatalog, id: &str) -> bool {
        catalog
            .loadout(id)
            .is_some_and(|d| d.requirement.satisfied(self) || self.grants.contains(&d.id))
    }
    pub fn upgrades(&self, catalog: &MetaCatalog) -> Vec<UpgradeView> {
        catalog
            .upgrades
            .iter()
            .map(|d| {
                let rank = self.rank(d.id.as_str());
                let next_cost = d.cost(rank);
                let unlocked = d.requirement.satisfied(self);
                UpgradeView {
                    id: d.id.clone(),
                    name: d.name.clone(),
                    rank,
                    max_rank: d.max_rank,
                    next_cost,
                    unlocked,
                    affordable: unlocked && next_cost.is_some_and(|c| c <= self.credits),
                }
            })
            .collect()
    }
    pub fn apply(
        &mut self,
        catalog: &MetaCatalog,
        request: &MetaRequest,
    ) -> Result<MetaChange, String> {
        self.validate_catalog(catalog)?;
        match request {
            MetaRequest::Select(id) => {
                if !self.unlocked(catalog, id.as_str()) {
                    return Err("loadout is unknown or locked".into());
                }
                self.selected = id.clone();
                Ok(MetaChange::Selected(id.clone()))
            }
            MetaRequest::Purchase(id) => {
                let definition = catalog.upgrade(id.as_str()).ok_or("unknown upgrade")?;
                if !definition.requirement.satisfied(self) {
                    return Err("upgrade prerequisites are not met".into());
                }
                let rank = self.rank(id.as_str());
                let cost = definition
                    .cost(rank)
                    .ok_or("upgrade is already at maximum rank")?;
                let credits = self
                    .credits
                    .checked_sub(cost)
                    .ok_or("insufficient credits")?;
                self.ranks.insert(id.clone(), rank + 1);
                self.credits = credits;
                Ok(MetaChange::Purchased {
                    id: id.clone(),
                    rank: rank + 1,
                    cost,
                })
            }
            MetaRequest::PinItem(id) => {
                if self.items.starting.iter().any(|item| item == id) {
                    return Ok(MetaChange::ItemsChanged);
                }
                if self.items.starting.len() >= 3 {
                    return Err("starting item slots are full".into());
                }
                if !self.items.unlocked.contains(id) {
                    return Err("item is locked".into());
                }
                self.items.starting.push(id.clone());
                Ok(MetaChange::ItemsChanged)
            }
            MetaRequest::UnpinItem(id) => {
                self.items.starting.retain(|item| item != id);
                Ok(MetaChange::ItemsChanged)
            }
        }
    }
    /// Persist this reservation before starting a rewarded run. Older unfinished runs expire.
    pub fn reserve_run(&mut self) -> Result<u64, String> {
        self.issued_run = self
            .issued_run
            .checked_add(1)
            .ok_or("run sequence exhausted")?;
        Ok(self.issued_run)
    }
    /// Single active run, monotonic durable watermark, no unbounded receipt history.
    pub fn settle(
        &mut self,
        catalog: &MetaCatalog,
        run: u64,
        outcome: &RunOutcome,
    ) -> Result<Settlement, String> {
        self.validate_catalog(catalog)?;
        if run == 0 || run != self.issued_run || run <= self.settled_run {
            return Err("run is unknown, superseded or already settled".into());
        }
        let rewards = &catalog.rewards;
        if outcome.metrics.keys().any(|id| {
            !catalog.counters.contains(id)
                || id == &rewards.run_counter
                || id == &rewards.victory_counter
        }) {
            return Err("invalid outcome metric".into());
        }
        let mut candidate = self.clone();
        let converted = outcome
            .metrics
            .get(&rewards.metric)
            .copied()
            .unwrap_or(0)
            .checked_div(rewards.units_per_credit)
            .unwrap_or(outcome.gold);
        let credits = converted
            .checked_add(if outcome.won {
                rewards.victory_credits
            } else {
                rewards.defeat_credits
            })
            .ok_or("reward overflow")?;
        candidate.credits = candidate
            .credits
            .checked_add(credits)
            .ok_or("wallet overflow")?;
        for (id, value) in &outcome.metrics {
            candidate.increment(id, *value)?;
        }
        candidate.increment(&rewards.run_counter, 1)?;
        if outcome.won {
            candidate.increment(&rewards.victory_counter, 1)?;
        }
        candidate.settled_run = run;
        let mastery_gain = 1u32.saturating_add(if outcome.won { 2 } else { 0 });
        let mastery = candidate
            .mastery
            .get(&candidate.selected)
            .copied()
            .unwrap_or(0)
            .saturating_add(mastery_gain)
            .min(10);
        candidate
            .mastery
            .insert(candidate.selected.clone(), mastery);
        let newly_unlocked = catalog
            .loadouts
            .iter()
            .filter(|d| {
                !self.unlocked(catalog, d.id.as_str()) && candidate.unlocked(catalog, d.id.as_str())
            })
            .map(|d| d.id.clone())
            .collect();
        *self = candidate;
        Ok(Settlement {
            run,
            credits,
            newly_unlocked,
        })
    }
    fn increment(&mut self, id: &ContentId, value: u64) -> Result<(), String> {
        let next = self
            .counter(id.as_str())
            .checked_add(value)
            .ok_or("counter overflow")?;
        self.counters.insert(id.clone(), next);
        Ok(())
    }
    pub fn snapshot(&self, catalog: &MetaCatalog) -> Result<RunLoadout, String> {
        self.validate_catalog(catalog)?;
        let mut effects = catalog
            .loadout(self.selected.as_str())
            .ok_or("unknown loadout")?
            .effects
            .clone();
        for upgrade in &catalog.upgrades {
            let rank = self.rank(upgrade.id.as_str());
            if rank > 0 {
                for effect in &upgrade.effects {
                    effects.push(effect.at_rank(rank)?);
                }
            }
        }
        Ok(RunLoadout {
            selected: self.selected.clone(),
            effects,
            mastery: self.mastery(self.selected.as_str()),
            rerolls: self.rank("reroll"),
            cascade: self.rank("cascade"),
            pockets: self.rank("pockets"),
            starting_items: self.items.starting.clone(),
        })
    }
}
