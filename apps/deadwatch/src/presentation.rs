mod adapters;
mod configuration;
mod feedback;
mod map;
mod menu;
mod particles;
mod weapons;

use std::f32::consts::FRAC_PI_4;
use survivors_presentation::{
    FollowCamera, PresentationClock, PresentationSet as Set, ViewPlugin, WorldCamera, WorldVisual,
    logical_to_world, models, sound, world_transform,
};

use bevy::camera::ScalingMode;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use crate::app_state::GameState;
use crate::game::{
    Elite, Enemy, EnemyKind, ExperienceGem, GameplayConfig, HealingPickup, Health, InactiveEnemy,
    InactiveExperienceGem, InactiveHealingPickup, InactiveProjectile, Invulnerability, Player,
    WorldPosition,
};
use configuration::refresh_actor_meshes;
use weapons::{attach_orbital_visuals, attach_projectile_visuals, setup_weapon_assets};

const CAMERA_OFFSET: Vec3 = Vec3::new(0.0, 680.0, 760.0);
const CAMERA_VIEW_HEIGHT: f32 = 820.0;
const GRID_SIZE: f32 = 80.0;
const GRID_EXTENT: f32 = 1_100.0;

pub struct PresentationPlugin;

impl Plugin for PresentationPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PresentationClock>()
            .init_resource::<models::ModelPolicy>()
            .insert_resource(adapters::model_catalog())
            .add_plugins((
                feedback::FeedbackPlugin,
                survivors_presentation::ability_fx::AbilityFxPlugin,
                sound::SoundPlugin,
                models::ModelPlugin,
                ViewPlugin,
                menu::MenuScenePlugin,
                particles::GameParticlesPlugin,
                survivors_presentation::skill_fx::SkillFxPlugin,
            ))
            .add_systems(Startup, (setup_scene, setup_weapon_assets, map::setup))
            .add_systems(
                Update,
                (
                    adapters::sync_policy.in_set(Set::Policy),
                    adapters::report_model_loads,
                ),
            )
            .configure_sets(
                PostUpdate,
                (Set::Proxies, Set::Models, Set::Sync, Set::Camera)
                    .run_if(not(in_state(GameState::Paused))),
            )
            .add_systems(
                PostUpdate,
                (
                    refresh_actor_meshes,
                    setup_weapon_assets,
                    hide_inactive_visuals,
                    attach_player_visual,
                    attach_enemy_visuals,
                    attach_projectile_visuals,
                    attach_orbital_visuals,
                    attach_gem_visuals,
                    attach_healing_visuals,
                )
                    .chain()
                    .in_set(Set::Proxies),
            )
            .add_systems(PostUpdate, map::fade_occluders.in_set(Set::Sync))
            .add_systems(
                PostUpdate,
                (animate_visuals, draw_world_grid)
                    .chain()
                    .in_set(Set::Camera),
            );
    }
}

#[derive(Resource)]
struct VisualAssets {
    player_mesh: Handle<Mesh>,
    player_marker_mesh: Handle<Mesh>,
    walker_mesh: Handle<Mesh>,
    brute_mesh: Handle<Mesh>,
    hunter_mesh: Handle<Mesh>,
    gem_mesh: Handle<Mesh>,
    healing_mesh: Handle<Mesh>,
    player_material: Handle<StandardMaterial>,
    player_marker_material: Handle<StandardMaterial>,
    walker_material: Handle<StandardMaterial>,
    brute_material: Handle<StandardMaterial>,
    hunter_material: Handle<StandardMaterial>,
    elite_material: Handle<StandardMaterial>,
    gem_material: Handle<StandardMaterial>,
    healing_material: Handle<StandardMaterial>,
}

