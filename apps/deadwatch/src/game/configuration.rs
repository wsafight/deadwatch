use std::path::Path;

use bevy::asset::AssetLoadFailedEvent;
use bevy::prelude::*;
use survivors_core::{ConfigData, RonConfig, RonConfigPlugin, parse_config};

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
    let mut live = active.clone();
    live.apply_live_values(candidate);
    if live.validate().is_ok() && *active != live {
        *active = live;
        info!("gameplay.ron: live values applied; existing enemies retain their spawn stats");
    }
    pending.gameplay = (*active != *candidate).then(|| candidate.clone());
    if pending.gameplay.is_some() {
        info!("gameplay.ron: structural changes queued for next run");
    }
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
    let mut live = active.clone();
    live.apply_live_values(candidate);
    if live.validate().is_ok() && *active != live {
        *active = live;
        info!("weapons.ron: live values applied; existing projectiles retain their spawn stats");
    }
    pending.weapons = (*active != *candidate).then(|| candidate.clone());
    if pending.weapons.is_some() {
        info!("weapons.ron: structural changes queued for next run");
    }
}

fn update_framework_config(
    session: Option<Res<super::replay::ReplaySession>>,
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
    if !changed || session.is_some_and(|s| s.replay.is_some()) {
        return;
    }
    if let Some(RonConfig(candidate)) = assets.get(&handles.framework) {
        pending.framework = (*active != *candidate).then(|| candidate.clone());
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
    let changes_framework = pending.framework.is_some();
    let candidate = super::authoring::Content {
        gameplay: pending.gameplay.take().unwrap_or_else(|| gameplay.clone()),
        weapons: pending.weapons.take().unwrap_or_else(|| weapons.clone()),
        framework: pending
            .framework
            .take()
            .unwrap_or_else(|| framework.clone()),
    };
    let valid = candidate.validate().and_then(|()| {
        if changes_framework {
            profile
                .data()
                .progress
                .validate_catalog(&candidate.framework.metagame)
        } else {
            Ok(())
        }
    });
    match valid {
        Ok(()) => {
            *gameplay = candidate.gameplay;
            *weapons = candidate.weapons;
            *framework = candidate.framework;
            info!("Pending configuration bundle applied to new run");
        }
        Err(error) => {
            warn!("Pending configuration bundle rejected: {error}");
            profile.report(error);
        }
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
