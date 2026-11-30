use std::f32::consts::FRAC_PI_2;

use bevy::{light::NotShadowCaster, prelude::*};
use survivors_presentation::{
    WorldVisual, facing_rotation, logical_to_world,
    particles::{BurstStyle, EffectPriority, ParticleBurst, ParticleRequest},
    world_transform,
};

use super::{
    sprites::{Hd2dBillboard, RotatingRune, SpriteVisualAssets},
    vfx::{VfxMeshes, VfxSpec, spawn_beam, spawn_flash, spawn_vfx},
};
use crate::{
    app_state::GameState,
    game::{
        WorldPosition,
        hero_arts::{ArtVfxEvent, GravityVortex, RollingMeteor, SoulWave},
        hero_summons::{RuneTurret, SoulWraith},
    },
};

#[derive(Resource)]
pub(super) struct ArtEntityAssets {
    wave_mat: Handle<StandardMaterial>,
    wave_core: Handle<StandardMaterial>,
    vortex_core: Handle<StandardMaterial>,
    vortex_ring: Handle<StandardMaterial>,
    meteor_rock: Handle<StandardMaterial>,
    meteor_halo: Handle<StandardMaterial>,
    wraith_core: Handle<StandardMaterial>,
    turret_body: Handle<StandardMaterial>,
    turret_ring: Handle<StandardMaterial>,
}

