mod adapters;
mod audio;
mod configuration;
mod feedback;
mod map;
mod menu;
mod particles;
mod polish;
mod weapons;

use std::f32::consts::FRAC_PI_4;
use survivors_presentation::{
    FollowCamera, PresentationClock, PresentationSet as Set, ViewPlugin, WorldCamera, WorldVisual,
    facing_rotation, logical_to_world, models, sound, world_transform,
};

use bevy::{
    anti_alias::fxaa::Fxaa,
    camera::ScalingMode,
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    light::{DirectionalLightShadowMap, NotShadowCaster},
    post_process::bloom::Bloom,
    prelude::*,
    render::view::{ColorGrading, ColorGradingGlobal, ColorGradingSection},
};

use crate::app_state::GameState;
use crate::game::{
    AltarKind, Boss, Elite, Enemy, EnemyAction, EnemyKind, ExperienceGem, Facing, GameplayConfig,
    GoldPickup, HealingPickup, Health, InactiveEnemy, InactiveExperienceGem, InactiveGoldPickup,
    InactiveHealingPickup, InactiveProjectile, Invulnerability, Player, RunKit, WorldAltar,
    WorldPosition,
};
use configuration::refresh_actor_meshes;
use weapons::{attach_orbital_visuals, attach_projectile_visuals, setup_weapon_assets};

const CAMERA_OFFSET: Vec3 = Vec3::new(0.0, 680.0, 760.0);
const CAMERA_VIEW_HEIGHT: f32 = 820.0;

pub struct PresentationPlugin;

impl Plugin for PresentationPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PresentationClock>()
            .init_resource::<models::ModelPolicy>()
            .insert_resource(adapters::model_catalog())
            .insert_resource(DirectionalLightShadowMap { size: 2048 })
            .add_plugins((
                feedback::FeedbackPlugin,
                survivors_presentation::ability_fx::AbilityFxPlugin,
                sound::SoundPlugin,
                audio::GameAudioPlugin,
                polish::GamePolishPlugin,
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
                    attach_gold_visuals,
                    attach_healing_visuals,
                    attach_altar_visuals,
                    sync_telegraphs,
                )
                    .chain()
                    .in_set(Set::Proxies),
            )
            .add_systems(PostUpdate, map::fade_occluders.in_set(Set::Sync))
            .add_systems(PostUpdate, animate_visuals.in_set(Set::Camera));
    }
}

#[derive(Resource)]
struct VisualAssets {
    player_mesh: Handle<Mesh>,
    player_marker_mesh: Handle<Mesh>,
    elite_marker_mesh: Handle<Mesh>,
    walker_mesh: Handle<Mesh>,
    brute_mesh: Handle<Mesh>,
    hunter_mesh: Handle<Mesh>,
    gem_mesh: Handle<Mesh>,
    gold_mesh: Handle<Mesh>,
    healing_mesh: Handle<Mesh>,
    player_material: Handle<StandardMaterial>,
    elite_marker_material: Handle<StandardMaterial>,
    walker_material: Handle<StandardMaterial>,
    brute_material: Handle<StandardMaterial>,
    hunter_material: Handle<StandardMaterial>,
    elite_material: Handle<StandardMaterial>,
    armored_material: Handle<StandardMaterial>,
    swift_material: Handle<StandardMaterial>,
    volatile_material: Handle<StandardMaterial>,
    commander_material: Handle<StandardMaterial>,
    gem_material: Handle<StandardMaterial>,
    gold_material: Handle<StandardMaterial>,
    healing_material: Handle<StandardMaterial>,
    telegraph_mesh: Handle<Mesh>,
    telegraph_material: Handle<StandardMaterial>,
    altar_material: Handle<StandardMaterial>,
}

