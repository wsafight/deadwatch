use super::logical_to_world;
use crate::game::{
    Player, WorldPosition,
    map::{ARENA_HALF, Arena},
};
use bevy::{
    asset::RenderAssetUsages,
    gltf::GltfAssetLabel,
    image::{ImageAddressMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor},
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

const FLOOR_TILE: f32 = 100.0;

#[derive(Component)]
pub(super) struct MapScenery;

#[derive(Component)]
pub(super) struct MapOccluder {
    center: Vec2,
    half: Vec2,
    solid: Handle<StandardMaterial>,
    faded: Handle<StandardMaterial>,
}

#[derive(Component)]
pub(super) struct PropOccluder {
    center: Vec2,
    half: Vec2,
}

pub(super) fn setup(
    mut commands: Commands,
    arena: Res<Arena>,
    server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    spawn_floor(&mut commands, &server, &mut meshes, &mut materials);

    let cube = meshes.add(Cuboid::from_length(1.0));
    let stone_tex = load_tiled_stone(&server);
    let stone = materials.add(StandardMaterial {
        base_color: Color::srgb(0.82, 0.80, 0.76),
        base_color_texture: Some(stone_tex.clone()),
        perceptual_roughness: 0.9,
        metallic: 0.03,
        unlit: true,
        ..default()
    });
    let stone_dark = materials.add(StandardMaterial {
        base_color: Color::srgb(0.62, 0.60, 0.56),
        base_color_texture: Some(stone_tex),
        perceptual_roughness: 0.94,
        metallic: 0.04,
        unlit: true,
        ..default()
    });
    let faded = materials.add(StandardMaterial {
        base_color: Color::srgba(0.70, 0.68, 0.64, 0.28),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.9,
        ..default()
    });
    let ward = materials.add(StandardMaterial {
        base_color: Color::srgb(0.06, 0.72, 0.50),
        emissive: LinearRgba::rgb(0.18, 5.2, 2.8),
        perceptual_roughness: 0.35,
        ..default()
    });
    let ember = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.30, 0.055),
        emissive: LinearRgba::rgb(12.0, 2.2, 0.18),
        perceptual_roughness: 0.24,
        ..default()
    });

    let broken_wall =
        server.load(GltfAssetLabel::Scene(0).from_asset("models/Dungeon_Broken_Wall.glb"));
    let column = server.load(GltfAssetLabel::Scene(0).from_asset("models/Dungeon_Column.glb"));
    let rubble = server.load(GltfAssetLabel::Scene(0).from_asset("models/Dungeon_Rubble.glb"));
    let torch = server.load(GltfAssetLabel::Scene(0).from_asset("models/Dungeon_Torch.glb"));
    let broken_floor =
        server.load(GltfAssetLabel::Scene(0).from_asset("models/Dungeon_Broken_Floor.glb"));
    let chest = server.load(GltfAssetLabel::Scene(0).from_asset("models/Dungeon_Chest.glb"));
    let barrel = server.load(GltfAssetLabel::Scene(0).from_asset("models/Dungeon_Barrel.glb"));
    let banner = server.load(GltfAssetLabel::Scene(0).from_asset("models/Dungeon_Banner.glb"));

    for (index, obstacle) in arena.obstacles().obstacles().iter().enumerate() {
        let center = obstacle.center;
        let half = obstacle.half_extents;
        let horizontal = half.x > half.y;
        let tangent = if horizontal { Vec2::X } else { Vec2::Y };
        let axis = if horizontal { Vec2::Y } else { Vec2::X };
        let inward = (-center).normalize_or_zero();
        let face_normal = if inward.dot(axis) >= 0.0 { axis } else { -axis };
        let face_depth = if horizontal { half.y } else { half.x };
        let face = center + face_normal * (face_depth + 7.0);
        let yaw = if horizontal {
            0.0
        } else {
            std::f32::consts::FRAC_PI_2
        };

        commands.spawn((
            MapScenery,
            Mesh3d(cube.clone()),
            MeshMaterial3d(stone_dark.clone()),
            Transform::from_translation(logical_to_world(center, 3.0)).with_scale(Vec3::new(
                half.x * 2.0 + 10.0,
                6.0,
                half.y * 2.0 + 10.0,
            )),
        ));
        commands.spawn((
            MapScenery,
            Mesh3d(cube.clone()),
            MeshMaterial3d(stone.clone()),
            Transform::from_translation(logical_to_world(center, 14.0)).with_scale(Vec3::new(
                half.x * 2.0,
                22.0,
                half.y * 2.0,
            )),
            MapOccluder {
                center,
                half,
                solid: stone.clone(),
                faded: faded.clone(),
            },
        ));
        for corner in [
            Vec2::new(-1.0, -1.0),
            Vec2::new(-1.0, 1.0),
            Vec2::new(1.0, -1.0),
            Vec2::new(1.0, 1.0),
        ] {
            let position = center + Vec2::new(corner.x * half.x, corner.y * half.y);
            commands.spawn((
                MapScenery,
                PropOccluder { center, half },
                WorldAssetRoot(column.clone()),
                Transform::from_translation(logical_to_world(position, 5.0))
                    .with_scale(Vec3::splat(14.0)),
            ));
        }
        commands.spawn((
            MapScenery,
            PropOccluder { center, half },
            WorldAssetRoot(broken_wall.clone()),
            Transform::from_translation(logical_to_world(face, 6.0))
                .with_rotation(Quat::from_rotation_y(yaw))
                .with_scale(Vec3::splat(16.0)),
        ));

        let rubble_position = center - face_normal * (face_depth + 28.0) + tangent * 20.0;
        commands.spawn((
            MapScenery,
            WorldAssetRoot(rubble.clone()),
            Transform::from_translation(logical_to_world(rubble_position, 2.0))
                .with_rotation(Quat::from_rotation_y(index as f32 * 0.73))
                .with_scale(Vec3::splat(14.0)),
        ));

        if index % 3 == 0 {
            let torch_position = face - tangent * 34.0;
            commands.spawn((
                MapScenery,
                PropOccluder { center, half },
                WorldAssetRoot(torch.clone()),
                Transform::from_translation(logical_to_world(torch_position, 5.0))
                    .with_scale(Vec3::splat(15.0)),
            ));
            commands.spawn((
                MapScenery,
                PointLight {
                    color: Color::srgb(1.0, 0.72, 0.42),
                    intensity: 1_800_000.0,
                    range: 240.0,
                    radius: 14.0,
                    shadow_maps_enabled: false,
                    ..default()
                },
                Transform::from_translation(logical_to_world(torch_position, 52.0)),
            ));
        }
        if index % 4 == 1 {
            let floor_position = center + face_normal * (face_depth + 86.0) + tangent * 45.0;
            commands.spawn((
                MapScenery,
                WorldAssetRoot(broken_floor.clone()),
                Transform::from_translation(logical_to_world(floor_position, 0.6))
                    .with_rotation(Quat::from_rotation_y(index as f32 * 0.91))
                    .with_scale(Vec3::splat(12.0)),
            ));
        }
        if index % 2 == 0 {
            let stash = center - face_normal * (face_depth + 48.0) - tangent * 26.0;
            commands.spawn((
                MapScenery,
                WorldAssetRoot(if index % 4 == 0 {
                    chest.clone()
                } else {
                    barrel.clone()
                }),
                Transform::from_translation(logical_to_world(stash, 2.0))
                    .with_rotation(Quat::from_rotation_y(yaw + 0.4))
                    .with_scale(Vec3::splat(14.0)),
            ));
        }
        if index % 3 == 1 {
            commands.spawn((
                MapScenery,
                PropOccluder { center, half },
                WorldAssetRoot(banner.clone()),
                Transform::from_translation(logical_to_world(face + tangent * 12.0, 28.0))
                    .with_rotation(Quat::from_rotation_y(yaw))
                    .with_scale(Vec3::splat(16.0)),
            ));
        }
    }

    spawn_center_ward(&mut commands, &mut meshes, &stone_dark, &ward, &ember);
    spawn_boundary(&mut commands, &cube, &stone_dark, &ward);
}

