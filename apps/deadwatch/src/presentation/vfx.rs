use bevy::{light::NotShadowCaster, prelude::*};
use survivors_gameplay::ActorDefeated;
use survivors_presentation::logical_to_world;

use super::vfx_skills::{spawn_cast_skill_vfx, spawn_hero_skill_vfx};
use crate::{
    app_state::GameState,
    game::{Player, RunStats, WorldPosition, props::MagnetSurge},
};

pub struct CombatVfxPlugin;

impl Plugin for CombatVfxPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_vfx_meshes).add_systems(
            Update,
            (
                spawn_cast_skill_vfx,
                spawn_hero_skill_vfx,
                spawn_level_up_vfx,
                spawn_defeat_vfx,
                spawn_magnet_vfx,
                tick_transient_vfx,
                tick_transient_lights,
            )
                .run_if(not(in_state(GameState::Paused))),
        );
    }
}

#[derive(Resource)]
pub(super) struct VfxMeshes {
    pub ring: Handle<Mesh>,
    pub disc: Handle<Mesh>,
    pub pillar: Handle<Mesh>,
    pub orb: Handle<Mesh>,
    pub spike: Handle<Mesh>,
}

#[derive(Component)]
struct TransientVfx {
    age: f32,
    lifetime: f32,
    start_scale: Vec3,
    end_scale: Vec3,
    spin: f32,
    rise: f32,
    base_alpha: f32,
    base_emissive: LinearRgba,
    material: Handle<StandardMaterial>,
}

#[derive(Component)]
struct TransientLight {
    age: f32,
    lifetime: f32,
    peak_intensity: f32,
}

pub(super) struct VfxSpec {
    pub pos: Vec3,
    pub rot: Quat,
    pub start: Vec3,
    pub end: Vec3,
    pub life: f32,
    pub spin: f32,
    pub rise: f32,
    pub color: Color,
    pub emissive: LinearRgba,
}

fn setup_vfx_meshes(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    commands.insert_resource(VfxMeshes {
        ring: meshes.add(Torus::new(0.84, 1.0)),
        disc: meshes.add(Cylinder::new(1.0, 0.08)),
        pillar: meshes.add(Cylinder::new(1.0, 1.0)),
        orb: meshes.add(Sphere::new(1.0)),
        spike: meshes.add(Cone::new(0.55, 1.0)),
    });
}

