use std::f32::consts::FRAC_PI_2;

use bevy::prelude::*;
use survivors_presentation::{
    logical_to_world,
    particles::{BurstStyle, EffectPriority, ParticleBurst, ParticleRequest},
};

use super::vfx::{VfxMaterialPool, VfxMeshes, VfxSpec, spawn_beam, spawn_flash, spawn_vfx};
use crate::{
    app_state::GameState,
    game::hero_arts::{ArtVfxEvent, GravityVortex, RollingMeteor},
};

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
    mut pool: ResMut<VfxMaterialPool>,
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
                spawn_beam(&mut commands, &mut pool, &mut materials, m.pillar.clone(), a, b, 15.0, 0.24, col, em);
                if execute {
                    spawn_vfx(&mut commands, &mut pool, &mut materials, m.ring.clone(), VfxSpec {
                        pos: b - Vec3::Y * 14.0, rot: Quat::IDENTITY,
                        start: Vec3::new(14.0, 6.0, 14.0), end: Vec3::new(96.0, 2.0, 96.0),
                        life: 0.28, spin: 8.0, rise: 0.0, color: col, emissive: em,
                    });
                    spawn_flash(&mut commands, b, Color::srgb(1.0, 0.84, 0.32), 1_400_000.0, 360.0, 0.22);
                }
                for yaw in [0.78_f32, -0.78_f32] {
                    spawn_vfx(&mut commands, &mut pool, &mut materials, m.pillar.clone(), VfxSpec {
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
                spawn_beam(&mut commands, &mut pool, &mut materials, m.pillar.clone(), a, b, 12.0, 0.28, col, em);
                spawn_vfx(&mut commands, &mut pool, &mut materials, m.ring.clone(), VfxSpec {
                    pos: b - Vec3::Y * 12.0, rot: Quat::IDENTITY,
                    start: Vec3::new(10.0, 5.0, 10.0), end: Vec3::new(68.0, 2.0, 68.0),
                    life: 0.26, spin: 7.0, rise: 0.0, color: col, emissive: em,
                });
                spawn_vfx(&mut commands, &mut pool, &mut materials, m.spike.clone(), VfxSpec {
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
                spawn_vfx(&mut commands, &mut pool, &mut materials, m.ring.clone(), VfxSpec {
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
                spawn_vfx(&mut commands, &mut pool, &mut materials, m.disc.clone(), VfxSpec {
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
                spawn_vfx(&mut commands, &mut pool, &mut materials, m.pillar.clone(), VfxSpec {
                    pos: ground + Vec3::Y * 210.0, rot: Quat::IDENTITY,
                    start: Vec3::new(28.0, 440.0, 28.0), end: Vec3::new(4.0, 480.0, 4.0),
                    life: 0.30, spin: 7.0, rise: 18.0,
                    color: Color::srgba(0.75, 0.96, 1.0, 0.96),
                    emissive: LinearRgba::rgb(5.0, 9.5, 14.5),
                });
                spawn_vfx(&mut commands, &mut pool, &mut materials, m.ring.clone(), VfxSpec {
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
                spawn_vfx(&mut commands, &mut pool, &mut materials, m.pillar.clone(), VfxSpec {
                    pos: ground + Vec3::Y * 45.0, rot: Quat::IDENTITY,
                    start: Vec3::new(16.0, 28.0, 16.0), end: Vec3::new(4.0, 140.0, 4.0),
                    life: 0.34, spin: 9.0, rise: 35.0, color: col, emissive: em,
                });
                spawn_vfx(&mut commands, &mut pool, &mut materials, m.ring.clone(), VfxSpec {
                    pos: ground, rot: Quat::IDENTITY,
                    start: Vec3::new(18.0, 10.0, 18.0), end: Vec3::new(radius, 3.0, radius),
                    life: 0.36, spin: 7.0, rise: 0.0, color: col, emissive: em,
                });
                spawn_vfx(&mut commands, &mut pool, &mut materials, m.disc.clone(), VfxSpec {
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
                spawn_beam(&mut commands, &mut pool, &mut materials, m.pillar.clone(), a, b, 10.5, 0.18, gold, em);
                spawn_beam(&mut commands, &mut pool, &mut materials, m.pillar.clone(), a, b, 4.5, 0.14,
                    Color::srgba(0.70, 0.98, 1.0, 0.98), LinearRgba::rgb(6.0, 12.0, 14.0));
                spawn_vfx(&mut commands, &mut pool, &mut materials, m.ring.clone(), VfxSpec {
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