fn load_tiled_stone(server: &AssetServer) -> Handle<Image> {
    server
        .load_builder()
        .with_settings(|settings: &mut ImageLoaderSettings| {
            settings.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                address_mode_u: ImageAddressMode::Repeat,
                address_mode_v: ImageAddressMode::Repeat,
                ..default()
            });
        })
        .load("textures/stone_floor.png")
}

fn spawn_floor(
    commands: &mut Commands,
    server: &AssetServer,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    let material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.95, 0.94, 0.92),
        base_color_texture: Some(load_tiled_stone(server)),
        perceptual_roughness: 0.88,
        metallic: 0.04,
        reflectance: 0.20,
        ..default()
    });
    commands.spawn((
        MapScenery,
        Mesh3d(meshes.add(floor_mesh())),
        MeshMaterial3d(material),
    ));
}

fn floor_mesh() -> Mesh {
    let cells = ((ARENA_HALF * 2.0) / FLOOR_TILE) as i32;
    let mut positions = Vec::with_capacity((cells * cells * 4) as usize);
    let mut normals = Vec::with_capacity(positions.capacity());
    let mut tangents = Vec::with_capacity(positions.capacity());
    let mut uvs = Vec::with_capacity(positions.capacity());
    let mut indices = Vec::with_capacity((cells * cells * 6) as usize);

    for z in 0..cells {
        for x in 0..cells {
            let hash = tile_hash(x, z);
            let variation = (hash & 0xff) as f32 / 255.0;
            let x0 = -ARENA_HALF + x as f32 * FLOOR_TILE;
            let z0 = -ARENA_HALF + z as f32 * FLOOR_TILE;
            let x1 = -ARENA_HALF + (x + 1) as f32 * FLOOR_TILE;
            let z1 = -ARENA_HALF + (z + 1) as f32 * FLOOR_TILE;
            let height = 0.02 + variation * 0.08;
            let first = positions.len() as u32;
            positions.extend_from_slice(&[
                [x0, height, z0],
                [x1, height, z0],
                [x1, height, z1],
                [x0, height, z1],
            ]);
            normals.extend_from_slice(&[[0.0, 1.0, 0.0]; 4]);
            tangents.extend_from_slice(&[[1.0, 0.0, 0.0, 1.0]; 4]);
            let repeat = 0.0085;
            uvs.extend_from_slice(&[
                [x0 * repeat, z0 * repeat],
                [x1 * repeat, z0 * repeat],
                [x1 * repeat, z1 * repeat],
                [x0 * repeat, z1 * repeat],
            ]);
            indices.extend_from_slice(&[
                first,
                first + 3,
                first + 1,
                first + 1,
                first + 3,
                first + 2,
            ]);
        }
    }

    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, tangents)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_indices(Indices::U32(indices))
}