fn setup_scene(
    mut commands: Commands,
    config: Res<GameplayConfig>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(GlobalAmbientLight {
        color: Color::srgb(0.72, 0.70, 0.66),
        brightness: 210.0,
        ..default()
    });
    commands.spawn((
        DirectionalLight {
            color: Color::srgb(1.0, 0.96, 0.90),
            illuminance: 6_200.0,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::default().looking_to(Vec3::new(-0.65, -1.25, -0.35), Vec3::Y),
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
        Msaa::Off,
        Fxaa::default(),
        Tonemapping::TonyMcMapface,
        DebandDither::Enabled,
        Bloom {
            intensity: 0.05,
            ..Bloom::NATURAL
        },
        ColorGrading {
            global: ColorGradingGlobal {
                exposure: 0.12,
                temperature: 0.02,
                tint: 0.0,
                post_saturation: 0.96,
                ..default()
            },
            shadows: ColorGradingSection {
                saturation: 0.86,
                contrast: 1.08,
                ..default()
            },
            midtones: ColorGradingSection {
                contrast: 1.04,
                ..default()
            },
            ..default()
        },
        DistanceFog {
            color: Color::srgba(0.08, 0.08, 0.075, 0.42),
            directional_light_color: Color::srgba(0.22, 0.20, 0.16, 0.12),
            directional_light_exponent: 16.0,
            falloff: FogFalloff::Linear {
                start: 1_050.0,
                end: 1_900.0,
            },
        },
        WorldCamera,
        FollowCamera {
            offset: CAMERA_OFFSET,
            response: 9.0,
        },
    ));

    let ground_material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.16, 0.15, 0.14),
        perceptual_roughness: 0.96,
        metallic: 0.0,
        ..default()
    });
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(30_000.0, 30_000.0))),
        MeshMaterial3d(ground_material),
        Transform::from_xyz(0.0, -0.35, 0.0),
        map::MapScenery,
    ));

    commands.insert_resource(VisualAssets {
        player_mesh: meshes.add(Capsule3d::new(config.player.radius * 0.70, 12.0)),
        player_marker_mesh: meshes.add(Torus::new(
            config.player.radius * 0.88,
            config.player.radius * 1.08,
        )),
        elite_marker_mesh: meshes.add(Torus::new(
            config.enemies.base_radius * 1.05,
            config.enemies.base_radius * 1.24,
        )),
        walker_mesh: meshes.add(Cylinder::new(config.enemies.base_radius, 28.0)),
        brute_mesh: meshes.add(Cylinder::new(config.enemies.base_radius, 34.0)),
        hunter_mesh: meshes.add(Cone::new(config.enemies.base_radius, 34.0)),
        gem_mesh: meshes.add(Sphere::new(5.2)),
        gold_mesh: meshes.add(Cylinder::new(5.4, 1.6)),
        healing_mesh: meshes.add(healing_mesh()),
        player_material: materials.add(surface(Color::srgb(0.12, 0.82, 0.55), 0.32)),
        elite_marker_material: materials.add(glow(Color::srgb(1.0, 0.46, 0.12), 9.0)),
        walker_material: materials.add(surface(Color::srgb(0.92, 0.18, 0.16), 0.18)),
        brute_material: materials.add(surface(Color::srgb(0.58, 0.12, 0.46), 0.30)),
        hunter_material: materials.add(surface(Color::srgb(1.0, 0.43, 0.06), 0.08)),
        elite_material: materials.add(glow(Color::srgb(0.96, 0.46, 0.10), 4.0)),
        armored_material: materials.add(glow(Color::srgb(0.45, 0.55, 0.72), 3.0)),
        swift_material: materials.add(glow(Color::srgb(0.20, 0.85, 0.90), 4.0)),
        volatile_material: materials.add(glow(Color::srgb(0.95, 0.85, 0.15), 5.0)),
        commander_material: materials.add(glow(Color::srgb(0.72, 0.28, 0.88), 4.0)),
        gem_material: materials.add(glow(Color::srgb(0.35, 0.78, 1.0), 10.0)),
        gold_material: materials.add(glow(Color::srgb(1.0, 0.78, 0.22), 8.0)),
        healing_material: materials.add(glow(Color::srgb(0.25, 1.0, 0.48), 8.0)),
        telegraph_mesh: meshes.add(Cuboid::new(18.0, 1.4, 110.0)),
        telegraph_material: materials.add(StandardMaterial {
            base_color: Color::srgba(1.0, 0.55, 0.12, 0.55),
            emissive: LinearRgba::rgb(4.0, 1.6, 0.2),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        }),
        altar_material: materials.add(glow(Color::srgb(0.35, 0.95, 0.62), 7.0)),
    });
}

