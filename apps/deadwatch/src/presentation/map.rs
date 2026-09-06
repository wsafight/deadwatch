use super::{logical_to_world, surface};
use crate::game::{
    Player, WorldPosition,
    map::{ARENA_HALF, Arena},
};
use bevy::prelude::*;

#[derive(Component)]
pub(super) struct MapOccluder {
    center: Vec2,
    half: Vec2,
    solid: Handle<StandardMaterial>,
    faded: Handle<StandardMaterial>,
}

pub(super) fn setup(
    mut commands: Commands,
    arena: Res<Arena>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let wall = materials.add(surface(Color::srgb(0.28, 0.36, 0.35), 0.1));
    let faded = materials.add(StandardMaterial {
        base_color: Color::srgba(0.28, 0.36, 0.35, 0.2),
        alpha_mode: AlphaMode::Blend,
        ..default()
    });
    let roof = materials.add(surface(Color::srgb(0.52, 0.2, 0.2), 0.05));
    for obstacle in arena.obstacles.obstacles() {
        commands
            .spawn((
                Mesh3d(meshes.add(Cuboid::new(
                    obstacle.half_extents.x * 2.0,
                    100.0,
                    obstacle.half_extents.y * 2.0,
                ))),
                MeshMaterial3d(wall.clone()),
                Transform::from_translation(logical_to_world(obstacle.center, 50.0)),
                MapOccluder {
                    center: obstacle.center,
                    half: obstacle.half_extents,
                    solid: wall.clone(),
                    faded: faded.clone(),
                },
            ))
            .with_child((
                Mesh3d(meshes.add(Cuboid::new(
                    obstacle.half_extents.x * 2.0 + 8.0,
                    8.0,
                    obstacle.half_extents.y * 2.0 + 8.0,
                ))),
                MeshMaterial3d(roof.clone()),
                Transform::from_xyz(0.0, 54.0, 0.0),
                MapOccluder {
                    center: obstacle.center,
                    half: obstacle.half_extents,
                    solid: roof.clone(),
                    faded: faded.clone(),
                },
            ));
    }
    let boundary = materials.add(surface(Color::srgb(0.86, 0.67, 0.18), 0.05));
    for side in [-1.0, 1.0] {
        commands.spawn((
            Mesh3d(meshes.add(Cuboid::new(ARENA_HALF * 2.0, 6.0, 8.0))),
            MeshMaterial3d(boundary.clone()),
            Transform::from_xyz(0.0, 3.0, side * ARENA_HALF),
        ));
        commands.spawn((
            Mesh3d(meshes.add(Cuboid::new(8.0, 6.0, ARENA_HALF * 2.0))),
            MeshMaterial3d(boundary.clone()),
            Transform::from_xyz(side * ARENA_HALF, 3.0, 0.0),
        ));
    }
}
pub(super) fn fade_occluders(
    players: Query<&WorldPosition, With<Player>>,
    mut walls: Query<(&MapOccluder, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    let Ok(player) = players.single() else {
        return;
    };
    for (wall, mut material) in &mut walls {
        let offset = player.0 - wall.center;
        let occluded =
            offset.x.abs() < wall.half.x + 35.0 && offset.y > 0.0 && offset.y < wall.half.y + 130.0;
        let desired = if occluded { &wall.faded } else { &wall.solid };
        if material.0 != *desired {
            material.0 = desired.clone();
        }
    }
}
