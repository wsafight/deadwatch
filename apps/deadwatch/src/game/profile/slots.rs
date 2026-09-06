use super::{Profile, ProfileData, ProfileRun};
#[cfg(test)]
mod tests;
use crate::{app_state::GameState, game::framework::FrameworkConfig};
use bevy::prelude::*;
use survivors_gameplay::{
    metagame::{ProfileSlots, SlotPreview, SlotStatus},
    session::{SessionCommand, SessionRequest},
};

pub const SLOT_COUNT: usize = 3;

#[derive(Resource)]
pub struct ProfileSelection {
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

pub fn load(config: &FrameworkConfig) -> (Profile, ProfileSelection) {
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
    let slots = directory.and_then(|directory| {
        ProfileSlots::new((0..SLOT_COUNT).map(|index| {
            directory.join(if index == 0 {
                "profile.json".into()
            } else {
                format!("profile-{}.json", index + 1)
            })
        }))
        .ok()
    });
    let mut profile = slots.as_ref().map_or_else(
        || Profile::load(None, ProfileData::for_catalog(&config.metagame)),
        |slots| {
            slots
                .open(0, ProfileData::for_catalog(&config.metagame))
                .expect("first slot")
        },
    );
    validate(&mut profile, config);
    let mut selection = ProfileSelection {
        slots,
        selected: 0,
        entries: Vec::new(),
        error: None,
    };
    selection.refresh(config);
    (profile, selection)
}

fn validate(profile: &mut Profile, config: &FrameworkConfig) {
    if let Err(error) = profile.data().progress.validate_catalog(&config.metagame) {
        profile.block(error);
    }
}

impl ProfileSelection {
    fn refresh(&mut self, config: &FrameworkConfig) {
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
                let loaded = selection
                    .slots
                    .as_ref()
                    .ok_or("Profile directory unavailable".into())
                    .and_then(|slots| {
                        slots.open(index, ProfileData::for_catalog(&config.metagame))
                    });
                match loaded {
                    Ok(mut loaded) => {
                        validate(&mut loaded, &config);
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
