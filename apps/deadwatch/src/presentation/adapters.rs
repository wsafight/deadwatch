use crate::{app_state::GameState, game::profile::Profile};
use bevy::prelude::*;
use survivors_presentation::{
    PresentationClock,
    models::{ModelCatalog, ModelSource},
    sound::SoundSettings,
};

pub(super) fn model_catalog() -> ModelCatalog {
    ModelCatalog(vec![
        ModelSource {
            path: "models/Knight.glb".into(),
            animations: ["Idle", "Running_A", "Death_A"].map(str::to_owned),
            scale: 27.0,
        },
        ModelSource {
            path: "models/Skeleton_Minion.glb".into(),
            animations: ["Idle", "Walking_D_Skeletons", "Death_A"].map(str::to_owned),
            scale: 27.0,
        },
        ModelSource {
            path: "models/Skeleton_Warrior.glb".into(),
            animations: ["Idle", "Walking_A", "Death_A"].map(str::to_owned),
            scale: 29.0,
        },
        ModelSource {
            path: "models/Skeleton_Rogue.glb".into(),
            animations: ["Idle", "Running_A", "Death_A"].map(str::to_owned),
            scale: 26.0,
        },
    ])
}
pub(super) fn sync_policy(
    state: Res<State<GameState>>,
    profile: Res<Profile>,
    mut clock: ResMut<PresentationClock>,
    mut sound: ResMut<SoundSettings>,
) {
    let running = *state.get() == GameState::Playing;
    if clock.running != running {
        clock.running = running;
    }
    if sound.enabled != profile.data().sound {
        sound.enabled = profile.data().sound;
    }
}
pub(super) fn report_model_loads(
    mut changes: MessageReader<survivors_presentation::models::ModelLoadChanged>,
) {
    for change in changes.read() {
        if let survivors_presentation::models::ModelLoadState::Failed(error) = &change.state {
            warn!("Model {} uses its proxy: {error}", change.index);
        }
    }
}