pub(super) fn spawn_vfx(
    commands: &mut Commands,
    materials: &mut Assets<StandardMaterial>,
    mesh: Handle<Mesh>,
    s: VfxSpec,
) {
    let base_alpha = s.color.alpha();
    let material = materials.add(StandardMaterial {
        base_color: s.color,
        emissive: s.emissive,
        unlit: true,
        alpha_mode: AlphaMode::Add,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    commands.spawn((
        Mesh3d(mesh),
        MeshMaterial3d(material.clone()),
        Transform::from_translation(s.pos)
            .with_rotation(s.rot)
            .with_scale(s.start),
        NotShadowCaster,
        TransientVfx {
            age: 0.0,
            lifetime: s.life.max(0.05),
            start_scale: s.start,
            end_scale: s.end,
            spin: s.spin,
            rise: s.rise,
            base_alpha,
            base_emissive: s.emissive,
            material,
        },
    ));
}

#[allow(clippy::too_many_arguments)]
pub(super) fn spawn_beam(
    commands: &mut Commands,
    materials: &mut Assets<StandardMaterial>,
    pillar_mesh: Handle<Mesh>,
    from: Vec3,
    to: Vec3,
    width: f32,
    life: f32,
    color: Color,
    emissive: LinearRgba,
) {
    let delta = to - from;
    let length = delta.length();
    if length < 1.0 {
        return;
    }
    let mid = (from + to) * 0.5;
    let rot = Quat::from_rotation_arc(Vec3::Y, delta / length);
    spawn_vfx(
        commands,
        materials,
        pillar_mesh,
        VfxSpec {
            pos: mid,
            rot,
            start: Vec3::new(width, length, width),
            end: Vec3::new(width * 0.12, length, width * 0.12),
            life,
            spin: 0.0,
            rise: 0.0,
            color,
            emissive,
        },
    );
}

pub(super) fn spawn_flash(
    commands: &mut Commands,
    pos: Vec3,
    color: Color,
    peak: f32,
    range: f32,
    life: f32,
) {
    commands.spawn((
        PointLight {
            color,
            intensity: peak,
            range,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_translation(pos + Vec3::Y * 45.0),
        TransientLight {
            age: 0.0,
            lifetime: life.max(0.05),
            peak_intensity: peak,
        },
    ));
}

fn spawn_level_up_vfx(
    mut commands: Commands,
    state: Res<State<GameState>>,
    stats: Res<RunStats>,
    meshes: Option<Res<VfxMeshes>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    players: Query<&WorldPosition, With<Player>>,
    mut last_level: Local<u32>,
) {
    let level = stats.progression.level();
    if *state.get() == GameState::Menu || level <= 1 {
        *last_level = level;
        return;
    }
    if level <= *last_level {
        return;
    }
    *last_level = level;
    let (Some(m), Ok(player)) = (meshes, players.single()) else {
        return;
    };
    let pos = logical_to_world(player.0, 8.0);
    spawn_vfx(&mut commands, &mut materials, m.pillar.clone(), VfxSpec {
        pos: pos + Vec3::Y * 210.0, rot: Quat::IDENTITY,
        start: Vec3::new(56.0, 440.0, 56.0), end: Vec3::new(10.0, 520.0, 10.0),
        life: 0.65, spin: 2.5, rise: 45.0,
        color: Color::srgba(1.0, 0.9, 0.42, 0.85),
        emissive: LinearRgba::rgb(9.5, 7.2, 1.6),
    });
    spawn_vfx(&mut commands, &mut materials, m.ring.clone(), VfxSpec {
        pos, rot: Quat::IDENTITY,
        start: Vec3::new(28.0, 14.0, 28.0), end: Vec3::new(255.0, 4.0, 255.0),
        life: 0.52, spin: 3.5, rise: 0.0,
        color: Color::srgba(1.0, 0.88, 0.36, 0.95),
        emissive: LinearRgba::rgb(10.5, 7.8, 1.8),
    });
    spawn_flash(&mut commands, pos, Color::srgb(1.0, 0.88, 0.42), 2_400_000.0, 640.0, 0.55);
}

fn spawn_defeat_vfx(
    mut commands: Commands,
    state: Res<State<GameState>>,
    meshes: Option<Res<VfxMeshes>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut defeated: MessageReader<ActorDefeated>,
) {
    let Some(m) = meshes else {
        defeated.clear();
        return;
    };
    if *state.get() != GameState::Playing {
        defeated.clear();
        return;
    }
    for ev in defeated.read().take(6) {
        if ev.importance == 0 {
            continue;
        }
        let pos = logical_to_world(ev.position, 10.0);
        let boss = ev.importance >= 2;
        let radius = if boss { 230.0 } else { 115.0 };
        spawn_vfx(&mut commands, &mut materials, m.ring.clone(), VfxSpec {
            pos, rot: Quat::IDENTITY,
            start: Vec3::new(20.0, 10.0, 20.0), end: Vec3::new(radius, 3.0, radius),
            life: if boss { 0.58 } else { 0.36 }, spin: 4.0, rise: 0.0,
            color: Color::srgba(1.0, 0.45, 0.25, 0.9),
            emissive: if boss { LinearRgba::rgb(10.0, 2.4, 1.4) } else { LinearRgba::rgb(7.5, 3.0, 0.9) },
        });
        if boss {
            spawn_vfx(&mut commands, &mut materials, m.pillar.clone(), VfxSpec {
                pos: pos + Vec3::Y * 180.0, rot: Quat::IDENTITY,
                start: Vec3::new(62.0, 380.0, 62.0), end: Vec3::new(14.0, 460.0, 14.0),
                life: 0.70, spin: 3.0, rise: 35.0,
                color: Color::srgba(1.0, 0.35, 0.22, 0.85),
                emissive: LinearRgba::rgb(9.5, 2.0, 1.0),
            });
            spawn_flash(&mut commands, pos, Color::srgb(1.0, 0.35, 0.2), 2_600_000.0, 680.0, 0.6);
        }
    }
}

fn spawn_magnet_vfx(
    mut commands: Commands,
    state: Res<State<GameState>>,
    surge: Res<MagnetSurge>,
    meshes: Option<Res<VfxMeshes>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    players: Query<&WorldPosition, With<Player>>,
    mut was_active: Local<bool>,
) {
    let active = *state.get() == GameState::Playing && surge.remaining > 0.0;
    if active && !*was_active && let (Some(m), Ok(player)) = (meshes, players.single()) {
        let pos = logical_to_world(player.0, 10.0);
        spawn_vfx(&mut commands, &mut materials, m.ring.clone(), VfxSpec {
            pos, rot: Quat::IDENTITY,
            start: Vec3::new(280.0, 8.0, 280.0), end: Vec3::new(24.0, 14.0, 24.0),
            life: 0.55, spin: -6.0, rise: 0.0,
            color: Color::srgba(0.45, 0.92, 1.0, 0.9),
            emissive: LinearRgba::rgb(2.2, 7.2, 10.5),
        });
        spawn_flash(&mut commands, pos, Color::srgb(0.4, 0.9, 1.0), 1_600_000.0, 520.0, 0.45);
    }
    *was_active = active;
}

fn tick_transient_vfx(
    mut commands: Commands,
    time: Res<Time>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut query: Query<(Entity, &mut TransientVfx, &mut Transform)>,
) {
    let dt = time.delta_secs();
    for (entity, mut vfx, mut transform) in &mut query {
        vfx.age += dt;
        if vfx.age >= vfx.lifetime {
            commands.entity(entity).despawn();
            continue;
        }
        let t = (vfx.age / vfx.lifetime).clamp(0.0, 1.0);
        let ease = 1.0 - (1.0 - t).powi(3);
        let fade = (1.0 - t).powi(2);
        transform.scale = vfx.start_scale.lerp(vfx.end_scale, ease);
        transform.translation.y += vfx.rise * dt;
        if vfx.spin != 0.0 {
            transform.rotate_y(vfx.spin * dt);
        }
        if let Some(mut mat) = materials.get_mut(&vfx.material) {
            mat.base_color.set_alpha(vfx.base_alpha * fade);
            mat.emissive = LinearRgba::rgb(
                vfx.base_emissive.red * fade,
                vfx.base_emissive.green * fade,
                vfx.base_emissive.blue * fade,
            );
        }
    }
}

fn tick_transient_lights(
    mut commands: Commands,
    time: Res<Time>,
    mut query: Query<(Entity, &mut TransientLight, &mut PointLight)>,
) {
    let dt = time.delta_secs();
    for (entity, mut light, mut point) in &mut query {
        light.age += dt;
        if light.age >= light.lifetime {
            commands.entity(entity).despawn();
            continue;
        }
        let t = (light.age / light.lifetime).clamp(0.0, 1.0);
        point.intensity = light.peak_intensity * (1.0 - t).powi(2);
    }
}
