use std::path::Path;

use bevy::asset::AssetLoadFailedEvent;
use bevy::prelude::*;
use survivors_core::{ConfigData, ConfigStore, RonConfig, RonConfigPlugin, parse_config};

use super::framework::FrameworkConfig;
use super::{GameplayConfig, Player, WeaponCatalog};

#[cfg(test)]
mod tests;

pub(super) struct ConfigurationPlugin;

#[derive(Resource)]
struct ConfigHandles {
    gameplay: Handle<RonConfig<GameplayConfig>>,
    weapons: Handle<RonConfig<WeaponCatalog>>,
    framework: Handle<RonConfig<FrameworkConfig>>,
}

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
            RonConfigPlugin::<GameplayConfig>::default(),
            RonConfigPlugin::<WeaponCatalog>::default(),
            RonConfigPlugin::<FrameworkConfig>::default(),
        ))
        .add_systems(PreStartup, load_config_handles)
        .add_systems(
            PreUpdate,
            (
                update_gameplay_config,
                update_weapon_config,
                update_framework_config,
                report_failures::<GameplayConfig>,
                report_failures::<WeaponCatalog>,
                report_failures::<FrameworkConfig>,
            ),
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

fn load_config_handles(mut commands: Commands, server: Res<AssetServer>) {
    commands.insert_resource(ConfigHandles {
        gameplay: server.load("config/gameplay.ron"),
        weapons: server.load("config/weapons.ron"),
        framework: server.load("config/framework.ron"),
    });
}

fn update_gameplay_config(
    session: Option<Res<super::replay::ReplaySession>>,
    benchmark: Option<Res<crate::diagnostics::Benchmark>>,
    handles: Res<ConfigHandles>,
    assets: Res<Assets<RonConfig<GameplayConfig>>>,
    mut events: MessageReader<AssetEvent<RonConfig<GameplayConfig>>>,
    mut active: ResMut<GameplayConfig>,
    mut pending: ResMut<PendingConfig>,
) {
    let changed = events.read().fold(false, |changed, event| {
        changed || event.is_added(handles.gameplay.id()) || event.is_modified(handles.gameplay.id())
    });
    if session.is_some_and(|s| s.replay.is_some()) || benchmark.is_some_and(|b| b.0.is_some()) {
        return;
    }
    if !changed {
        return;
    }
    let Some(RonConfig(candidate)) = assets.get(&handles.gameplay) else {
        return;
    };
    queue_snapshot(
        &mut *active,
        &mut pending.gameplay,
        candidate,
        "gameplay.ron",
        |live, next| live.apply_live_values(next),
    );
}

fn update_weapon_config(
    session: Option<Res<super::replay::ReplaySession>>,
    benchmark: Option<Res<crate::diagnostics::Benchmark>>,
    handles: Res<ConfigHandles>,
    assets: Res<Assets<RonConfig<WeaponCatalog>>>,
    mut events: MessageReader<AssetEvent<RonConfig<WeaponCatalog>>>,
    mut active: ResMut<WeaponCatalog>,
    mut pending: ResMut<PendingConfig>,
) {
    let changed = events.read().fold(false, |changed, event| {
        changed || event.is_added(handles.weapons.id()) || event.is_modified(handles.weapons.id())
    });
    if session.is_some_and(|s| s.replay.is_some()) || benchmark.is_some_and(|b| b.0.is_some()) {
        return;
    }
    if !changed {
        return;
    }
    let Some(RonConfig(candidate)) = assets.get(&handles.weapons) else {
        return;
    };
    queue_snapshot(
        &mut *active,
        &mut pending.weapons,
        candidate,
        "weapons.ron",
        |live, next| live.apply_live_values(next),
    );
}

fn update_framework_config(
    session: Option<Res<super::replay::ReplaySession>>,
    benchmark: Option<Res<crate::diagnostics::Benchmark>>,
    handles: Res<ConfigHandles>,
    assets: Res<Assets<RonConfig<FrameworkConfig>>>,
    mut events: MessageReader<AssetEvent<RonConfig<FrameworkConfig>>>,
    active: Res<FrameworkConfig>,
    mut pending: ResMut<PendingConfig>,
) {
    let changed = events.read().fold(false, |changed, event| {
        changed
            || event.is_added(handles.framework.id())
            || event.is_modified(handles.framework.id())
    });
    if !changed
        || session.is_some_and(|s| s.replay.is_some())
        || benchmark.is_some_and(|b| b.0.is_some())
    {
        return;
    }
    if let Some(RonConfig(candidate)) = assets.get(&handles.framework) {
        let mut store = ConfigStore::from_parts(active.clone(), None);
        if store.stage(candidate.clone()).ok() == Some(true) {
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
    let _ = store.transact(|live| {
        merge(live, candidate);
        Ok(())
    });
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
        Err(_) => {}
    }
}

fn report_failures<T: ConfigData>(mut events: MessageReader<AssetLoadFailedEvent<RonConfig<T>>>) {
    for event in events.read() {
        warn!(
            "{}: configuration rejected; keeping last valid snapshot: {}",
            event.path, event.error
        );
    }
}
