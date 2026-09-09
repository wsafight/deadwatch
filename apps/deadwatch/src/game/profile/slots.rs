use super::{ClientSettings, Profile, ProfileData, ProfileRun};
#[cfg(test)]
mod tests;
use crate::{app_state::GameState, game::framework::FrameworkConfig};
use bevy::prelude::*;
#[cfg(target_arch = "wasm32")]
use survivors_core::SaveSchema;
#[cfg(not(target_arch = "wasm32"))]
use survivors_gameplay::metagame::ProfileSlots;
use survivors_gameplay::{
    metagame::{SlotPreview, SlotStatus},
    session::{SessionCommand, SessionRequest},
};

pub const SLOT_COUNT: usize = 3;

#[derive(Resource)]
pub struct ProfileSelection {
    #[cfg(not(target_arch = "wasm32"))]
    slots: Option<ProfileSlots<ProfileData>>,
    pub selected: usize,
    pub entries: Vec<SlotPreview<ProfileData>>,
    pub error: Option<String>,
}

#[derive(Message, Clone, Copy)]
pub enum ProfileSlotRequest {
    Select(usize),
    Refresh,
    Start,
}

pub fn load(config: &FrameworkConfig) -> (Profile, ProfileSelection, ClientSettings) {
    #[cfg(not(target_arch = "wasm32"))]
    let directory = ["DEADWATCH_PROFILE_DIR", "BEVY_ROUGE_PROFILE_DIR"]
        .into_iter()
        .filter_map(std::env::var_os)
        .find(|path| !path.is_empty())
        .map(std::path::PathBuf::from)
        .or_else(|| {
            // The original application ID keeps existing profiles discoverable after renaming.
            directories::ProjectDirs::from("org", "survivors", "bevy-rouge")
                .map(|dirs| dirs.data_local_dir().to_path_buf())
        });
    #[cfg(not(target_arch = "wasm32"))]
    let slots = directory.as_ref().and_then(|directory| {
        ProfileSlots::new((0..SLOT_COUNT).map(|index| {
            directory.join(if index == 0 {
                "profile.json".into()
            } else {
                format!("profile-{}.json", index + 1)
            })
        }))
        .ok()
    });
    #[cfg(not(target_arch = "wasm32"))]
    let mut profile = slots.as_ref().map_or_else(
        || Profile::load(None, ProfileData::for_catalog(&config.metagame)),
        |slots| {
            slots
                .open(0, ProfileData::for_catalog(&config.metagame))
                .expect("first slot")
        },
    );
    #[cfg(target_arch = "wasm32")]
    let mut profile =
        browser_open(0, ProfileData::for_catalog(&config.metagame)).unwrap_or_else(|error| {
            let mut profile = Profile::memory(ProfileData::for_catalog(&config.metagame));
            profile.block(error);
            profile
        });
    validate(&mut profile, config);
    #[cfg(not(target_arch = "wasm32"))]
    let mut settings = ClientSettings::load(directory.as_deref());
    #[cfg(target_arch = "wasm32")]
    let mut settings = ClientSettings::load(None);
    if !settings.stored {
        settings.pull(profile.data());
        let _ = settings.save();
    }
    profile.patch_local(|data| settings.push(data));
    let mut selection = ProfileSelection {
        #[cfg(not(target_arch = "wasm32"))]
        slots,
        selected: 0,
        entries: Vec::new(),
        error: None,
    };
    selection.refresh(config);
    (profile, selection, settings)
}

fn validate(profile: &mut Profile, config: &FrameworkConfig) {
    if let Err(error) = profile.data().progress.validate_catalog(&config.metagame) {
        profile.block(error);
    }
}

