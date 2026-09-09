use super::{MetaCatalog, MetaProgress};
use crate::content::ContentId;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Requirement {
    #[default]
    Always,
    Counter {
        id: ContentId,
        at_least: u64,
    },
    Rank {
        id: ContentId,
        at_least: u32,
    },
    Mastery {
        id: ContentId,
        at_least: u32,
    },
    All(Vec<Requirement>),
    Any(Vec<Requirement>),
}
impl Requirement {
    pub fn satisfied(&self, progress: &MetaProgress) -> bool {
        self.evaluate(progress, 0)
    }
    fn evaluate(&self, progress: &MetaProgress, depth: usize) -> bool {
        if depth > 16 {
            return false;
        }
        match self {
            Self::Always => true,
            Self::Counter { id, at_least } => progress.counter(id.as_str()) >= *at_least,
            Self::Rank { id, at_least } => progress.rank(id.as_str()) >= *at_least,
            Self::Mastery { id, at_least } => progress.mastery(id.as_str()) >= *at_least,
            Self::All(items) => items.iter().all(|r| r.evaluate(progress, depth + 1)),
            Self::Any(items) => items.iter().any(|r| r.evaluate(progress, depth + 1)),
        }
    }
    pub fn validate(&self, catalog: &MetaCatalog, depth: usize) -> Result<(), String> {
        self.validate_bounded(catalog, depth, &mut 1024)
    }
    fn validate_bounded(
        &self,
        catalog: &MetaCatalog,
        depth: usize,
        budget: &mut usize,
    ) -> Result<(), String> {
        if depth > 16 {
            return Err("requirement nesting exceeds 16".into());
        }
        *budget = budget
            .checked_sub(1)
            .ok_or("requirement exceeds 1024 nodes")?;
        match self {
            Self::Always => Ok(()),
            Self::Counter { id, at_least } => {
                if *at_least == 0 || !catalog.counters.contains(id) {
                    return Err(format!("invalid counter requirement: {id}"));
                }
                Ok(())
            }
            Self::Rank { id, at_least } => {
                if *at_least == 0
                    || catalog
                        .upgrade(id.as_str())
                        .is_none_or(|u| *at_least > u.max_rank)
                {
                    return Err(format!("invalid rank requirement: {id}"));
                }
                Ok(())
            }
            Self::Mastery { id, at_least } => {
                if *at_least == 0 || *at_least > 10 || catalog.loadout(id.as_str()).is_none() {
                    return Err(format!("invalid mastery requirement: {id}"));
                }
                Ok(())
            }
            Self::All(items) | Self::Any(items) => {
                if items.is_empty() || items.len() > 32 {
                    return Err("invalid requirement group".into());
                }
                for item in items {
                    item.validate_bounded(catalog, depth + 1, budget)?;
                }
                Ok(())
            }
        }
    }
    pub(super) fn rank_dependencies<'a>(&'a self, result: &mut Vec<&'a ContentId>) {
        match self {
            Self::Rank { id, .. } => result.push(id),
            Self::All(items) | Self::Any(items) => {
                for item in items {
                    item.rank_dependencies(result);
                }
            }
            _ => {}
        }
    }
}
