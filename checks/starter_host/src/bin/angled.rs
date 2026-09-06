use bevy::{camera::ScalingMode, prelude::*};
use survivors_core::WorldPosition;
use survivors_gameplay::{ExperienceGem, Player, Projectile};
use survivors_presentation::{interpolation::InterpolatedVisual, models::*, *};
use survivors_starter_host::{StarterGamePlugin, Target, controls};

fn main() {
    let assets =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/deadwatch/assets");
    App::new()
        .add_plugins(DefaultPlugins.set(AssetPlugin {
            file_path: assets.to_string_lossy().into_owned(),
            ..default()
        }))
        .insert_resource(ModelCatalog(vec![
            ModelSource {
                path: "models/Rogue.glb".into(),
                animations: ["Idle", "Running_A", "Death_A"].map(str::to_owned),
                scale: 24.0,
            },
            ModelSource {
                path: "models/Skeleton_Minion.glb".into(),
                animations: ["Idle", "Walking_D_Skeletons", "Death_A"].map(str::to_owned),
                scale: 24.0,
            },
        ]))
        .add_plugins((StarterGamePlugin, ViewPlugin, ModelPlugin))
        .add_systems(Startup, scene)
        .add_systems(
            PreUpdate,
            controls::keyboard
                .after(bevy::input::InputSystems)
                .before(survivors_starter_host::StarterReset),
        )
        .add_systems(Update, controls::clock.in_set(PresentationSet::Policy))
        .add_systems(
            PostUpdate,
            (controls::hide_inactive, visuals)
                .chain()
                .in_set(PresentationSet::Proxies),
        )
        .run();
}
#[derive(Resource)]
struct Proxies {
    mesh: Handle<Mesh>,
    material: Handle<StandardMaterial>,
}
fn scene(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let offset = Vec3::new(0.0, 450.0, 520.0);
    commands.spawn((
        Camera3d::default(),
        WorldCamera,
        FollowCamera {
            offset,
            response: 9.0,
        },
        Projection::from(OrthographicProjection {
            scaling_mode: ScalingMode::FixedVertical {
                viewport_height: 700.0,
            },
            ..OrthographicProjection::default_3d()
        }),
        Transform::from_translation(offset).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        DirectionalLight {
            illuminance: 6000.0,
            ..default()
        },
        Transform::default().looking_to(Vec3::new(-1.0, -2.0, -1.0), Vec3::Y),
    ));
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(1400.0, 1400.0))),
        MeshMaterial3d(materials.add(Color::srgb(0.12, 0.2, 0.16))),
    ));
    commands.insert_resource(Proxies {
        mesh: meshes.add(Sphere::new(12.0)),
        material: materials.add(Color::srgb(0.8, 0.6, 0.2)),
    });
}
#[allow(clippy::type_complexity)]
fn visuals(
    mut commands: Commands,
    proxy: Res<Proxies>,
    actors: Query<
        (Entity, &WorldPosition, Option<&Player>, Option<&Target>),
        Or<(
            Added<Player>,
            Added<Target>,
            Added<Projectile>,
            Added<ExperienceGem>,
        )>,
    >,
) {
    for (entity, position, player, target) in &actors {
        commands.entity(entity).insert((
            Mesh3d(proxy.mesh.clone()),
            MeshMaterial3d(proxy.material.clone()),
            world_transform(position.0, 12.0),
            WorldVisual::at_height(12.0),
            InterpolatedVisual::default(),
            Visibility::Visible,
        ));
        if player.is_some() || target.is_some() {
            commands
                .entity(entity)
                .insert(ModelActor(usize::from(player.is_none())));
        }
    }
}
