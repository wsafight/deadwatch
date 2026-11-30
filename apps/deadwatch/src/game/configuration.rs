use std::path::Path;

use bevy::prelude::*;
use survivors_core::{
    ConfigData, ConfigStore, RonConfigChanged, RonConfigLoadFailed, RonConfigWatchPlugin,
    RonConfigWatchSet, parse_config,
};

use super::framework::FrameworkConfig;
use super::{GameplayConfig, Player, WeaponCatalog};

#[cfg(test)]
mod tests;

pub(super) struct ConfigurationPlugin;

#[derive(Resource, Default)]
pub(crate) struct PendingConfig {
    pub(crate) gameplay: Option<GameplayConfig>,
    pub(crate) weapons: Option<WeaponCatalog>,
    pub(crate) framework: Option<FrameworkConfig>,
}

impl Plugin for ConfigurationPlugin {
    fn build(&self, app: &mut App) {
        let root = crate::asset_directory();
        app.insert_resource(initial::<GameplayConfig>(
            Path::new(&root).join("config/gameplay.ron"),
        ))
        .insert_resource(initial::<WeaponCatalog>(
            Path::new(&root).join("config/weapons.ron"),
        ))
        .insert_resource(initial::<FrameworkConfig>(
            Path::new(&root).join("config/framework.ron"),
        ))
        .init_resource::<PendingConfig>()
        .add_plugins((
            RonConfigWatchPlugin::<GameplayConfig>::new("config/gameplay.ron"),
            RonConfigWatchPlugin::<WeaponCatalog>::new("config/weapons.ron"),
            RonConfigWatchPlugin::<FrameworkConfig>::new("config/framework.ron"),
        ))
        .add_systems(
            PreUpdate,
            (
                update_gameplay_config,
                update_weapon_config,
                update_framework_config,
                report_failures::<GameplayConfig>,
                report_failures::<WeaponCatalog>,
                report_failures::<FrameworkConfig>,
            )
                .after(RonConfigWatchSet),
        );
        let content = super::authoring::Content {
            gameplay: app.world().resource::<GameplayConfig>().clone(),
            weapons: app.world().resource::<WeaponCatalog>().clone(),
            framework: app.world().resource::<FrameworkConfig>().clone(),
        };
        if let Err(error) = content.validate() {
            warn!("Configuration bundle rejected: {error}; using bundled defaults");
            app.insert_resource(GameplayConfig::default())
                .insert_resource(WeaponCatalog::default())
                .insert_resource(FrameworkConfig::default());
        }
    }
}

fn initial<T: ConfigData + Default>(path: impl AsRef<Path>) -> T {
    match std::fs::read(path.as_ref()).and_then(|bytes| parse_config(&bytes)) {
        Ok(config) => config,
        Err(error) => {
            warn!(
                "{}: {error}; using bundled defaults",
                path.as_ref().display()
            );
            T::default()
        }
    }
}

fn update_gameplay_config(
    session: Option<Res<super::replay::ReplaySession>>,
    benchmark: Option<Res<crate::diagnostics::Benchmark>>,
    mut events: MessageReader<RonConfigChanged<GameplayConfig>>,
    mut active: ResMut<GameplayConfig>,
    mut pending: ResMut<PendingConfig>,
) {
    let candidate = events.read().last().map(|event| event.0.clone());
    if session.is_some_and(|s| s.replay.is_some()) || benchmark.is_some_and(|b| b.0.is_some()) {
        return;
    }
    let Some(candidate) = candidate else {
        return;
    };
    queue_snapshot(
        &mut *active,
        &mut pending.gameplay,
        &candidate,
        "gameplay.ron",
        |live, next| live.apply_live_values(next),
    );
}

fn update_weapon_config(
    session: Option<Res<super::replay::ReplaySession>>,
    benchmark: Option<Res<crate::diagnostics::Benchmark>>,
    mut events: MessageReader<RonConfigChanged<WeaponCatalog>>,
    mut active: ResMut<WeaponCatalog>,
    mut pending: ResMut<PendingConfig>,
) {
    let candidate = events.read().last().map(|event| event.0.clone());
    if session.is_some_and(|s| s.replay.is_some()) || benchmark.is_some_and(|b| b.0.is_some()) {
        return;
    }
    let Some(candidate) = candidate else {
        return;
    };
    queue_snapshot(
        &mut *active,
        &mut pending.weapons,
        &candidate,
        "weapons.ron",
        |live, next| live.apply_live_values(next),
    );
}

