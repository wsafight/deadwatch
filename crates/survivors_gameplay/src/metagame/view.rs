use super::{MetaCatalog, MetaProgress, Requirement, UpgradeView};
use crate::content::ContentId;
use bevy::prelude::Resource;
use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub struct LoadoutView {
    pub id: ContentId,
    pub name: String,
    pub unlocked: bool,
    pub requirement: Requirement,
}
/// Host-refreshed projection. Rebuild on profile/catalog changes, not every UI frame.
#[derive(Resource, Debug, Clone)]
pub struct MetaView {
    pub credits: u64,
    pub selected: ContentId,
    pub counters: BTreeMap<ContentId, u64>,
    pub loadouts: BTreeMap<ContentId, LoadoutView>,
    pub upgrades: BTreeMap<ContentId, UpgradeView>,
}
impl MetaView {
    pub fn new(progress: &MetaProgress, catalog: &MetaCatalog) -> Self {
        Self {
            credits: progress.credits(),
            selected: progress.selected().clone(),
            counters: catalog
                .counters
                .iter()
                .map(|id| (id.clone(), progress.counter(id.as_str())))
                .collect(),
            loadouts: catalog
                .loadouts
                .iter()
                .map(|d| {
                    (
                        d.id.clone(),
                        LoadoutView {
                            id: d.id.clone(),
                            name: d.name.clone(),
                            unlocked: progress.unlocked(catalog, d.id.as_str()),
                            requirement: d.requirement.clone(),
                        },
                    )
                })
                .collect(),
            upgrades: progress
                .upgrades(catalog)
                .into_iter()
                .map(|v| (v.id.clone(), v))
                .collect(),
        }
    }
}
