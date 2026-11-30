use super::{CAMERA_OFFSET, WorldCamera};
use crate::app_state::GameState;
use bevy::prelude::*;

pub(super) struct MenuScenePlugin;
impl Plugin for MenuScenePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, visibility);
    }
}

fn visibility(
    state: Res<State<GameState>>,
    mut cameras: Query<&mut Transform, With<WorldCamera>>,
    mut scenery: Query<&mut Visibility, With<super::map::MapScenery>>,
) {
    let desired = if *state.get() == GameState::Menu {
        Visibility::Hidden
    } else {
        Visibility::Inherited
    };
    for mut visibility in &mut scenery {
        visibility.set_if_neq(desired);
    }
    if state.is_changed() && *state.get() == GameState::Menu {
        for mut camera in &mut cameras {
            *camera = Transform::from_translation(CAMERA_OFFSET).looking_at(Vec3::ZERO, Vec3::Y);
        }
    }
}