fn tile_hash(x: i32, z: i32) -> u32 {
    let mut value =
        (x as u32).wrapping_mul(0x9e37_79b9) ^ (z as u32).wrapping_mul(0x85eb_ca6b) ^ 0x5a17_2d4b;
    value ^= value >> 16;
    value = value.wrapping_mul(0x7feb_352d);
    value ^ (value >> 15)
}

fn spawn_center_ward(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    stone: &Handle<StandardMaterial>,
    ward: &Handle<StandardMaterial>,
    ember: &Handle<StandardMaterial>,
) {
    for (inner, outer) in [(136.0, 141.0), (58.0, 62.0)] {
        commands.spawn((
            MapScenery,
            Mesh3d(meshes.add(Torus::new(inner, outer))),
            MeshMaterial3d(ward.clone()),
            Transform::from_xyz(0.0, 1.0, 0.0),
        ));
    }
    let bar = meshes.add(Cuboid::new(38.0, 1.4, 4.0));
    for direction in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y] {
        let position = direction * 104.0;
        commands.spawn((
            MapScenery,
            Mesh3d(bar.clone()),
            MeshMaterial3d(ward.clone()),
            Transform::from_translation(logical_to_world(position, 1.0)).with_rotation(
                Quat::from_rotation_y(if direction.x == 0.0 {
                    std::f32::consts::FRAC_PI_2
                } else {
                    0.0
                }),
            ),
        ));
    }

    let brazier = meshes.add(Cylinder::new(8.0, 14.0));
    let flame = meshes.add(Sphere::new(5.5));
    for position in [
        Vec2::new(-230.0, -190.0),
        Vec2::new(230.0, -190.0),
        Vec2::new(-230.0, 190.0),
        Vec2::new(230.0, 190.0),
    ] {
        commands.spawn((
            MapScenery,
            Mesh3d(brazier.clone()),
            MeshMaterial3d(stone.clone()),
            Transform::from_translation(logical_to_world(position, 7.0)),
        ));
        commands.spawn((
            MapScenery,
            Mesh3d(flame.clone()),
            MeshMaterial3d(ember.clone()),
            Transform::from_translation(logical_to_world(position, 18.0))
                .with_scale(Vec3::new(0.72, 1.35, 0.72)),
        ));
        commands.spawn((
            MapScenery,
            PointLight {
                color: Color::srgb(1.0, 0.78, 0.48),
                intensity: 1_600_000.0,
                range: 240.0,
                radius: 14.0,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_translation(logical_to_world(position, 30.0)),
        ));
    }
}

