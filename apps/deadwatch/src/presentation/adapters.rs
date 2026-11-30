use crate::{app_state::GameState, game::profile::Profile};
use bevy::prelude::*;
use survivors_presentation::{
    PresentationClock,
    models::{ModelCatalog, ModelSource},
    sound::SoundSettings,
};

const PLAYER_CLIPS: [&str; 3] = ["Idle", "Running_A", "Death_A"];

pub(super) fn model_catalog() -> ModelCatalog {
    ModelCatalog(vec![
        player_source("models/Knight.glb", 27.0),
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
        player_source("models/Rogue.glb", 26.0),
        player_source("models/Rogue_Hooded.glb", 26.0),
        player_source("models/Mage.glb", 27.0),
        player_source("models/Barbarian.glb", 28.0),
    ])
}

fn player_source(path: &str, scale: f32) -> ModelSource {
    ModelSource {
        path: path.into(),
        animations: PLAYER_CLIPS.map(str::to_owned),
        scale,
    }
}

#[allow(dead_code)]
pub(super) fn player_model_path(loadout: &str) -> &'static str {
    match loadout {
        "survivor" | "artificer" => "models/Rogue.glb",
        "runner" => "models/Rogue_Hooded.glb",
        "medic" | "necromancer" => "models/Mage.glb",
        "breaker" => "models/Barbarian.glb",
        "warden" => "models/Knight.glb",
        "ghost" => "models/Rogue_Hooded.glb",
        _ => "models/Knight.glb",
    }
}

#[allow(dead_code)]
pub(super) fn player_model_index(loadout: &str) -> usize {
    match loadout {
        "survivor" | "artificer" => 4,
        "runner" | "ghost" => 5,
        "medic" | "necromancer" => 6,
        "breaker" => 7,
        _ => 0,
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loadouts_use_matching_catalog_paths() {
        let catalog = model_catalog();
        for id in [
            "survivor",
            "runner",
            "medic",
            "breaker",
            "warden",
            "ghost",
            "necromancer",
            "artificer",
        ] {
            let index = player_model_index(id);
            assert_eq!(catalog.0[index].path, player_model_path(id), "{id}");
        }
        assert_eq!(player_model_index("warden"), 0);
        assert_ne!(player_model_index("survivor"), player_model_index("medic"));
        assert_ne!(player_model_index("breaker"), player_model_index("warden"));
    }
}