fn setup_scene(
    mut commands: Commands,
    config: Res<GameplayConfig>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(GlobalAmbientLight {
        color: Color::srgb(0.70, 0.78, 0.82),
        brightness: 260.0,
        ..default()
    });
    commands.spawn((
        DirectionalLight {
            illuminance: 3_200.0,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::default().looking_to(Vec3::new(-0.8, -1.2, -0.5), Vec3::Y),
    ));
    commands.spawn((
        Camera3d::default(),
        Projection::from(OrthographicProjection {
            scaling_mode: ScalingMode::FixedVertical {
                viewport_height: CAMERA_VIEW_HEIGHT,
            },
            far: 3_000.0,
            ..OrthographicProjection::default_3d()
        }),
        Transform::from_translation(CAMERA_OFFSET).looking_at(Vec3::ZERO, Vec3::Y),
        Msaa::Sample2,
        WorldCamera,
        FollowCamera {
            offset: CAMERA_OFFSET,
            response: 9.0,
        },
    ));

    let ground_material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.045, 0.055, 0.057),
        perceptual_roughness: 0.96,
        metallic: 0.0,
        ..default()
    });
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(30_000.0, 30_000.0))),
        MeshMaterial3d(ground_material),
    ));

    commands.insert_resource(VisualAssets {
        player_mesh: meshes.add(Capsule3d::new(config.player.radius * 0.70, 12.0)),
        player_marker_mesh: meshes.add(Cuboid::new(
            config.player.radius * 0.55,
            5.0,
            config.player.radius * 0.75,
        )),
        walker_mesh: meshes.add(Cylinder::new(config.enemies.base_radius, 28.0)),
        brute_mesh: meshes.add(Cylinder::new(config.enemies.base_radius, 34.0)),
        hunter_mesh: meshes.add(Cone::new(config.enemies.base_radius, 34.0)),
        gem_mesh: meshes.add(Cuboid::from_length(12.0)),
        healing_mesh: meshes.add(healing_mesh()),
        player_material: materials.add(surface(Color::srgb(0.12, 0.82, 0.55), 0.32)),
        player_marker_material: materials.add(surface(Color::srgb(0.82, 1.0, 0.92), 0.10)),
        walker_material: materials.add(surface(Color::srgb(0.92, 0.18, 0.16), 0.18)),
        brute_material: materials.add(surface(Color::srgb(0.58, 0.12, 0.46), 0.30)),
        hunter_material: materials.add(surface(Color::srgb(1.0, 0.43, 0.06), 0.08)),
        elite_material: materials.add(surface(Color::srgb(0.96, 0.74, 0.12), 0.62)),
        gem_material: materials.add(surface(Color::srgb(0.10, 0.60, 1.0), 0.38)),
        healing_material: materials.add(surface(Color::srgb(0.18, 0.92, 0.38), 0.18)),
    });
}

fn surface(color: Color, metallic: f32) -> StandardMaterial {
    StandardMaterial {
        base_color: color,
        perceptual_roughness: 0.52,
        metallic,
        ..default()
    }
}
fn healing_mesh() -> Mesh {
    let mut mesh = Mesh::from(Cuboid::new(6.0, 22.0, 6.0));
    mesh.merge(&Mesh::from(Cuboid::new(20.0, 6.0, 6.0)))
        .expect("matching cross geometry");
    mesh
}

fn attach_player_visual(
    mut commands: Commands,
    assets: Res<VisualAssets>,
    config: Res<GameplayConfig>,
    players: Query<(Entity, &WorldPosition), Added<Player>>,
) {
    for (entity, position) in &players {
        let center_height = config.player.radius;
        commands
            .entity(entity)
            .insert((
                Mesh3d(assets.player_mesh.clone()),
                MeshMaterial3d(assets.player_material.clone()),
                world_transform(position.0, center_height),
                WorldVisual::at_height(center_height),
                models::ModelActor(0),
                survivors_presentation::interpolation::InterpolatedVisual::default(),
            ))
            .with_child((
                Mesh3d(assets.player_marker_mesh.clone()),
                MeshMaterial3d(assets.player_marker_material.clone()),
                Transform::from_xyz(0.0, 5.0, config.player.radius * 0.72),
            ));
    }
}

#[allow(clippy::type_complexity)]
fn attach_enemy_visuals(
    mut commands: Commands,
    assets: Res<VisualAssets>,
    config: Res<GameplayConfig>,
    enemies: Query<
        (
            Entity,
            &Enemy,
            &WorldPosition,
            Option<&Elite>,
            Option<&crate::game::Boss>,
            &crate::game::Collider,
        ),
        Added<Enemy>,
    >,
) {
    for (entity, enemy, position, elite, boss, collider) in &enemies {
        let (mesh, material, base_height) = match enemy.kind {
            EnemyKind::Walker => (&assets.walker_mesh, &assets.walker_material, 14.0),
            EnemyKind::Brute => (&assets.brute_mesh, &assets.brute_material, 17.0),
            EnemyKind::Hunter => (&assets.hunter_mesh, &assets.hunter_material, 17.0),
        };
        let material = if elite.is_some() {
            &assets.elite_material
        } else {
            material
        };
        let scale = collider.radius / config.enemies.base_radius;
        let center_height = base_height * scale;
        commands.entity(entity).insert((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            world_transform(position.0, center_height).with_scale(Vec3::splat(scale)),
            WorldVisual::at_height(center_height),
            models::ModelActor(1),
            models::ModelPriority(if boss.is_some() {
                200
            } else if elite.is_some() {
                100
            } else {
                0
            }),
            survivors_presentation::interpolation::InterpolatedVisual::default(),
            Visibility::Visible,
        ));
    }
}

