use super::{Language, ProfileData};
use crate::game::input::{Action, default_bindings};
use bevy::prelude::Resource;
use serde::{Deserialize, Serialize};
use survivors_core::ActionMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SettingsFile {
    language: Language,
    sound: bool,
    bindings: ActionMap<Action>,
}

#[derive(Resource, Clone)]
pub struct ClientSettings {
    pub language: Language,
    pub sound: bool,
    pub bindings: ActionMap<Action>,
    #[allow(dead_code)]
    path: Option<std::path::PathBuf>,
    pub stored: bool,
}

impl Default for ClientSettings {
    fn default() -> Self {
        Self {
            language: Language::default(),
            sound: true,
            bindings: default_bindings(),
            path: None,
            stored: false,
        }
    }
}

impl ClientSettings {
    pub fn load(directory: Option<&std::path::Path>) -> Self {
        #[cfg(target_arch = "wasm32")]
        {
            let _ = directory;
            return browser_load().unwrap_or_default();
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let path = directory.map(|dir| dir.join("settings.json"));
            let mut settings = Self {
                path: path.clone(),
                ..Self::default()
            };
            let Some(path) = path else {
                return settings;
            };
            let Ok(bytes) = std::fs::read(&path) else {
                return settings;
            };
            if let Ok(file) = serde_json::from_slice::<SettingsFile>(&bytes)
                && file.bindings.validate().is_ok()
            {
                settings.language = file.language;
                settings.sound = file.sound;
                settings.bindings = file.bindings;
                settings.stored = true;
            }
            settings
        }
    }

    pub fn pull(&mut self, data: &ProfileData) {
        self.language = data.language;
        self.sound = data.sound;
        self.bindings = data.bindings.clone();
    }

    pub fn push(&self, data: &mut ProfileData) {
        data.language = self.language;
        data.sound = self.sound;
        data.bindings = self.bindings.clone();
    }

    pub fn save(&self) -> Result<(), String> {
        #[cfg(target_arch = "wasm32")]
        {
            return browser_save(self);
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let Some(path) = &self.path else {
                return Ok(());
            };
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let file = SettingsFile {
                language: self.language,
                sound: self.sound,
                bindings: self.bindings.clone(),
            };
            file.bindings.validate()?;
            std::fs::write(
                path,
                serde_json::to_string_pretty(&file).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())
        }
    }
}

#[cfg(target_arch = "wasm32")]
const SETTINGS_KEY: &str = "deadwatch.settings";

#[cfg(target_arch = "wasm32")]
fn browser_load() -> Result<ClientSettings, String> {
    let storage = web_sys::window()
        .ok_or("Browser window unavailable")?
        .local_storage()
        .map_err(|error| format!("{error:?}"))?
        .ok_or("Browser storage unavailable")?;
    let Some(raw) = storage
        .get_item(SETTINGS_KEY)
        .map_err(|error| format!("{error:?}"))?
    else {
        return Ok(ClientSettings::default());
    };
    let file: SettingsFile = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
    file.bindings.validate()?;
    Ok(ClientSettings {
        language: file.language,
        sound: file.sound,
        bindings: file.bindings,
        path: None,
        stored: true,
    })
}

#[cfg(target_arch = "wasm32")]
fn browser_save(settings: &ClientSettings) -> Result<(), String> {
    let file = SettingsFile {
        language: settings.language,
        sound: settings.sound,
        bindings: settings.bindings.clone(),
    };
    file.bindings.validate()?;
    let encoded = serde_json::to_string(&file).map_err(|e| e.to_string())?;
    web_sys::window()
        .ok_or("Browser window unavailable")?
        .local_storage()
        .map_err(|error| format!("{error:?}"))?
        .ok_or("Browser storage unavailable")?
        .set_item(SETTINGS_KEY, &encoded)
        .map_err(|error| format!("{error:?}"))
}