fn spawn_boundary(
    commands: &mut Commands,
    cube: &Handle<Mesh>,
    stone: &Handle<StandardMaterial>,
    ward: &Handle<StandardMaterial>,
) {
    for side in [-1.0, 1.0] {
        for (scale, position) in [
            (
                Vec3::new(ARENA_HALF * 2.0, 32.0, 12.0),
                Vec3::new(0.0, 16.0, side * ARENA_HALF),
            ),
            (
                Vec3::new(12.0, 32.0, ARENA_HALF * 2.0),
                Vec3::new(side * ARENA_HALF, 16.0, 0.0),
            ),
        ] {
            commands.spawn((
                MapScenery,
                Mesh3d(cube.clone()),
                MeshMaterial3d(stone.clone()),
                Transform::from_translation(position).with_scale(scale),
            ));
        }
        for (scale, position) in [
            (
                Vec3::new(ARENA_HALF * 2.0, 2.0, 5.0),
                Vec3::new(0.0, 34.0, side * (ARENA_HALF - 7.0)),
            ),
            (
                Vec3::new(5.0, 2.0, ARENA_HALF * 2.0),
                Vec3::new(side * (ARENA_HALF - 7.0), 34.0, 0.0),
            ),
        ] {
            commands.spawn((
                MapScenery,
                Mesh3d(cube.clone()),
                MeshMaterial3d(ward.clone()),
                Transform::from_translation(position).with_scale(scale),
            ));
        }
    }
}

pub(super) fn fade_occluders(
    players: Query<&WorldPosition, With<Player>>,
    mut walls: Query<(&MapOccluder, &mut MeshMaterial3d<StandardMaterial>)>,
    mut props: Query<(&PropOccluder, &mut Visibility)>,
) {
    let Ok(player) = players.single() else {
        return;
    };
    for (wall, mut material) in &mut walls {
        let desired = if is_occluded(player.0, wall.center, wall.half) {
            &wall.faded
        } else {
            &wall.solid
        };
        if material.0 != *desired {
            material.0 = desired.clone();
        }
    }
    for (prop, mut visibility) in &mut props {
        visibility.set_if_neq(if is_occluded(player.0, prop.center, prop.half) {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
    }
}

fn is_occluded(player: Vec2, center: Vec2, half: Vec2) -> bool {
    let offset = player - center;
    offset.x.abs() < half.x + 35.0 && offset.y > 0.0 && offset.y < half.y + 130.0
}
