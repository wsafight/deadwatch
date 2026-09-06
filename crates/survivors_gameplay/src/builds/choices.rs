use crate::content::ContentId;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use survivors_core::RunRng;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum UpgradeChoice {
    Passive(ContentId),
    Weapon(ContentId),
}

#[derive(Message, Debug, Clone)]
pub struct ChooseUpgrade {
    pub revision: u64,
    pub choice: UpgradeChoice,
}
#[derive(Message, Debug, Clone)]
pub struct UpgradeResponse {
    pub request: ChooseUpgrade,
    pub result: Result<(), String>,
}
#[derive(Resource, Debug, Default)]
pub struct UpgradeOffer {
    revision: u64,
    options: Vec<UpgradeChoice>,
}
impl UpgradeOffer {
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn options(&self) -> &[UpgradeChoice] {
        &self.options
    }
    pub fn accepts(&self, request: &ChooseUpgrade) -> bool {
        request.revision == self.revision && self.options.contains(&request.choice)
    }
    pub fn roll(
        &mut self,
        candidates: impl IntoIterator<Item = UpgradeChoice>,
        count: usize,
        rng: &mut RunRng,
    ) -> Result<(), String> {
        if count > 32 {
            return Err("choice count exceeds 32".into());
        }
        let revision = self
            .revision
            .checked_add(1)
            .ok_or("choice revision exhausted")?;
        let mut candidates = Vec::from_iter(candidates.into_iter().take(4097));
        if candidates.len() > 4096 {
            return Err("too many upgrade candidates".into());
        }
        let mut seen = BTreeSet::new();
        candidates.retain(|choice| seen.insert(choice.clone()));
        let count = count.min(candidates.len());
        for index in 0..count {
            let selected = index + rng.index(candidates.len() - index);
            candidates.swap(index, selected);
        }
        candidates.truncate(count);
        self.revision = revision;
        self.options = candidates;
        Ok(())
    }
    pub fn clear(&mut self) -> Result<(), String> {
        self.revision = self
            .revision
            .checked_add(1)
            .ok_or("choice revision exhausted")?;
        self.options.clear();
        Ok(())
    }
}
pub struct BuildsPlugin;
impl Plugin for BuildsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<UpgradeOffer>()
            .add_message::<ChooseUpgrade>()
            .add_message::<UpgradeResponse>();
    }
}
