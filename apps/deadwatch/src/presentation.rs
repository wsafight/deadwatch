mod adapters;
mod audio;
mod feedback;
mod map;
mod menu;
mod particles;
mod polish;
mod sprites;
mod vfx;
mod vfx_art_events;
mod vfx_arts;
mod vfx_enemies;
mod vfx_enemy_skills;
mod vfx_skills;
mod visuals;
mod weapons;

use survivors_presentation::{
    FollowCamera, PresentationClock, PresentationSet as Set, ViewPlugin, WorldCamera,
    logical_to_world, models, sound,
};

use bevy::{
    anti_alias::fxaa::Fxaa,
    camera::ScalingMode,
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    light::DirectionalLightShadowMap,
    post_process::bloom::Bloom,
    prelude::*,
    render::view::{ColorGrading, ColorGradingGlobal, ColorGradingSection},
};

use crate::app_state::GameState;
use visuals::{
    animate_visuals, attach_altar_visuals, attach_enemy_visuals, attach_gem_visuals,
    attach_gold_visuals, attach_healing_visuals, attach_player_visual, attach_prop_visuals,
    hide_inactive_visuals,
};
use weapons::{
    attach_orbital_visuals, attach_projectile_visuals, emit_weapon_trails, orient_weapon_visuals,
    setup_weapon_assets,
};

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
                vfx::CombatVfxPlugin,
                survivors_presentation::skill_fx::SkillFxPlugin,
            ))
            .add_systems(
                Startup,
                (
                    setup_scene,
                    setup_weapon_assets,
                    sprites::setup_sprite_assets,
                    map::setup,
                ),
            )
            .add_systems(
                Update,
                (
                    adapters::sync_policy.in_set(Set::Policy),
                    adapters::report_model_loads,
                    emit_weapon_trails,
                    sync_curse_lighting,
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
                    attach_prop_visuals,
                )
                    .chain()
                    .in_set(Set::Proxies),
            )
            .add_systems(PostUpdate, map::fade_occluders.in_set(Set::Sync))
            .add_systems(
                PostUpdate,
                (
                    animate_visuals,
                    orient_weapon_visuals,
                    sprites::trigger_hit_flash,
                    sprites::update_hd2d_billboards,
                    sprites::rotate_runes,
                )
                    .chain()
                    .in_set(Set::Camera),
            );
    }
}

fn sync_curse_lighting(
    curse: Res<crate::game::curse::RunCurse>,
    mut ambient: ResMut<GlobalAmbientLight>,
    mut lights: Query<&mut DirectionalLight>,
    mut last: Local<Option<crate::game::curse::CurseTier>>,
) {
    if *last == Some(curse.tier) {
        return;
    }
    *last = Some(curse.tier);
    let (amb_col, amb_bright, dir_col) = match curse.tier {
        crate::game::curse::CurseTier::Standard => (
            Color::srgb(0.60, 0.64, 0.76),
            210.0,
            Color::srgb(0.96, 0.90, 0.80),
        ),
        crate::game::curse::CurseTier::BloodMoon => (
            Color::srgb(0.78, 0.36, 0.34),
            195.0,
            Color::srgb(1.0, 0.62, 0.52),
        ),
        crate::game::curse::CurseTier::Abyss => (
            Color::srgb(0.52, 0.38, 0.82),
            185.0,
            Color::srgb(0.74, 0.64, 1.0),
        ),
    };
    ambient.color = amb_col;
    ambient.brightness = amb_bright;
    for mut light in &mut lights {
        light.color = dir_col;
    }
}

#[derive(Resource)]
struct VisualAssets {
    gem_mesh: Handle<Mesh>,
    gold_mesh: Handle<Mesh>,
    healing_mesh: Handle<Mesh>,
    gem_material: Handle<StandardMaterial>,
    gold_material: Handle<StandardMaterial>,
    healing_material: Handle<StandardMaterial>,
    altar_material: Handle<StandardMaterial>,
}

fn setup_scene(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(GlobalAmbientLight {
        color: Color::srgb(0.72, 0.75, 0.82),
        brightness: 460.0,
        ..default()
    });
    commands.spawn((
        DirectionalLight {
            color: Color::srgb(0.98, 0.94, 0.88),
            illuminance: 7_800.0,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::default().looking_to(Vec3::new(0.35, -1.15, -0.55), Vec3::Y),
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
        gem_mesh: meshes.add(Sphere::new(5.2)),
        gold_mesh: meshes.add(Cylinder::new(5.4, 1.6)),
        healing_mesh: meshes.add(healing_mesh()),
        gem_material: materials.add(glow(Color::srgb(0.35, 0.78, 1.0), 10.0)),
        gold_material: materials.add(glow(Color::srgb(1.0, 0.78, 0.22), 8.0)),
        healing_material: materials.add(glow(Color::srgb(0.25, 1.0, 0.48), 8.0)),
        altar_material: materials.add(glow(Color::srgb(0.35, 0.95, 0.62), 7.0)),
    });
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
