//! Durable milestone rewards derived from settled metagame counters.
use crate::{
    content::{ContentId, ContentMigration},
    metagame::{MetaCatalog, MetaProgress, Requirement},
};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuestStage {
    pub requirement: Requirement,
    #[serde(default)]
    pub credits: u64,
    #[serde(default)]
    pub unlocks: Vec<ContentId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuestDefinition {
    pub id: ContentId,
    pub name: String,
    pub description: String,
    #[serde(default)]
    pub requirement: Requirement,
    #[serde(default)]
    pub credits: u64,
    #[serde(default)]
    pub unlocks: Vec<ContentId>,
    #[serde(default)]
    pub stages: Vec<QuestStage>,
}

impl QuestDefinition {
    pub fn resolved_stages(&self) -> Vec<QuestStage> {
        if self.stages.is_empty() {
            vec![QuestStage {
                requirement: self.requirement.clone(),
                credits: self.credits,
                unlocks: self.unlocks.clone(),
            }]
        } else {
            self.stages.clone()
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuestCatalog {
    pub quests: Vec<QuestDefinition>,
}
impl QuestCatalog {
    pub fn validate(&self, meta: &MetaCatalog) -> Result<(), String> {
        if self.quests.len() > 256 {
            return Err("quest catalog exceeds 256 entries".into());
        }
        let mut ids = BTreeSet::new();
        for quest in &self.quests {
            if !ids.insert(&quest.id)
                || quest.name.trim().is_empty()
                || quest.description.len() > 512
            {
                return Err(format!("invalid quest: {}", quest.id));
            }
            let stages = quest.resolved_stages();
            if stages.is_empty() || stages.len() > 8 {
                return Err(format!("quest stages out of range: {}", quest.id));
            }
            for stage in &stages {
                if (stage.credits == 0 && stage.unlocks.is_empty()) || stage.unlocks.len() > 16 {
                    return Err(format!("invalid quest stage: {}", quest.id));
                }
                stage.requirement.validate(meta, 0)?;
                if stage
                    .unlocks
                    .iter()
                    .any(|id| meta.loadout(id.as_str()).is_none())
                {
                    return Err(format!("quest unlocks unknown loadout: {}", quest.id));
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuestProgress {
    claimed: BTreeSet<ContentId>,
    #[serde(default)]
    completed: BTreeMap<ContentId, u32>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuestState {
    Active,
    Ready,
    Claimed,
}
#[derive(Message, Clone)]
pub struct ClaimQuest(pub ContentId);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestClaim {
    pub credits: u64,
    pub unlocks: Vec<ContentId>,
    pub stage: u32,
    pub completed: bool,
}

impl QuestProgress {
    pub fn validate(&self) -> Result<(), String> {
        if self.claimed.len() > 256 || self.completed.len() > 256 {
            Err("too many claimed quests".into())
        } else {
            Ok(())
        }
    }

    pub fn completed_stages(&self, quest: &QuestDefinition) -> u32 {
        let total = quest.resolved_stages().len() as u32;
        if self.claimed.contains(&quest.id) {
            total
        } else {
            self.completed
                .get(&quest.id)
                .copied()
                .unwrap_or(0)
                .min(total)
        }
    }

    pub fn state(&self, quest: &QuestDefinition, meta: &MetaProgress) -> QuestState {
        let stages = quest.resolved_stages();
        let done = self.completed_stages(quest) as usize;
        if done >= stages.len() {
            QuestState::Claimed
        } else if stages[done].requirement.satisfied(meta) {
            QuestState::Ready
        } else {
            QuestState::Active
        }
    }

    pub fn remap_ids(&mut self, migration: &ContentMigration) -> Result<(), String> {
        self.validate()?;
        self.claimed = migration.remap_set(std::mem::take(&mut self.claimed))?;
        self.completed = migration.remap_map(std::mem::take(&mut self.completed))?;
        self.validate()
    }

    /// Mutates wallet, grants and receipt together only after every validation succeeds.
    /// Persist those values atomically in the enclosing profile transaction.
    pub fn claim(
        &mut self,
        catalog: &QuestCatalog,
        meta_catalog: &MetaCatalog,
        meta: &mut MetaProgress,
        id: &ContentId,
    ) -> Result<QuestClaim, String> {
        self.validate()?;
        meta.validate_catalog(meta_catalog)?;
        catalog.validate(meta_catalog)?;
        let quest = catalog
            .quests
            .iter()
            .find(|q| &q.id == id)
            .ok_or("unknown quest")?;
        if self.state(quest, meta) != QuestState::Ready {
            return Err("quest is incomplete or already claimed".into());
        }
        let stages = quest.resolved_stages();
        let index = self.completed_stages(quest) as usize;
        let stage = &stages[index];
        let mut next_meta = meta.clone();
        let mut next = self.clone();
        next_meta.grant_credits(stage.credits)?;
        for unlock in &stage.unlocks {
            next_meta.grant(unlock.clone())?;
        }
        let finished = index + 1 >= stages.len();
        if finished {
            if next.claimed.len() >= 256 {
                return Err("quest receipt capacity exceeded".into());
            }
            next.claimed.insert(id.clone());
            next.completed.remove(id);
        } else {
            next.completed.insert(id.clone(), (index + 1) as u32);
        }
        *meta = next_meta;
        *self = next;
        Ok(QuestClaim {
            credits: stage.credits,
            unlocks: stage.unlocks.clone(),
            stage: (index + 1) as u32,
            completed: finished,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn duplicate_and_incomplete_claims_never_pay() {
        let meta_catalog: MetaCatalog = serde_json::from_value(serde_json::json!({
            "version":1,"currency":"credits","counters":["runs","wins","kills"],
            "default_loadout":"survivor","loadouts":[{"id":"survivor","name":"Survivor"}],"upgrades":[],
            "rewards":{"run_counter":"runs","victory_counter":"wins","metric":"kills","units_per_credit":10,"defeat_credits":5,"victory_credits":50}
        })).unwrap();
        let catalog = QuestCatalog {
            quests: vec![QuestDefinition {
                id: "first_run".parse().unwrap(),
                name: "First run".into(),
                description: String::new(),
                requirement: Requirement::Counter {
                    id: "runs".parse().unwrap(),
                    at_least: 1,
                },
                credits: 25,
                unlocks: vec![],
                stages: vec![],
            }],
        };
        let mut progress = QuestProgress::default();
        let mut meta = MetaProgress::new("survivor".parse().unwrap());
        let id = &catalog.quests[0].id;
        assert!(
            progress
                .claim(&catalog, &meta_catalog, &mut meta, id)
                .is_err()
        );
        let run = meta.reserve_run().unwrap();
        meta.settle(
            &meta_catalog,
            run,
            &crate::metagame::RunOutcome {
                won: false,
                metrics: default(),
                gold: 0,
            },
        )
        .unwrap();
        let claimed = progress
            .claim(&catalog, &meta_catalog, &mut meta, id)
            .unwrap();
        assert_eq!(claimed.credits, 25);
        assert!(claimed.completed);
        let saved = serde_json::to_string(&progress).unwrap();
        let mut restored: QuestProgress = serde_json::from_str(&saved).unwrap();
        assert!(
            restored
                .claim(&catalog, &meta_catalog, &mut meta, id)
                .is_err()
        );
        assert_eq!(meta.credits(), 30);
    }

    #[test]
    fn multi_stage_claims_grant_unlocks_without_paying_twice() {
        let meta_catalog: MetaCatalog = serde_json::from_value(serde_json::json!({
            "version":1,"currency":"credits","counters":["runs","wins","kills"],
            "default_loadout":"survivor",
            "loadouts":[
                {"id":"survivor","name":"Survivor"},
                {"id":"hero","name":"Hero","requirement":{"Counter":{"id":"wins","at_least":99}}}
            ],
            "upgrades":[],
            "rewards":{"run_counter":"runs","victory_counter":"wins","metric":"kills","units_per_credit":10,"defeat_credits":5,"victory_credits":50}
        })).unwrap();
        let id: ContentId = "campaign".parse().unwrap();
        let catalog = QuestCatalog {
            quests: vec![QuestDefinition {
                id: id.clone(),
                name: "Campaign".into(),
                description: String::new(),
                requirement: Requirement::Always,
                credits: 0,
                unlocks: vec![],
                stages: vec![
                    QuestStage {
                        requirement: Requirement::Counter {
                            id: "runs".parse().unwrap(),
                            at_least: 1,
                        },
                        credits: 10,
                        unlocks: vec![],
                    },
                    QuestStage {
                        requirement: Requirement::Counter {
                            id: "wins".parse().unwrap(),
                            at_least: 1,
                        },
                        credits: 15,
                        unlocks: vec!["hero".parse().unwrap()],
                    },
                ],
            }],
        };
        catalog.validate(&meta_catalog).unwrap();
        let mut progress = QuestProgress::default();
        let mut meta = MetaProgress::new("survivor".parse().unwrap());
        let run = meta.reserve_run().unwrap();
        meta.settle(
            &meta_catalog,
            run,
            &crate::metagame::RunOutcome {
                won: false,
                metrics: default(),
                gold: 0,
            },
        )
        .unwrap();
        let first = progress
            .claim(&catalog, &meta_catalog, &mut meta, &id)
            .unwrap();
        assert_eq!(first.stage, 1);
        assert!(!first.completed);
        assert!(!meta.unlocked(&meta_catalog, "hero"));
        assert!(
            progress
                .claim(&catalog, &meta_catalog, &mut meta, &id)
                .is_err()
        );
        let win = meta.reserve_run().unwrap();
        meta.settle(
            &meta_catalog,
            win,
            &crate::metagame::RunOutcome {
                won: true,
                metrics: default(),
                gold: 0,
            },
        )
        .unwrap();
        let second = progress
            .claim(&catalog, &meta_catalog, &mut meta, &id)
            .unwrap();
        assert!(second.completed);
        assert_eq!(second.unlocks[0].as_str(), "hero");
        assert!(meta.unlocked(&meta_catalog, "hero"));
        assert_eq!(meta.credits(), 5 + 10 + 50 + 15);
        assert!(
            progress
                .claim(&catalog, &meta_catalog, &mut meta, &id)
                .is_err()
        );
    }
}
