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

    #[derive(Debug, TypePath, serde::Deserialize)]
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
