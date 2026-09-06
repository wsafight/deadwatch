use bevy::prelude::*;

use super::VisualAssets;
use crate::game::GameplayConfig;

pub(super) fn refresh_actor_meshes(
    config: Res<GameplayConfig>,
    assets: Res<VisualAssets>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut dimensions: Local<Option<(f32, f32)>>,
) {
    let next = (config.player.radius, config.enemies.base_radius);
    if *dimensions == Some(next) {
        return;
    }
    *dimensions = Some(next);
    for (handle, mesh) in [
        (
            &assets.player_mesh,
            Mesh::from(Capsule3d::new(next.0 * 0.70, 12.0)),
        ),
        (
            &assets.player_marker_mesh,
            Mesh::from(Cuboid::new(next.0 * 0.55, 5.0, next.0 * 0.75)),
        ),
        (&assets.walker_mesh, Mesh::from(Cylinder::new(next.1, 28.0))),
        (&assets.brute_mesh, Mesh::from(Cylinder::new(next.1, 34.0))),
        (&assets.hunter_mesh, Mesh::from(Cone::new(next.1, 34.0))),
    ] {
        if let Some(mut existing) = meshes.get_mut(handle) {
            *existing = mesh;
        }
    }
}