#[derive(Component)]
struct AttackTelegraph(Entity);

fn surface(color: Color, metallic: f32) -> StandardMaterial {
    StandardMaterial {
        base_color: color,
        perceptual_roughness: 0.52,
        metallic,
        ..default()
    }
}
fn glow(color: Color, strength: f32) -> StandardMaterial {
    StandardMaterial {
        base_color: color,
        emissive: LinearRgba::from(color) * strength,
        perceptual_roughness: 0.34,
        metallic: 0.18,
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
    mut materials: ResMut<Assets<StandardMaterial>>,
    config: Res<GameplayConfig>,
    kit: Res<RunKit>,
    players: Query<(Entity, &WorldPosition), Added<Player>>,
) {
    let loadout = kit.loadout.as_ref().map_or("survivor", |id| id.as_str());
    let model = adapters::player_model_index(loadout);
    let (ring_color, lantern_color) = polish::hero_visual_palette(loadout);
    for (entity, position) in &players {
        let center_height = config.player.radius;
        let ring_material = materials.add(glow(ring_color, 8.0));
        commands
            .entity(entity)
            .insert((
                Mesh3d(assets.player_mesh.clone()),
                MeshMaterial3d(assets.player_material.clone()),
                world_transform(position.0, center_height),
                WorldVisual::at_height(center_height),
                models::ModelActor(model),
                survivors_presentation::interpolation::InterpolatedVisual::default(),
            ))
            .with_child((
                Mesh3d(assets.player_marker_mesh.clone()),
                MeshMaterial3d(ring_material),
                Transform::from_xyz(0.0, -center_height + 2.0, 0.0),
                NotShadowCaster,
            ))
            .with_child((
                PointLight {
                    color: lantern_color,
                    intensity: 12_000.0,
                    range: 120.0,
                    radius: 18.0,
                    shadow_maps_enabled: false,
                    ..default()
                },
                Transform::from_xyz(0.0, 42.0, 0.0),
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
            Option<&crate::game::EliteAffix>,
            Option<&crate::game::Boss>,
            &crate::game::Collider,
        ),
        Added<Enemy>,
    >,
) {
    for (entity, enemy, position, elite, affix, boss, collider) in &enemies {
        let (mesh, material, base_height, model) = match enemy.kind {
            EnemyKind::Walker => (&assets.walker_mesh, &assets.walker_material, 14.0, 1),
            EnemyKind::Brute => (&assets.brute_mesh, &assets.brute_material, 17.0, 2),
            EnemyKind::Hunter => (&assets.hunter_mesh, &assets.hunter_material, 17.0, 3),
            EnemyKind::Ranged => (&assets.hunter_mesh, &assets.hunter_material, 16.0, 3),
            EnemyKind::Exploder => (&assets.walker_mesh, &assets.walker_material, 15.0, 1),
        };
        let material = match affix {
            Some(crate::game::EliteAffix::Armored) => &assets.armored_material,
            Some(crate::game::EliteAffix::Swift) => &assets.swift_material,
            Some(crate::game::EliteAffix::Volatile) => &assets.volatile_material,
            Some(crate::game::EliteAffix::Commander) => &assets.commander_material,
            None if elite.is_some() => &assets.elite_material,
            None => material,
        };
        let scale = collider.radius / config.enemies.base_radius;
        let center_height = base_height * scale;
        let mut actor = commands.entity(entity);
        actor.insert((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            world_transform(position.0, center_height).with_scale(Vec3::splat(scale)),
            WorldVisual::at_height(center_height),
            models::ModelActor(model),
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
        if elite.is_some() {
            actor.with_child((
                Mesh3d(assets.elite_marker_mesh.clone()),
                MeshMaterial3d(assets.elite_marker_material.clone()),
                Transform::from_xyz(0.0, -center_height / scale + 2.0, 0.0),
                NotShadowCaster,
            ));
        }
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

fn attach_gold_visuals(
    mut commands: Commands,
    assets: Res<VisualAssets>,
    golds: Query<(Entity, &WorldPosition), Added<GoldPickup>>,
) {
    for (entity, position) in &golds {
        commands.entity(entity).insert((
            Mesh3d(assets.gold_mesh.clone()),
            MeshMaterial3d(assets.gold_material.clone()),
            world_transform(position.0, 4.0),
            WorldVisual::at_height(4.0),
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

fn attach_altar_visuals(
    mut commands: Commands,
    assets: Res<VisualAssets>,
    altars: Query<(Entity, &WorldPosition, &WorldAltar), Added<WorldAltar>>,
) {
    for (entity, position, altar) in &altars {
        let material = match altar.kind {
            AltarKind::Healing => assets.altar_material.clone(),
            AltarKind::Overdrive => assets.gem_material.clone(),
            AltarKind::Greed => assets.gold_material.clone(),
        };
        commands.entity(entity).insert((
            Mesh3d(assets.healing_mesh.clone()),
            MeshMaterial3d(material),
            world_transform(position.0, 16.0).with_scale(Vec3::splat(1.6)),
            WorldVisual::at_height(16.0),
            Visibility::Visible,
            NotShadowCaster,
        ));
    }
}

fn sync_telegraphs(
    mut commands: Commands,
    assets: Res<VisualAssets>,
    enemies: Query<
        (
            Entity,
            &WorldPosition,
            &Facing,
            &EnemyAction,
            Option<&Boss>,
            Option<&Enemy>,
        ),
        Without<AttackTelegraph>,
    >,
    existing: Query<(Entity, &AttackTelegraph), Without<EnemyAction>>,
) {
    let mut needed = std::collections::HashSet::new();
    for (entity, position, facing, action, boss, enemy) in &enemies {
        let winding = if boss.is_some() {
            let timer = boss.map(|b| b.timer).unwrap_or(0.0);
            (3.0..4.0).contains(&timer)
        } else {
            let windup = match enemy.map(|e| e.kind) {
                Some(EnemyKind::Hunter) => 0.7,
                Some(EnemyKind::Brute) => 0.8,
                Some(EnemyKind::Ranged) => 0.7,
                Some(EnemyKind::Exploder) => 0.8,
                _ => 0.0,
            };
            windup > 0.0 && action.phase == 1 && action.timer < windup
        };
        if !winding {
            continue;
        }
        needed.insert(entity);
        let dir = facing.0.normalize_or_zero();
        let mut transform = world_transform(position.0 + dir * 55.0, 1.4);
        transform.rotation = facing_rotation(if dir == Vec2::ZERO { Vec2::Y } else { dir });
        if let Some((telegraph, _)) = existing.iter().find(|(_, mark)| mark.0 == entity) {
            commands.entity(telegraph).insert(transform);
        } else {
            commands.spawn((
                AttackTelegraph(entity),
                Mesh3d(assets.telegraph_mesh.clone()),
                MeshMaterial3d(assets.telegraph_material.clone()),
                transform,
                NotShadowCaster,
                Visibility::Visible,
            ));
        }
    }
    for (telegraph, mark) in &existing {
        if !needed.contains(&mark.0) {
            commands.entity(telegraph).try_despawn();
        }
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
            Added<InactiveGoldPickup>,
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
    mut gems: Query<
        (&WorldVisual, &mut Transform),
        (Or<(With<ExperienceGem>, With<GoldPickup>)>, Without<Player>),
    >,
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