impl ProfileSelection {
    fn refresh(&mut self, config: &FrameworkConfig) {
        #[cfg(target_arch = "wasm32")]
        {
            self.entries = (0..SLOT_COUNT)
                .map(|index| browser_preview(index))
                .collect();
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.entries = self.slots.as_ref().map_or_else(
                || {
                    (0..SLOT_COUNT)
                        .map(|_| SlotPreview {
                            status: SlotStatus::Blocked,
                            data: None,
                            error: Some("Profile directory unavailable".into()),
                        })
                        .collect()
                },
                ProfileSlots::inspect,
            );
        }
        for entry in &mut self.entries {
            if let Some(data) = &entry.data
                && let Err(error) = data.progress.validate_catalog(&config.metagame)
            {
                entry.status = SlotStatus::Blocked;
                entry.error = Some(error);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn handle(
    mut requests: MessageReader<ProfileSlotRequest>,
    mut selection: ResMut<ProfileSelection>,
    mut profile: ResMut<Profile>,
    settings: Res<ClientSettings>,
    config: Res<FrameworkConfig>,
    state: Res<State<GameState>>,
    next: Res<NextState<GameState>>,
    mut session_requests: MessageWriter<SessionRequest>,
    session: Res<crate::game::replay::ReplaySession>,
    benchmark: Res<crate::diagnostics::Benchmark>,
) {
    let mut starting = false;
    for request in requests.read() {
        if *state.get() != GameState::Menu
            || !matches!(*next, NextState::Unchanged)
            || starting
            || session.replay.is_some()
            || benchmark.0.is_some()
        {
            continue;
        }
        match *request {
            ProfileSlotRequest::Refresh => selection.refresh(&config),
            ProfileSlotRequest::Select(index) => {
                #[cfg(not(target_arch = "wasm32"))]
                let loaded = selection
                    .slots
                    .as_ref()
                    .ok_or("Profile directory unavailable".into())
                    .and_then(|slots| {
                        slots.open(index, ProfileData::for_catalog(&config.metagame))
                    });
                #[cfg(target_arch = "wasm32")]
                let loaded = browser_open(index, ProfileData::for_catalog(&config.metagame));
                match loaded {
                    Ok(mut loaded) => {
                        validate(&mut loaded, &config);
                        loaded.patch_local(|data| settings.push(data));
                        *profile = loaded;
                        selection.selected = index;
                        selection.error = None;
                        selection.refresh(&config);
                    }
                    Err(error) => selection.error = Some(error),
                }
            }
            ProfileSlotRequest::Start => {
                validate(&mut profile, &config);
                if profile.writable() {
                    session_requests.write(SessionRequest(SessionCommand::Start));
                    selection.error = None;
                    starting = true;
                } else {
                    selection.error =
                        Some(profile.error().unwrap_or("Profile is read-only").into());
                }
            }
        }
    }
}

pub fn enter_menu(
    mut selection: ResMut<ProfileSelection>,
    config: Res<FrameworkConfig>,
    mut run: ResMut<ProfileRun>,
    mut session: ResMut<crate::game::replay::ReplaySession>,
) {
    session.save();
    run.0 = None;
    selection.refresh(&config);
    debug!("Entered main menu with slot {}", selection.selected + 1);
}

pub fn refresh_selected(profile: Res<Profile>, mut selection: ResMut<ProfileSelection>) {
    if !profile.is_changed() {
        return;
    }
    let index = selection.selected;
    if let Some(entry) = selection.entries.get_mut(index) {
        if !profile.writable() {
            entry.status = SlotStatus::Blocked;
        } else if profile.saves() > 0 {
            entry.status = SlotStatus::Ready;
        }
        entry.data = Some(profile.data().clone());
        entry.error = profile.error().map(str::to_owned);
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn persist_browser_profile() {}

#[cfg(target_arch = "wasm32")]
pub fn persist_browser_profile(mut profile: ResMut<Profile>, selection: Res<ProfileSelection>) {
    if !profile.is_changed() || profile.saves() == 0 || !profile.writable() {
        return;
    }
    if let Err(error) = browser_save(selection.selected, profile.data()) {
        profile.block(error);
    }
}

#[cfg(target_arch = "wasm32")]
fn browser_storage() -> Result<web_sys::Storage, String> {
    web_sys::window()
        .ok_or("Browser window unavailable")?
        .local_storage()
        .map_err(|error| format!("Cannot access browser storage: {error:?}"))?
        .ok_or("Browser storage unavailable".into())
}

#[cfg(target_arch = "wasm32")]
fn browser_key(index: usize) -> Result<String, String> {
    if index >= SLOT_COUNT {
        return Err("unknown profile slot".into());
    }
    Ok(format!("deadwatch.profile.{}", index + 1))
}

#[cfg(target_arch = "wasm32")]
fn browser_load(index: usize) -> Result<Option<ProfileData>, String> {
    let Some(raw) = browser_storage()?
        .get_item(&browser_key(index)?)
        .map_err(|error| format!("Cannot read browser profile: {error:?}"))?
    else {
        return Ok(None);
    };
    let envelope: serde_json::Value = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
    if envelope.get("schema").and_then(serde_json::Value::as_str) != Some(ProfileData::ID) {
        return Err("save schema mismatch".into());
    }
    let version = envelope
        .get("version")
        .and_then(serde_json::Value::as_u64)
        .and_then(|value| u32::try_from(value).ok())
        .ok_or("missing save version")?;
    if version > ProfileData::VERSION {
        return Err("save was created by a newer version".into());
    }
    let payload = envelope
        .get("payload")
        .cloned()
        .ok_or("missing save payload")?;
    let migrated = ProfileData::migrate(version, payload)?;
    let value: ProfileData = serde_json::from_value(migrated).map_err(|e| e.to_string())?;
    value.validate()?;
    Ok(Some(value))
}

#[cfg(target_arch = "wasm32")]
fn browser_open(index: usize, fallback: ProfileData) -> Result<Profile, String> {
    Ok(Profile::memory(browser_load(index)?.unwrap_or(fallback)))
}

#[cfg(target_arch = "wasm32")]
fn browser_preview(index: usize) -> SlotPreview<ProfileData> {
    match browser_load(index) {
        Ok(Some(data)) => SlotPreview {
            status: SlotStatus::Ready,
            data: Some(data),
            error: None,
        },
        Ok(None) => SlotPreview {
            status: SlotStatus::Empty,
            data: None,
            error: None,
        },
        Err(error) => SlotPreview {
            status: SlotStatus::Blocked,
            data: None,
            error: Some(error),
        },
    }
}

#[cfg(target_arch = "wasm32")]
fn browser_save(index: usize, value: &ProfileData) -> Result<(), String> {
    value.validate()?;
    let encoded = serde_json::to_string(&serde_json::json!({
        "schema": ProfileData::ID,
        "version": ProfileData::VERSION,
        "payload": value,
    }))
    .map_err(|error| error.to_string())?;
    browser_storage()?
        .set_item(&browser_key(index)?, &encoded)
        .map_err(|error| format!("Cannot save browser profile: {error:?}"))
}