pub(super) fn setup_art_entity_assets(
    mut commands: Commands,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(ArtEntityAssets {
        wave_mat: materials.add(StandardMaterial {
            base_color: Color::srgba(1.0, 0.22, 0.24, 0.96),
            emissive: LinearRgba::rgb(13.0, 1.8, 1.4),
            unlit: true,
            alpha_mode: AlphaMode::Add,
            double_sided: true,
            cull_mode: None,
            ..default()
        }),
        wave_core: materials.add(StandardMaterial {
            base_color: Color::srgba(1.0, 0.78, 0.35, 0.95),
            emissive: LinearRgba::rgb(14.0, 6.0, 1.2),
            unlit: true,
            alpha_mode: AlphaMode::Add,
            ..default()
        }),
        vortex_core: materials.add(StandardMaterial {
            base_color: Color::srgb(0.06, 0.02, 0.14),
            emissive: LinearRgba::rgb(1.4, 0.2, 2.8),
            unlit: true,
            ..default()
        }),
        vortex_ring: materials.add(StandardMaterial {
            base_color: Color::srgba(0.68, 0.24, 1.0, 0.85),
            emissive: LinearRgba::rgb(7.5, 1.4, 12.5),
            unlit: true,
            alpha_mode: AlphaMode::Add,
            double_sided: true,
            cull_mode: None,
            ..default()
        }),
        meteor_rock: materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.42, 0.12),
            emissive: LinearRgba::rgb(13.5, 4.2, 0.6),
            unlit: true,
            ..default()
        }),
        meteor_halo: materials.add(StandardMaterial {
            base_color: Color::srgba(1.0, 0.72, 0.22, 0.62),
            emissive: LinearRgba::rgb(10.0, 5.2, 0.8),
            unlit: true,
            alpha_mode: AlphaMode::Add,
            ..default()
        }),
        wraith_core: materials.add(StandardMaterial {
            base_color: Color::srgba(0.28, 1.0, 0.78, 0.92),
            emissive: LinearRgba::rgb(2.0, 11.5, 8.2),
            unlit: true,
            alpha_mode: AlphaMode::Add,
            ..default()
        }),
        turret_body: materials.add(StandardMaterial {
            base_color: Color::srgb(0.95, 0.72, 0.28),
            emissive: LinearRgba::rgb(5.5, 3.8, 1.0),
            unlit: true,
            ..default()
        }),
        turret_ring: materials.add(StandardMaterial {
            base_color: Color::srgba(1.0, 0.82, 0.34, 0.88),
            emissive: LinearRgba::rgb(10.0, 7.2, 1.6),
            unlit: true,
            alpha_mode: AlphaMode::Add,
            double_sided: true,
            cull_mode: None,
            ..default()
        }),
    });
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn attach_art_entity_visuals(
    mut commands: Commands,
    meshes: Option<Res<VfxMeshes>>,
    assets: Option<Res<ArtEntityAssets>>,
    sprites: Option<Res<SpriteVisualAssets>>,
    waves: Query<(Entity, &WorldPosition, &SoulWave), Added<SoulWave>>,
    vortices: Query<(Entity, &WorldPosition, &GravityVortex), Added<GravityVortex>>,
    meteors: Query<(Entity, &WorldPosition), Added<RollingMeteor>>,
    wraiths: Query<(Entity, &WorldPosition), Added<SoulWraith>>,
    turrets: Query<(Entity, &WorldPosition), Added<RuneTurret>>,
) {
    let (Some(m), Some(a)) = (meshes, assets) else {
        return;
    };
    for (entity, pos, wave) in &waves {
        let dir = wave.velocity.normalize_or_zero();
        let rot = if dir.length_squared() > 0.01 {
            facing_rotation(dir)
        } else {
            Quat::IDENTITY
        };
        commands
            .entity(entity)
            .insert((
                world_transform(pos.0, 18.0).with_rotation(rot),
                WorldVisual::at_height(18.0),
                Visibility::Visible,
            ))
            .with_child((
                Mesh3d(m.pillar.clone()),
                MeshMaterial3d(a.wave_mat.clone()),
                Transform::from_scale(Vec3::new(14.0, 44.0, 6.0))
                    .with_rotation(Quat::from_rotation_x(FRAC_PI_2)),
                NotShadowCaster,
            ))
            .with_child((
                Mesh3d(m.orb.clone()),
                MeshMaterial3d(a.wave_core.clone()),
                Transform::from_scale(Vec3::splat(10.0)),
                NotShadowCaster,
            ));
    }

    for (entity, pos, hole) in &vortices {
        commands
            .entity(entity)
            .insert((
                world_transform(pos.0, 14.0),
                WorldVisual::at_height(14.0),
                Visibility::Visible,
            ))
            .with_child((
                Mesh3d(m.orb.clone()),
                MeshMaterial3d(a.vortex_core.clone()),
                Transform::from_scale(Vec3::splat(28.0)),
                NotShadowCaster,
            ))
            .with_child((
                Mesh3d(m.ring.clone()),
                MeshMaterial3d(a.vortex_ring.clone()),
                Transform::from_scale(Vec3::new(hole.radius * 0.48, 8.0, hole.radius * 0.48)),
                NotShadowCaster,
            ));
    }

    for (entity, pos) in &meteors {
        commands
            .entity(entity)
            .insert((
                world_transform(pos.0, 26.0),
                WorldVisual::at_height(26.0),
                Visibility::Visible,
            ))
            .with_child((
                Mesh3d(m.orb.clone()),
                MeshMaterial3d(a.meteor_rock.clone()),
                Transform::from_scale(Vec3::splat(26.0)),
                NotShadowCaster,
            ))
            .with_child((
                Mesh3d(m.ring.clone()),
                MeshMaterial3d(a.meteor_halo.clone()),
                Transform::from_scale(Vec3::new(42.0, 10.0, 42.0)),
                NotShadowCaster,
            ));
    }

    for (entity, pos) in &wraiths {
        let mut cmd = commands.entity(entity);
        cmd.insert((
            world_transform(pos.0, 14.0),
            WorldVisual::at_height(14.0),
            Visibility::Visible,
        ));
        if let Some(spr) = sprites.as_deref() {
            let size = 62.0;
            cmd.with_child((
                Mesh3d(spr.quad_mesh.clone()),
                MeshMaterial3d(spr.wraith_material.clone()),
                Transform::from_xyz(0.0, -14.0 + size * 0.48, 0.0)
                    .with_scale(Vec3::new(size, size, 1.0)),
                Hd2dBillboard {
                    base_size: size,
                    feet_offset_y: -14.0,
                    default_faces_right: true,
                    bob_phase: (entity.index_u32() as f32) * 1.1,
                    bob_speed: 6.5,
                    last_sign: 1.0,
                    walk_cycle: 0.0,
                    move_blend: 0.0,
                    normal_material: spr.wraith_material.clone(),
                    flash_material: None,
                },
                NotShadowCaster,
            ))
            .with_child((
                Mesh3d(spr.ground_quad_mesh.clone()),
                MeshMaterial3d(spr.shadow_material.clone()),
                Transform::from_xyz(0.0, -13.4, 0.0).with_scale(Vec3::new(32.0, 1.0, 24.0)),
                NotShadowCaster,
            ))
            .with_child((
                Mesh3d(spr.ground_quad_mesh.clone()),
                MeshMaterial3d(spr.affix_rings[1].clone()),
                Transform::from_xyz(0.0, -13.1, 0.0).with_scale(Vec3::new(38.0, 1.0, 38.0)),
                RotatingRune { speed: 1.4 },
                NotShadowCaster,
            ));
        } else {
            cmd.with_child((
                Mesh3d(m.orb.clone()),
                MeshMaterial3d(a.wraith_core.clone()),
                Transform::from_scale(Vec3::splat(13.0)),
                NotShadowCaster,
            ));
        }
    }

    for (entity, pos) in &turrets {
        let mut cmd = commands.entity(entity);
        cmd.insert((
            world_transform(pos.0, 14.0),
            WorldVisual::at_height(14.0),
            Visibility::Visible,
        ));
        if let Some(spr) = sprites.as_deref() {
            let size = 68.0;
            cmd.with_child((
                Mesh3d(spr.quad_mesh.clone()),
                MeshMaterial3d(spr.turret_material.clone()),
                Transform::from_xyz(0.0, -14.0 + size * 0.48, 0.0)
                    .with_scale(Vec3::new(size, size, 1.0)),
                Hd2dBillboard {
                    base_size: size,
                    feet_offset_y: -14.0,
                    default_faces_right: true,
                    bob_phase: (entity.index_u32() as f32) * 0.7,
                    bob_speed: 3.0,
                    last_sign: 1.0,
                    walk_cycle: 0.0,
                    move_blend: 0.0,
                    normal_material: spr.turret_material.clone(),
                    flash_material: None,
                },
                NotShadowCaster,
            ))
            .with_child((
                Mesh3d(spr.ground_quad_mesh.clone()),
                MeshMaterial3d(spr.shadow_material.clone()),
                Transform::from_xyz(0.0, -13.4, 0.0).with_scale(Vec3::new(38.0, 1.0, 28.0)),
                NotShadowCaster,
            ))
            .with_child((
                Mesh3d(spr.ground_quad_mesh.clone()),
                MeshMaterial3d(spr.affix_rings[2].clone()),
                Transform::from_xyz(0.0, -13.1, 0.0).with_scale(Vec3::new(48.0, 1.0, 48.0)),
                RotatingRune { speed: 1.1 },
                NotShadowCaster,
            ));
        } else {
            cmd.with_child((
                Mesh3d(m.pillar.clone()),
                MeshMaterial3d(a.turret_body.clone()),
                Transform::from_scale(Vec3::new(10.0, 34.0, 10.0)),
                NotShadowCaster,
            ))
            .with_child((
                Mesh3d(m.ring.clone()),
                MeshMaterial3d(a.turret_ring.clone()),
                Transform::from_translation(Vec3::Y * 14.0)
                    .with_scale(Vec3::new(22.0, 4.0, 22.0)),
                NotShadowCaster,
            ));
        }
    }
}

