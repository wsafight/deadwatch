use std::{io, marker::PhantomData};

use bevy::asset::{AssetLoader, LoadContext, io::Reader};
use bevy::prelude::*;
use serde::de::DeserializeOwned;

pub trait ConfigData: DeserializeOwned + TypePath + Send + Sync + 'static {
    fn validate(&self) -> Result<(), String>;
}

/// A validated snapshot. The host decides when it replaces the active configuration.
#[derive(Asset, TypePath)]
pub struct RonConfig<T: ConfigData>(pub T);

/// In-memory current/pending snapshots. Invalid candidates never replace `current`.
///
/// Hosts still own disk I/O, live-vs-structural merge and extra bundle checks.
/// `commit` only installs a pending candidate that already passed `ConfigData::validate`.
#[derive(Clone, Debug)]
pub struct ConfigStore<T> {
    current: T,
    pending: Option<T>,
}

impl<T: ConfigData + Clone> ConfigStore<T> {
    pub fn new(current: T) -> Result<Self, String> {
        current.validate()?;
        Ok(Self {
            current,
            pending: None,
        })
    }

    /// Does not re-validate an already-live snapshot. Pending values are accepted as queued.
    pub fn from_parts(current: T, pending: Option<T>) -> Self {
        Self { current, pending }
    }

    pub fn current(&self) -> &T {
        &self.current
    }

    pub fn pending(&self) -> Option<&T> {
        self.pending.as_ref()
    }

    pub fn proposed(&self) -> &T {
        self.pending.as_ref().unwrap_or(&self.current)
    }

    pub fn into_current(self) -> T {
        self.current
    }

    pub fn into_pending(self) -> Option<T> {
        self.pending
    }

    /// Queue a validated candidate. Identical snapshots clear pending.
    pub fn stage(&mut self, candidate: T) -> Result<bool, String>
    where
        T: PartialEq,
    {
        candidate.validate()?;
        let changed = candidate != self.current;
        self.pending = changed.then_some(candidate);
        Ok(changed)
    }

    pub fn commit(&mut self) -> bool {
        if let Some(pending) = self.pending.take() {
            self.current = pending;
            true
        } else {
            false
        }
    }

    pub fn discard(&mut self) {
        self.pending = None;
    }

    /// Clone, mutate, validate, then replace `current`. Failures leave both sides unchanged.
    pub fn transact<R>(
        &mut self,
        update: impl FnOnce(&mut T) -> Result<R, String>,
    ) -> Result<R, String> {
        let mut candidate = self.current.clone();
        let result = update(&mut candidate)?;
        candidate.validate()?;
        self.current = candidate;
        self.pending = None;
        Ok(result)
    }
}

pub fn parse_config<T: ConfigData>(bytes: &[u8]) -> Result<T, io::Error> {
    let config: T = ron::de::from_bytes(bytes)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    config
        .validate()
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    Ok(config)
}

#[derive(TypePath)]
struct RonConfigLoader<T: ConfigData>(PhantomData<T>);

impl<T: ConfigData> Default for RonConfigLoader<T> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

impl<T: ConfigData> AssetLoader for RonConfigLoader<T> {
    type Asset = RonConfig<T>;
    type Settings = ();
    type Error = io::Error;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        _: &(),
        _: &mut LoadContext<'_>,
    ) -> Result<Self::Asset, Self::Error> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        parse_config(&bytes).map(RonConfig)
    }
}

/// Register after AssetPlugin. Use typed AssetServer::load handles to select each loader.
/// The `hot-reload` feature enables Bevy's native file watcher; no runtime manager is added.
pub struct RonConfigPlugin<T: ConfigData>(PhantomData<T>);

impl<T: ConfigData> Default for RonConfigPlugin<T> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

impl<T: ConfigData> Plugin for RonConfigPlugin<T> {
    fn build(&self, app: &mut App) {
        app.init_asset::<RonConfig<T>>()
            .init_asset_loader::<RonConfigLoader<T>>();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone, PartialEq, TypePath, serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Settings {
        speed: f32,
    }

    impl ConfigData for Settings {
        fn validate(&self) -> Result<(), String> {
            if self.speed.is_finite() && self.speed > 0.0 {
                Ok(())
            } else {
                Err("speed must be positive and finite".into())
            }
        }
    }

    #[test]
    fn parses_validated_snapshot() {
        let settings = parse_config::<Settings>(b"(speed: 250.0)").unwrap();
        assert_eq!(settings.speed, 250.0);
    }

    #[test]
    fn store_rejects_invalid_candidates_and_keeps_the_live_snapshot() {
        let mut store = ConfigStore::new(Settings { speed: 250.0 }).unwrap();
        assert!(store.stage(Settings { speed: -1.0 }).is_err());
        assert_eq!(store.current().speed, 250.0);
        assert!(store.pending().is_none());
        assert!(!store.stage(Settings { speed: 250.0 }).unwrap());
        assert!(store.stage(Settings { speed: 300.0 }).unwrap());
        assert_eq!(store.proposed().speed, 300.0);
        assert!(store.commit());
        assert_eq!(store.current().speed, 300.0);
        store
            .transact(|settings| {
                settings.speed = 10.0;
                Ok(())
            })
            .unwrap();
        assert_eq!(store.current().speed, 10.0);
        let before = store.current().speed;
        assert!(
            store
                .transact(|settings| {
                    settings.speed = 0.0;
                    Ok(())
                })
                .is_err()
        );
        assert_eq!(store.current().speed, before);
    }

    #[test]
    fn rejects_syntax_unknown_fields_and_invalid_values() {
        for input in [
            "(speed:",
            "(speed: 250.0, typo: 1)",
            "(speed: -1.0)",
            "(speed: NaN)",
            "(speed: inf)",
        ] {
            let error = parse_config::<Settings>(input.as_bytes()).unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::InvalidData);
        }
    }
}