fn update_framework_config(
    session: Option<Res<super::replay::ReplaySession>>,
    benchmark: Option<Res<crate::diagnostics::Benchmark>>,
    mut events: MessageReader<RonConfigChanged<FrameworkConfig>>,
    active: Res<FrameworkConfig>,
    mut pending: ResMut<PendingConfig>,
) {
    let candidate = events.read().last().map(|event| event.0.clone());
    if session.is_some_and(|s| s.replay.is_some()) || benchmark.is_some_and(|b| b.0.is_some()) {
        return;
    }
    if let Some(candidate) = candidate {
        let mut store = ConfigStore::from_parts(active.clone(), None);
        if store.stage(candidate).ok() == Some(true) {
            pending.framework = store.into_pending();
        } else {
            pending.framework = None;
        }
    }
}

pub(crate) fn apply_pending_config(
    players: Query<(), With<Player>>,
    mut gameplay: ResMut<GameplayConfig>,
    mut weapons: ResMut<WeaponCatalog>,
    mut framework: ResMut<FrameworkConfig>,
    mut profile: ResMut<super::profile::Profile>,
    mut pending: ResMut<PendingConfig>,
) {
    // Resuming from pause/level-up also enters Playing; only a new run may change structure.
    if !players.is_empty() {
        return;
    }
    if pending.gameplay.is_none() && pending.weapons.is_none() && pending.framework.is_none() {
        return;
    }
    let mut gameplay_store = ConfigStore::from_parts(gameplay.clone(), pending.gameplay.take());
    let mut weapons_store = ConfigStore::from_parts(weapons.clone(), pending.weapons.take());
    let mut framework_store = ConfigStore::from_parts(framework.clone(), pending.framework.take());
    let changes_framework = framework_store.pending().is_some();
    let candidate = super::authoring::Content {
        gameplay: gameplay_store.proposed().clone(),
        weapons: weapons_store.proposed().clone(),
        framework: framework_store.proposed().clone(),
    };
    let valid = candidate.validate().and_then(|()| {
        if !changes_framework {
            return Ok(());
        }
        if candidate.framework.migration.is_empty() {
            profile
                .data()
                .progress
                .validate_catalog(&candidate.framework.metagame)
        } else {
            profile.transact(|data| {
                data.progress.remap_ids(&candidate.framework.migration)?;
                data.quests.remap_ids(&candidate.framework.migration)?;
                data.progress
                    .validate_catalog(&candidate.framework.metagame)
            })
        }
    });
    match valid {
        Ok(()) => {
            gameplay_store.commit();
            weapons_store.commit();
            framework_store.commit();
            *gameplay = gameplay_store.into_current();
            *weapons = weapons_store.into_current();
            *framework = framework_store.into_current();
            info!("Pending configuration bundle applied to new run");
        }
        Err(error) => {
            warn!("Pending configuration bundle rejected: {error}");
            profile.report(error);
        }
    }
}

fn queue_snapshot<T: ConfigData + Clone + PartialEq>(
    active: &mut T,
    pending: &mut Option<T>,
    candidate: &T,
    label: &str,
    merge: impl FnOnce(&mut T, &T),
) {
    let mut store = ConfigStore::from_parts(active.clone(), None);
    if let Err(error) = store.transact(|live| {
        merge(live, candidate);
        Ok(())
    }) {
        warn!("{label}: live-value merge rejected: {error}");
    }
    if store.current() != &*active {
        *active = store.current().clone();
        info!("{label}: live values applied; existing entities retain their spawn stats");
    }
    match store.stage(candidate.clone()) {
        Ok(true) => {
            *pending = store.into_pending();
            info!("{label}: structural changes queued for next run");
        }
        Ok(false) => *pending = None,
        Err(error) => warn!("{label}: structural snapshot rejected: {error}"),
    }
}

fn report_failures<T: ConfigData>(mut failures: MessageReader<RonConfigLoadFailed<T>>) {
    for failure in failures.read() {
        warn!(
            "{}: configuration rejected; keeping last valid snapshot: {}",
            failure.path, failure.error
        );
    }
}
