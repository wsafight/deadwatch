//! Durable, one-time milestone rewards derived from settled metagame counters.
use crate::{
    content::ContentId,
    metagame::{MetaCatalog, MetaProgress, Requirement},
};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuestDefinition {
    pub id: ContentId,
    pub name: String,
    pub description: String,
    pub requirement: Requirement,
    pub credits: u64,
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
                || quest.credits == 0
            {
                return Err(format!("invalid quest: {}", quest.id));
            }
            quest.requirement.validate(meta, 0)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuestProgress {
    claimed: BTreeSet<ContentId>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuestState {
    Active,
    Ready,
    Claimed,
}
#[derive(Message, Clone)]
pub struct ClaimQuest(pub ContentId);

impl QuestProgress {
    pub fn validate(&self) -> Result<(), String> {
        if self.claimed.len() > 256 {
            Err("too many claimed quests".into())
        } else {
            Ok(())
        }
    }
    pub fn state(&self, quest: &QuestDefinition, meta: &MetaProgress) -> QuestState {
        if self.claimed.contains(&quest.id) {
            QuestState::Claimed
        } else if quest.requirement.satisfied(meta) {
            QuestState::Ready
        } else {
            QuestState::Active
        }
    }
    /// Mutates wallet and receipt together only after every validation succeeds.
    /// Persist both values atomically in the enclosing profile transaction.
    pub fn claim(
        &mut self,
        catalog: &QuestCatalog,
        meta_catalog: &MetaCatalog,
        meta: &mut MetaProgress,
        id: &ContentId,
    ) -> Result<u64, String> {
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
        if self.claimed.len() >= 256 {
            return Err("quest receipt capacity exceeded".into());
        }
        meta.grant_credits(quest.credits)?;
        self.claimed.insert(id.clone());
        Ok(quest.credits)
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
            },
        )
        .unwrap();
        assert_eq!(
            progress.claim(&catalog, &meta_catalog, &mut meta, id),
            Ok(25)
        );
        let saved = serde_json::to_string(&progress).unwrap();
        let mut restored: QuestProgress = serde_json::from_str(&saved).unwrap();
        assert!(
            restored
                .claim(&catalog, &meta_catalog, &mut meta, id)
                .is_err()
        );
        assert_eq!(meta.credits(), 30);
    }
}