pub(super) fn animate_art_entities(
    time: Res<Time>,
    mut vortices: Query<&mut Transform, (With<GravityVortex>, Without<RollingMeteor>)>,
    mut meteors: Query<&mut Transform, With<RollingMeteor>>,
) {
    let dt = time.delta_secs();
    for mut tf in &mut vortices {
        tf.rotate_y(-7.5 * dt);
    }
    for mut tf in &mut meteors {
        tf.rotate_x(6.5 * dt);
        tf.rotate_z(4.2 * dt);
    }
}

pub(super) fn spawn_art_vfx_events(
    mut commands: Commands,
    state: Res<State<GameState>>,
    meshes: Option<Res<VfxMeshes>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut events: MessageReader<ArtVfxEvent>,
    mut particles: MessageWriter<ParticleRequest>,
) {
    let Some(m) = meshes else {
        events.clear();
        return;
    };
    if *state.get() != GameState::Playing {
        events.clear();
        return;
    }

    for ev in events.read().take(16) {
        match *ev {
            ArtVfxEvent::PhantomSlashStep { from, to, execute } => {
                let a = logical_to_world(from, 22.0);
                let b = logical_to_world(to, 22.0);
                let col = if execute {
                    Color::srgba(1.0, 0.84, 0.32, 0.98)
                } else {
                    Color::srgba(0.95, 0.34, 1.0, 0.96)
                };
                let em = if execute {
                    LinearRgba::rgb(14.0, 9.2, 1.8)
                } else {
                    LinearRgba::rgb(11.5, 2.0, 13.5)
                };
                spawn_beam(&mut commands, &mut materials, m.pillar.clone(), a, b, 15.0, 0.24, col, em);
                if execute {
                    spawn_vfx(&mut commands, &mut materials, m.ring.clone(), VfxSpec {
                        pos: b - Vec3::Y * 14.0, rot: Quat::IDENTITY,
                        start: Vec3::new(14.0, 6.0, 14.0), end: Vec3::new(96.0, 2.0, 96.0),
                        life: 0.28, spin: 8.0, rise: 0.0, color: col, emissive: em,
                    });
                    spawn_flash(&mut commands, b, Color::srgb(1.0, 0.84, 0.32), 1_400_000.0, 360.0, 0.22);
                }
                for yaw in [0.78_f32, -0.78_f32] {
                    spawn_vfx(&mut commands, &mut materials, m.pillar.clone(), VfxSpec {
                        pos: b,
                        rot: Quat::from_rotation_y(yaw) * Quat::from_rotation_z(FRAC_PI_2),
                        start: Vec3::new(12.0, 32.0, 4.0),
                        end: Vec3::new(4.0, 135.0, 4.0),
                        life: 0.22, spin: 0.0, rise: 6.0, color: col, emissive: em,
                    });
                }
                particles.write(ParticleRequest::Burst(
                    ParticleBurst::at(b, BurstStyle {
                        count: if execute { 48 } else { 26 },
                        radius: 22.0, lifetime: Vec2::new(0.18, 0.44),
                        speed: Vec2::new(110.0, 290.0), lift: Vec2::new(40.0, 140.0),
                        gravity: 110.0, stretch: 3.4, size: Vec2::new(5.0, 12.0),
                        color: if execute { Color::srgb(1.0, 0.88, 0.36) } else { Color::srgb(0.96, 0.42, 1.0) },
                        end_color: Color::srgba(0.45, 0.08, 0.90, 0.0),
                        ..default()
                    }).with_priority(EffectPriority::Critical),
                ));
            }
            ArtVfxEvent::FrostChain { from, to } => {
                let a = logical_to_world(from, 20.0);
                let b = logical_to_world(to, 20.0);
                let col = Color::srgba(0.55, 0.96, 1.0, 0.95);
                let em = LinearRgba::rgb(1.8, 8.8, 13.5);
                spawn_beam(&mut commands, &mut materials, m.pillar.clone(), a, b, 12.0, 0.28, col, em);
                spawn_vfx(&mut commands, &mut materials, m.ring.clone(), VfxSpec {
                    pos: b - Vec3::Y * 12.0, rot: Quat::IDENTITY,
                    start: Vec3::new(10.0, 5.0, 10.0), end: Vec3::new(68.0, 2.0, 68.0),
                    life: 0.26, spin: 7.0, rise: 0.0, color: col, emissive: em,
                });
                spawn_vfx(&mut commands, &mut materials, m.spike.clone(), VfxSpec {
                    pos: b, rot: Quat::from_rotation_z(0.55),
                    start: Vec3::new(8.0, 14.0, 8.0), end: Vec3::new(14.0, 62.0, 14.0),
                    life: 0.28, spin: 4.0, rise: 12.0, color: col, emissive: em,
                });
                spawn_flash(&mut commands, b, Color::srgb(0.45, 0.94, 1.0), 1_100_000.0, 320.0, 0.20);
                particles.write(ParticleRequest::Burst(
                    ParticleBurst::at(b, BurstStyle {
                        count: 24, radius: 18.0, lifetime: Vec2::new(0.18, 0.42),
                        speed: Vec2::new(85.0, 220.0), lift: Vec2::new(30.0, 110.0),
                        gravity: 80.0, stretch: 3.0, size: Vec2::new(4.5, 10.5),
                        color: Color::srgb(0.72, 0.98, 1.0),
                        end_color: Color::srgba(0.16, 0.55, 1.0, 0.0),
                        ..default()
                    }).with_priority(EffectPriority::Critical),
                ));
            }
            ArtVfxEvent::VortexPulse { center, radius } => {
                let pos = logical_to_world(center, 10.0);
                spawn_vfx(&mut commands, &mut materials, m.ring.clone(), VfxSpec {
                    pos, rot: Quat::IDENTITY,
                    start: Vec3::new(radius, 8.0, radius), end: Vec3::new(22.0, 12.0, 22.0),
                    life: 0.32, spin: -9.0, rise: 0.0,
                    color: Color::srgba(0.74, 0.28, 1.0, 0.88),
                    emissive: LinearRgba::rgb(7.0, 1.6, 12.0),
                });
                particles.write(ParticleRequest::Burst(
                    ParticleBurst::at(pos + Vec3::Y * 10.0, BurstStyle {
                        count: 22, radius: radius * 0.55, lifetime: Vec2::new(0.22, 0.48),
                        speed: Vec2::new(35.0, 95.0), lift: Vec2::new(30.0, 95.0),
                        gravity: 0.0, stretch: 2.2, size: Vec2::new(4.5, 9.5),
                        color: Color::srgb(0.78, 0.36, 1.0),
                        end_color: Color::srgba(0.24, 0.05, 0.65, 0.0),
                        ..default()
                    }).with_priority(EffectPriority::Combat),
                ));
            }
            ArtVfxEvent::MeteorTrail { pos } => {
                let world = logical_to_world(pos, 8.0);
                spawn_vfx(&mut commands, &mut materials, m.disc.clone(), VfxSpec {
                    pos: world, rot: Quat::IDENTITY,
                    start: Vec3::new(48.0, 1.0, 48.0), end: Vec3::new(28.0, 1.0, 28.0),
                    life: 0.45, spin: 2.0, rise: 0.0,
                    color: Color::srgba(1.0, 0.38, 0.08, 0.55),
                    emissive: LinearRgba::rgb(8.5, 2.4, 0.3),
                });
                particles.write(ParticleRequest::Burst(
                    ParticleBurst::at(world + Vec3::Y * 12.0, BurstStyle {
                        count: 20, radius: 34.0, lifetime: Vec2::new(0.24, 0.54),
                        speed: Vec2::new(45.0, 130.0), lift: Vec2::new(75.0, 185.0),
                        gravity: 120.0, stretch: 2.4, size: Vec2::new(5.5, 11.5),
                        color: Color::srgb(1.0, 0.76, 0.24),
                        end_color: Color::srgba(0.95, 0.14, 0.04, 0.0),
                        ..default()
                    }).with_priority(EffectPriority::Combat),
                ));
            }
            ArtVfxEvent::SkyThunder { target } => {
                let ground = logical_to_world(target, 8.0);
                spawn_vfx(&mut commands, &mut materials, m.pillar.clone(), VfxSpec {
                    pos: ground + Vec3::Y * 210.0, rot: Quat::IDENTITY,
                    start: Vec3::new(28.0, 440.0, 28.0), end: Vec3::new(4.0, 480.0, 4.0),
                    life: 0.30, spin: 7.0, rise: 18.0,
                    color: Color::srgba(0.75, 0.96, 1.0, 0.96),
                    emissive: LinearRgba::rgb(5.0, 9.5, 14.5),
                });
                spawn_vfx(&mut commands, &mut materials, m.ring.clone(), VfxSpec {
                    pos: ground, rot: Quat::IDENTITY,
                    start: Vec3::new(16.0, 8.0, 16.0), end: Vec3::new(115.0, 3.0, 115.0),
                    life: 0.30, spin: 5.0, rise: 0.0,
                    color: Color::srgba(1.0, 0.94, 0.45, 0.94),
                    emissive: LinearRgba::rgb(10.0, 8.6, 2.0),
                });
                spawn_flash(&mut commands, ground, Color::srgb(0.6, 0.92, 1.0), 1_500_000.0, 420.0, 0.24);
                particles.write(ParticleRequest::Burst(
                    ParticleBurst::at(ground + Vec3::Y * 18.0, BurstStyle {
                        count: 34, radius: 22.0, lifetime: Vec2::new(0.18, 0.46),
                        speed: Vec2::new(100.0, 260.0), lift: Vec2::new(50.0, 160.0),
                        gravity: 160.0, stretch: 3.2, size: Vec2::new(5.0, 11.5),
                        color: Color::srgb(0.78, 0.98, 1.0),
                        end_color: Color::srgba(0.24, 0.52, 1.0, 0.0),
                        ..default()
                    }).with_priority(EffectPriority::Critical),
                ));
            }
            ArtVfxEvent::WraithBlast { pos, radius } => {
                let ground = logical_to_world(pos, 10.0);
                let col = Color::srgba(0.28, 1.0, 0.78, 0.95);
                let em = LinearRgba::rgb(2.2, 12.0, 8.6);
                spawn_vfx(&mut commands, &mut materials, m.pillar.clone(), VfxSpec {
                    pos: ground + Vec3::Y * 45.0, rot: Quat::IDENTITY,
                    start: Vec3::new(16.0, 28.0, 16.0), end: Vec3::new(4.0, 140.0, 4.0),
                    life: 0.34, spin: 9.0, rise: 35.0, color: col, emissive: em,
                });
                spawn_vfx(&mut commands, &mut materials, m.ring.clone(), VfxSpec {
                    pos: ground, rot: Quat::IDENTITY,
                    start: Vec3::new(18.0, 10.0, 18.0), end: Vec3::new(radius, 3.0, radius),
                    life: 0.36, spin: 7.0, rise: 0.0, color: col, emissive: em,
                });
                spawn_vfx(&mut commands, &mut materials, m.disc.clone(), VfxSpec {
                    pos: ground, rot: Quat::IDENTITY,
                    start: Vec3::new(16.0, 1.0, 16.0), end: Vec3::new(radius * 0.85, 1.0, radius * 0.85),
                    life: 0.42, spin: -3.0, rise: 0.0,
                    color: Color::srgba(0.18, 0.92, 0.68, 0.34),
                    emissive: LinearRgba::rgb(0.9, 5.2, 3.8),
                });
                spawn_flash(&mut commands, ground, Color::srgb(0.24, 1.0, 0.78), 1_600_000.0, 400.0, 0.26);
                particles.write(ParticleRequest::Burst(
                    ParticleBurst::at(ground + Vec3::Y * 12.0, BurstStyle {
                        count: 34, radius: 24.0, lifetime: Vec2::new(0.20, 0.50),
                        speed: Vec2::new(90.0, 240.0), lift: Vec2::new(50.0, 150.0),
                        gravity: 80.0, stretch: 2.8, size: Vec2::new(4.8, 11.0),
                        color: Color::srgb(0.36, 1.0, 0.82),
                        end_color: Color::srgba(0.08, 0.55, 0.45, 0.0),
                        ..default()
                    }).with_priority(EffectPriority::Combat),
                ));
            }
            ArtVfxEvent::TurretZap { from, to } => {
                let a = logical_to_world(from, 28.0);
                let b = logical_to_world(to, 20.0);
                let gold = Color::srgba(1.0, 0.88, 0.38, 0.96);
                let em = LinearRgba::rgb(12.5, 9.2, 2.2);
                spawn_beam(&mut commands, &mut materials, m.pillar.clone(), a, b, 10.5, 0.18, gold, em);
                spawn_beam(&mut commands, &mut materials, m.pillar.clone(), a, b, 4.5, 0.14,
                    Color::srgba(0.70, 0.98, 1.0, 0.98), LinearRgba::rgb(6.0, 12.0, 14.0));
                spawn_vfx(&mut commands, &mut materials, m.ring.clone(), VfxSpec {
                    pos: b - Vec3::Y * 12.0, rot: Quat::IDENTITY,
                    start: Vec3::new(8.0, 4.0, 8.0), end: Vec3::new(44.0, 2.0, 44.0),
                    life: 0.20, spin: 9.0, rise: 0.0, color: gold, emissive: em,
                });
                particles.write(ParticleRequest::Burst(
                    ParticleBurst::at(b, BurstStyle {
                        count: 14, radius: 10.0, lifetime: Vec2::new(0.12, 0.28),
                        speed: Vec2::new(75.0, 190.0), lift: Vec2::new(25.0, 95.0),
                        gravity: 140.0, stretch: 3.0, size: Vec2::new(3.5, 7.5),
                        color: Color::srgb(1.0, 0.90, 0.42),
                        end_color: Color::srgba(0.30, 0.86, 1.0, 0.0),
                        ..default()
                    }).with_priority(EffectPriority::Combat),
                ));
            }
        }
    }
}