fn attach_gem_visuals(
    mut commands: Commands,
    assets: Res<VisualAssets>,
    gems: Query<(Entity, &WorldPosition), Added<ExperienceGem>>,
) {
    for (entity, position) in &gems {
        let mut visual = WorldVisual::at_height(10.0);
        visual.rotation_offset = Quat::from_rotation_z(FRAC_PI_4);
        commands.entity(entity).insert((
            Mesh3d(assets.gem_mesh.clone()),
            MeshMaterial3d(assets.gem_material.clone()),
            world_transform(position.0, visual.center_height).with_rotation(visual.rotation_offset),
            visual,
            Visibility::Visible,
            NotShadowCaster,
        ));
    }
}

fn attach_healing_visuals(
    mut commands: Commands,
    assets: Res<VisualAssets>,
    pickups: Query<(Entity, &WorldPosition), Added<HealingPickup>>,
) {
    for (entity, position) in &pickups {
        commands.entity(entity).insert((
            Mesh3d(assets.healing_mesh.clone()),
            MeshMaterial3d(assets.healing_material.clone()),
            world_transform(position.0, 11.0),
            WorldVisual::at_height(11.0),
            Visibility::Visible,
            NotShadowCaster,
        ));
    }
}

#[allow(clippy::type_complexity)]
fn hide_inactive_visuals(
    mut visuals: Query<
        &mut Visibility,
        Or<(
            Added<InactiveEnemy>,
            Added<InactiveProjectile>,
            Added<InactiveExperienceGem>,
            Added<InactiveHealingPickup>,
        )>,
    >,
) {
    for mut visibility in &mut visuals {
        *visibility = Visibility::Hidden;
    }
}

#[allow(clippy::type_complexity)]
fn animate_visuals(
    time: Res<Time>,
    mut players: Query<(&Health, &Invulnerability, &mut Visibility), With<Player>>,
    mut gems: Query<(&WorldVisual, &mut Transform), (With<ExperienceGem>, Without<Player>)>,
) {
    for (health, invulnerability, mut visibility) in &mut players {
        let next = if health.current > 0.0
            && invulnerability.remaining > 0.0
            && (time.elapsed_secs() * 18.0) as i32 % 2 == 0
        {
            Visibility::Hidden
        } else {
            Visibility::Visible
        };
        visibility.set_if_neq(next);
    }

    for (visual, mut transform) in &mut gems {
        transform.translation.y = visual.center_height + (time.elapsed_secs() * 4.0).sin() * 2.0;
        transform.rotation =
            Quat::from_rotation_y(time.elapsed_secs() * 2.8) * visual.rotation_offset;
    }
}

fn draw_world_grid(mut gizmos: Gizmos, players: Query<&WorldPosition, With<Player>>) {
    let Ok(player) = players.single() else {
        return;
    };
    let min = player.0 - Vec2::splat(GRID_EXTENT);
    let max = player.0 + Vec2::splat(GRID_EXTENT);
    let start_x = (min.x / GRID_SIZE).floor() * GRID_SIZE;
    let start_y = (min.y / GRID_SIZE).floor() * GRID_SIZE;
    let color = Color::srgba(0.48, 0.58, 0.59, 0.17);

    let mut x = start_x;
    while x <= max.x {
        gizmos.line(
            logical_to_world(Vec2::new(x, min.y), 0.25),
            logical_to_world(Vec2::new(x, max.y), 0.25),
            color,
        );
        x += GRID_SIZE;
    }

    let mut y = start_y;
    while y <= max.y {
        gizmos.line(
            logical_to_world(Vec2::new(min.x, y), 0.25),
            logical_to_world(Vec2::new(max.x, y), 0.25),
            color,
        );
        y += GRID_SIZE;
    }
}
