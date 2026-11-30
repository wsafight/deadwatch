use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::prelude::*;
use survivors_gameplay::skills::{SkillFeedback, SkillKind};
use survivors_presentation::{
    logical_to_world,
    particles::{BurstStyle, EffectPriority, ParticleBurst, ParticleRequest},
};

use super::vfx::{VfxMaterialPool, VfxMeshes, VfxSpec, spawn_beam, spawn_flash, spawn_vfx};
use crate::{
    app_state::GameState,
    game::hero_powers::{HeroArchetype, HeroSkillTriggered},
};

pub(super) fn spawn_cast_skill_vfx(
    mut commands: Commands,
    state: Res<State<GameState>>,
    meshes: Option<Res<VfxMeshes>>,
    mut pool: ResMut<VfxMaterialPool>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut feedback: MessageReader<SkillFeedback>,
    mut particles: MessageWriter<ParticleRequest>,
) {
    let Some(m) = meshes else {
        feedback.clear();
        return;
    };
    if *state.get() != GameState::Playing {
        feedback.clear();
        return;
    }

    for ev in feedback.read().take(12) {
        if !ev.from.is_finite() || !ev.to.is_finite() {
            continue;
        }
        let from = logical_to_world(ev.from, 26.0);
        let to = logical_to_world(ev.to, 26.0);
        let ground = logical_to_world(ev.to, 8.0);
        let radius = ev.radius.clamp(60.0, 320.0);

        match ev.kind {
            SkillKind::Lightning => {
                let em = LinearRgba::rgb(2.2, 6.8, 12.0);
                let col = Color::srgba(0.68, 0.94, 1.0, 0.95);
                // Thick glowing 3D lightning beam from source to target
                spawn_beam(&mut commands, &mut pool, &mut materials, m.pillar.clone(), from, to, 11.0, 0.24, col, em);
                // Sky-to-target thunder strike pillar
                spawn_vfx(&mut commands, &mut pool, &mut materials, m.pillar.clone(), VfxSpec {
                    pos: ground + Vec3::Y * 185.0, rot: Quat::IDENTITY,
                    start: Vec3::new(22.0, 370.0, 22.0), end: Vec3::new(3.0, 410.0, 3.0),
                    life: 0.26, spin: 8.0, rise: 15.0,
                    color: Color::srgba(0.85, 0.98, 1.0, 0.95),
                    emissive: LinearRgba::rgb(4.5, 9.0, 14.0),
                });
                spawn_vfx(&mut commands, &mut pool, &mut materials, m.ring.clone(), VfxSpec {
                    pos: ground, rot: Quat::IDENTITY,
                    start: Vec3::new(14.0, 6.0, 14.0), end: Vec3::new(92.0, 3.0, 92.0),
                    life: 0.28, spin: 6.0, rise: 0.0, color: col, emissive: em,
                });
                spawn_flash(&mut commands, ground, Color::srgb(0.55, 0.90, 1.0), 1_400_000.0, 380.0, 0.22);
                particles.write(ParticleRequest::Burst(
                    ParticleBurst::at(to, BurstStyle {
                        count: 34, radius: 18.0, lifetime: Vec2::new(0.16, 0.42),
                        speed: Vec2::new(95.0, 260.0), lift: Vec2::new(40.0, 140.0),
                        gravity: 160.0, stretch: 3.2, size: Vec2::new(4.5, 10.5),
                        color: Color::srgb(0.72, 0.98, 1.0),
                        end_color: Color::srgba(0.25, 0.55, 1.0, 0.0),
                        ..default()
                    }).with_priority(EffectPriority::Critical),
                ));
            }
            SkillKind::Frost => {
                let em = LinearRgba::rgb(1.4, 7.2, 11.5);
                let col = Color::srgba(0.62, 0.96, 1.0, 0.92);
                spawn_vfx(&mut commands, &mut pool, &mut materials, m.ring.clone(), VfxSpec {
                    pos: ground, rot: Quat::IDENTITY,
                    start: Vec3::new(22.0, 12.0, 22.0), end: Vec3::new(radius, 3.0, radius),
                    life: 0.42, spin: 4.5, rise: 0.0, color: col, emissive: em,
                });
                spawn_vfx(&mut commands, &mut pool, &mut materials, m.disc.clone(), VfxSpec {
                    pos: ground, rot: Quat::IDENTITY,
                    start: Vec3::new(20.0, 1.0, 20.0), end: Vec3::new(radius * 0.92, 1.0, radius * 0.92),
                    life: 0.45, spin: -2.0, rise: 0.0,
                    color: Color::srgba(0.45, 0.90, 1.0, 0.36),
                    emissive: LinearRgba::rgb(0.8, 3.6, 5.8),
                });
                // 6 erupting angled 3D ice crystal shards
                for idx in 0..6 {
                    let angle = idx as f32 * (TAU / 6.0);
                    let dir = Vec3::new(angle.cos(), 0.0, angle.sin());
                    let rot = Quat::from_rotation_y(-angle) * Quat::from_rotation_z(-0.42);
                    spawn_vfx(&mut commands, &mut pool, &mut materials, m.spike.clone(), VfxSpec {
                        pos: ground + dir * (radius * 0.42) + Vec3::Y * 22.0, rot,
                        start: Vec3::new(10.0, 16.0, 10.0), end: Vec3::new(16.0, 68.0, 16.0),
                        life: 0.44, spin: 0.0, rise: 18.0, color: col, emissive: em,
                    });
                }
                spawn_flash(&mut commands, ground, Color::srgb(0.45, 0.94, 1.0), 1_500_000.0, 480.0, 0.36);
                particles.write(ParticleRequest::Burst(
                    ParticleBurst::at(ground + Vec3::Y * 14.0, BurstStyle {
                        count: 58, radius: radius * 0.45, lifetime: Vec2::new(0.28, 0.65),
                        speed: Vec2::new(90.0, 240.0), lift: Vec2::new(35.0, 125.0),
                        gravity: 90.0, stretch: 2.5, size: Vec2::new(5.5, 12.0),
                        color: Color::srgb(0.75, 0.98, 1.0),
                        end_color: Color::srgba(0.20, 0.65, 1.0, 0.0),
                        ..default()
                    }).with_priority(EffectPriority::Critical),
                ));
            }
            SkillKind::Meteor => {
                let em = LinearRgba::rgb(12.5, 3.8, 0.5);
                let col = Color::srgba(1.0, 0.56, 0.16, 0.96);
                // Diagonal blazing meteor sky trail
                let sky = ground + Vec3::new(-95.0, 320.0, -70.0);
                spawn_beam(&mut commands, &mut pool, &mut materials, m.pillar.clone(), sky, ground, 22.0, 0.34, col, em);
                // Expanding incandescent fireball core
                spawn_vfx(&mut commands, &mut pool, &mut materials, m.orb.clone(), VfxSpec {
                    pos: ground + Vec3::Y * 20.0, rot: Quat::IDENTITY,
                    start: Vec3::splat(24.0), end: Vec3::splat(radius * 0.68),
                    life: 0.36, spin: 0.0, rise: 32.0,
                    color: Color::srgba(1.0, 0.72, 0.22, 0.95),
                    emissive: LinearRgba::rgb(14.0, 5.4, 0.8),
                });
                // Double concentric lava shockwaves
                spawn_vfx(&mut commands, &mut pool, &mut materials, m.ring.clone(), VfxSpec {
                    pos: ground, rot: Quat::IDENTITY,
                    start: Vec3::new(26.0, 16.0, 26.0), end: Vec3::new(radius * 1.15, 4.0, radius * 1.15),
                    life: 0.46, spin: -5.0, rise: 0.0, color: col, emissive: em,
                });
                spawn_vfx(&mut commands, &mut pool, &mut materials, m.ring.clone(), VfxSpec {
                    pos: ground + Vec3::Y * 8.0, rot: Quat::IDENTITY,
                    start: Vec3::new(16.0, 10.0, 16.0), end: Vec3::new(radius * 0.75, 4.0, radius * 0.75),
                    life: 0.34, spin: 6.5, rise: 14.0,
                    color: Color::srgba(1.0, 0.88, 0.35, 0.9),
                    emissive: LinearRgba::rgb(11.0, 7.5, 1.2),
                });
                spawn_flash(&mut commands, ground, Color::srgb(1.0, 0.44, 0.10), 2_500_000.0, 620.0, 0.44);
                particles.write(ParticleRequest::Burst(
                    ParticleBurst::at(ground + Vec3::Y * 16.0, BurstStyle {
                        count: 78, radius: radius * 0.35, lifetime: Vec2::new(0.32, 0.78),
                        speed: Vec2::new(110.0, 310.0), lift: Vec2::new(90.0, 240.0),
                        gravity: 220.0, stretch: 2.8, size: Vec2::new(6.5, 14.5),
                        color: Color::srgb(1.0, 0.78, 0.25),
                        end_color: Color::srgba(0.95, 0.14, 0.04, 0.0),
                        ..default()
                    }).with_priority(EffectPriority::Critical),
                ));
            }
            SkillKind::Barrier => {
                let em = LinearRgba::rgb(2.4, 8.8, 4.8);
                let col = Color::srgba(0.45, 1.0, 0.72, 0.65);
                spawn_vfx(&mut commands, &mut pool, &mut materials, m.orb.clone(), VfxSpec {
                    pos: ground + Vec3::Y * 18.0, rot: Quat::IDENTITY,
                    start: Vec3::splat(22.0), end: Vec3::splat(68.0),
                    life: 0.45, spin: 2.5, rise: 8.0, color: col, emissive: em,
                });
                spawn_vfx(&mut commands, &mut pool, &mut materials, m.ring.clone(), VfxSpec {
                    pos: ground, rot: Quat::IDENTITY,
                    start: Vec3::new(24.0, 10.0, 24.0), end: Vec3::new(radius * 0.7, 3.0, radius * 0.7),
                    life: 0.42, spin: 3.5, rise: 24.0,
                    color: Color::srgba(0.82, 1.0, 0.62, 0.9),
                    emissive: LinearRgba::rgb(5.5, 9.0, 3.2),
                });
                particles.write(ParticleRequest::Burst(
                    ParticleBurst::at(ground + Vec3::Y * 14.0, BurstStyle {
                        count: 38, radius: 34.0, lifetime: Vec2::new(0.35, 0.75),
                        speed: Vec2::new(35.0, 110.0), lift: Vec2::new(70.0, 165.0),
                        gravity: 10.0, stretch: 2.0, size: Vec2::new(5.0, 10.0),
                        color: Color::srgb(0.65, 1.0, 0.76),
                        end_color: Color::srgba(1.0, 0.92, 0.35, 0.0),
                        ..default()
                    }).with_priority(EffectPriority::Critical),
                ));
            }
        }
    }
}

pub(super) fn spawn_hero_skill_vfx(
    mut commands: Commands,
    state: Res<State<GameState>>,
    meshes: Option<Res<VfxMeshes>>,
    mut pool: ResMut<VfxMaterialPool>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut triggers: MessageReader<HeroSkillTriggered>,
    mut particles: MessageWriter<ParticleRequest>,
) {
    let Some(m) = meshes else {
        triggers.clear();
        return;
    };
    if *state.get() != GameState::Playing {
        triggers.clear();
        return;
    }

    for ev in triggers.read() {
        let orig = logical_to_world(ev.origin, 12.0);
        let dest = logical_to_world(ev.destination, 12.0);
        match ev.hero {
            HeroArchetype::Survivor => {
                let em = LinearRgba::rgb(2.4, 7.8, 14.0);
                let col = Color::srgba(0.55, 0.94, 1.0, 0.96);
                // Electric dash beam connecting origin -> destination
                spawn_beam(&mut commands, &mut pool, &mut materials, m.pillar.clone(), orig + Vec3::Y * 14.0, dest + Vec3::Y * 14.0, 16.0, 0.30, col, em);
                // Twin sky-splitting thunder pillars
                spawn_vfx(&mut commands, &mut pool, &mut materials, m.pillar.clone(), VfxSpec {
                    pos: dest + Vec3::Y * 210.0, rot: Quat::IDENTITY,
                    start: Vec3::new(42.0, 440.0, 42.0), end: Vec3::new(6.0, 500.0, 6.0),
                    life: 0.38, spin: 6.0, rise: 25.0, color: col, emissive: em,
                });
                spawn_vfx(&mut commands, &mut pool, &mut materials, m.ring.clone(), VfxSpec {
                    pos: dest, rot: Quat::IDENTITY,
                    start: Vec3::new(28.0, 14.0, 28.0), end: Vec3::new(260.0, 4.0, 260.0),
                    life: 0.42, spin: 4.5, rise: 0.0, color: col, emissive: em,
                });
                spawn_vfx(&mut commands, &mut pool, &mut materials, m.ring.clone(), VfxSpec {
                    pos: dest + Vec3::Y * 12.0, rot: Quat::IDENTITY,
                    start: Vec3::new(18.0, 8.0, 18.0), end: Vec3::new(175.0, 3.0, 175.0),
                    life: 0.30, spin: -7.0, rise: 22.0,
                    color: Color::srgba(1.0, 0.96, 0.55, 0.92),
                    emissive: LinearRgba::rgb(10.0, 8.8, 2.2),
                });
                spawn_flash(&mut commands, dest, Color::srgb(0.45, 0.88, 1.0), 2_200_000.0, 600.0, 0.36);
                particles.write(ParticleRequest::Burst(
                    ParticleBurst::at(dest + Vec3::Y * 14.0, BurstStyle {
                        count: 90, radius: 32.0, lifetime: Vec2::new(0.24, 0.58),
                        speed: Vec2::new(120.0, 320.0), lift: Vec2::new(60.0, 190.0),
                        gravity: 170.0, stretch: 3.4, size: Vec2::new(5.5, 13.0),
                        color: Color::srgb(0.65, 0.98, 1.0),
                        end_color: Color::srgba(0.20, 0.48, 1.0, 0.0),
                        ..default()
                    }).with_priority(EffectPriority::Critical),
                ));
            }
            HeroArchetype::Runner => {
                let em = LinearRgba::rgb(1.6, 8.2, 12.0);
                let col = Color::srgba(0.62, 0.98, 1.0, 0.94);
                // Phantom frost ribbon connecting origin -> destination
                spawn_beam(&mut commands, &mut pool, &mut materials, m.pillar.clone(), orig + Vec3::Y * 16.0, dest + Vec3::Y * 16.0, 18.0, 0.32, col, em);
                for c in [orig, dest] {
                    spawn_vfx(&mut commands, &mut pool, &mut materials, m.ring.clone(), VfxSpec {
                        pos: c, rot: Quat::IDENTITY,
                        start: Vec3::new(24.0, 12.0, 24.0), end: Vec3::new(180.0, 3.0, 180.0),
                        life: 0.40, spin: 5.5, rise: 0.0, color: col, emissive: em,
                    });
                    for idx in 0..6 {
                        let angle = idx as f32 * (TAU / 6.0);
                        let dir = Vec3::new(angle.cos(), 0.0, angle.sin());
                        let rot = Quat::from_rotation_y(-angle) * Quat::from_rotation_z(-0.45);
                        spawn_vfx(&mut commands, &mut pool, &mut materials, m.spike.clone(), VfxSpec {
                            pos: c + dir * 56.0 + Vec3::Y * 20.0, rot,
                            start: Vec3::new(10.0, 14.0, 10.0), end: Vec3::new(15.0, 70.0, 15.0),
                            life: 0.42, spin: 0.0, rise: 14.0, color: col, emissive: em,
                        });
                    }
                    particles.write(ParticleRequest::Burst(
                        ParticleBurst::at(c + Vec3::Y * 12.0, BurstStyle {
                            count: 65, radius: 34.0, lifetime: Vec2::new(0.24, 0.56),
                            speed: Vec2::new(100.0, 260.0), lift: Vec2::new(40.0, 130.0),
                            gravity: 90.0, stretch: 2.8, size: Vec2::new(5.5, 12.0),
                            color: Color::srgb(0.75, 0.98, 1.0),
                            end_color: Color::srgba(0.18, 0.62, 1.0, 0.0),
                            ..default()
                        }).with_priority(EffectPriority::Critical),
                    ));
                }
                spawn_flash(&mut commands, dest, Color::srgb(0.5, 0.96, 1.0), 1_800_000.0, 520.0, 0.34);
            }
            HeroArchetype::Medic => {
                // Cathedral golden-emerald light pillar + triple counter-rotating halo rings
                spawn_vfx(&mut commands, &mut pool, &mut materials, m.pillar.clone(), VfxSpec {
                    pos: dest + Vec3::Y * 185.0, rot: Quat::IDENTITY,
                    start: Vec3::new(54.0, 380.0, 54.0), end: Vec3::new(14.0, 440.0, 14.0),
                    life: 0.52, spin: 2.5, rise: 40.0,
                    color: Color::srgba(0.68, 1.0, 0.76, 0.92),
                    emissive: LinearRgba::rgb(4.2, 9.8, 4.6),
                });
                spawn_vfx(&mut commands, &mut pool, &mut materials, m.orb.clone(), VfxSpec {
                    pos: dest + Vec3::Y * 22.0, rot: Quat::IDENTITY,
                    start: Vec3::splat(26.0), end: Vec3::splat(115.0),
                    life: 0.42, spin: 1.5, rise: 14.0,
                    color: Color::srgba(0.55, 1.0, 0.72, 0.45),
                    emissive: LinearRgba::rgb(2.2, 6.8, 3.2),
                });
                for (i, spin) in [(0.0, 3.2), (18.0, -4.4), (36.0, 5.2)] {
                    spawn_vfx(&mut commands, &mut pool, &mut materials, m.ring.clone(), VfxSpec {
                        pos: dest + Vec3::Y * i, rot: Quat::IDENTITY,
                        start: Vec3::new(28.0, 12.0, 28.0), end: Vec3::new(235.0 - i * 1.4, 4.0, 235.0 - i * 1.4),
                        life: 0.48, spin, rise: 32.0,
                        color: Color::srgba(1.0, 0.94, 0.55, 0.94),
                        emissive: LinearRgba::rgb(8.8, 7.2, 1.8),
                    });
                }
                spawn_flash(&mut commands, dest, Color::srgb(0.65, 1.0, 0.72), 2_100_000.0, 600.0, 0.44);
                particles.write(ParticleRequest::Burst(
                    ParticleBurst::at(dest + Vec3::Y * 14.0, BurstStyle {
                        count: 95, radius: 48.0, lifetime: Vec2::new(0.42, 0.88),
                        speed: Vec2::new(50.0, 165.0), lift: Vec2::new(95.0, 240.0),
                        gravity: 10.0, stretch: 2.4, size: Vec2::new(5.5, 12.5),
                        color: Color::srgb(0.72, 1.0, 0.78),
                        end_color: Color::srgba(1.0, 0.92, 0.36, 0.0),
                        ..default()
                    }).with_priority(EffectPriority::Critical),
                ));
            }
            HeroArchetype::Breaker => {
                let em = LinearRgba::rgb(13.0, 4.2, 0.6);
                let col = Color::srgba(1.0, 0.58, 0.18, 0.96);
                spawn_vfx(&mut commands, &mut pool, &mut materials, m.orb.clone(), VfxSpec {
                    pos: orig + Vec3::Y * 22.0, rot: Quat::IDENTITY,
                    start: Vec3::splat(28.0), end: Vec3::splat(160.0),
                    life: 0.38, spin: 0.0, rise: 30.0, color: col, emissive: em,
                });
                spawn_vfx(&mut commands, &mut pool, &mut materials, m.ring.clone(), VfxSpec {
                    pos: orig, rot: Quat::IDENTITY,
                    start: Vec3::new(32.0, 18.0, 32.0), end: Vec3::new(250.0, 5.0, 250.0),
                    life: 0.46, spin: -5.5, rise: 0.0, color: col, emissive: em,
                });
                for idx in 0..6 {
                    let angle = idx as f32 * (TAU / 6.0);
                    let dir = Vec3::new(angle.cos(), 0.0, angle.sin());
                    let rot = Quat::from_rotation_y(-angle) * Quat::from_rotation_z(-0.5);
                    spawn_vfx(&mut commands, &mut pool, &mut materials, m.spike.clone(), VfxSpec {
                        pos: orig + dir * 72.0 + Vec3::Y * 24.0, rot,
                        start: Vec3::new(14.0, 20.0, 14.0), end: Vec3::new(22.0, 96.0, 22.0),
                        life: 0.42, spin: 0.0, rise: 30.0,
                        color: Color::srgba(1.0, 0.72, 0.22, 0.95),
                        emissive: LinearRgba::rgb(12.0, 5.8, 0.8),
                    });
                }
                spawn_flash(&mut commands, orig, Color::srgb(1.0, 0.42, 0.10), 2_800_000.0, 680.0, 0.44);
                particles.write(ParticleRequest::Burst(
                    ParticleBurst::at(orig + Vec3::Y * 16.0, BurstStyle {
                        count: 120, radius: 44.0, lifetime: Vec2::new(0.32, 0.80),
                        speed: Vec2::new(130.0, 340.0), lift: Vec2::new(90.0, 250.0),
                        gravity: 230.0, stretch: 3.0, size: Vec2::new(6.5, 15.0),
                        color: Color::srgb(1.0, 0.80, 0.28),
                        end_color: Color::srgba(0.95, 0.12, 0.03, 0.0),
                        ..default()
                    }).with_priority(EffectPriority::Critical),
                ));
            }
            HeroArchetype::Warden => {
                spawn_vfx(&mut commands, &mut pool, &mut materials, m.ring.clone(), VfxSpec {
                    pos: dest, rot: Quat::IDENTITY,
                    start: Vec3::new(30.0, 18.0, 30.0), end: Vec3::new(225.0, 6.0, 225.0),
                    life: 0.48, spin: 10.0, rise: 0.0,
                    color: Color::srgba(1.0, 0.48, 0.20, 0.95),
                    emissive: LinearRgba::rgb(11.0, 3.2, 1.0),
                });
                spawn_vfx(&mut commands, &mut pool, &mut materials, m.ring.clone(), VfxSpec {
                    pos: dest + Vec3::Y * 18.0, rot: Quat::IDENTITY,
                    start: Vec3::new(22.0, 12.0, 22.0), end: Vec3::new(175.0, 5.0, 175.0),
                    life: 0.56, spin: -14.0, rise: 12.0,
                    color: Color::srgba(1.0, 0.85, 0.30, 0.92),
                    emissive: LinearRgba::rgb(10.5, 7.6, 1.4),
                });
                for idx in 0..8 {
                    let angle = idx as f32 * (TAU / 8.0);
                    let dir = Vec3::new(angle.cos(), 0.0, angle.sin());
                    let rot = Quat::from_rotation_y(-angle) * Quat::from_rotation_z(-0.38);
                    spawn_vfx(&mut commands, &mut pool, &mut materials, m.spike.clone(), VfxSpec {
                        pos: dest + dir * 76.0 + Vec3::Y * 20.0, rot,
                        start: Vec3::new(14.0, 16.0, 14.0), end: Vec3::new(20.0, 82.0, 20.0),
                        life: 0.46, spin: 0.0, rise: 14.0,
                        color: Color::srgba(1.0, 0.65, 0.22, 0.95),
                        emissive: LinearRgba::rgb(9.5, 4.4, 0.9),
                    });
                }
                spawn_flash(&mut commands, dest, Color::srgb(1.0, 0.55, 0.18), 2_200_000.0, 580.0, 0.42);
                particles.write(ParticleRequest::Burst(
                    ParticleBurst::at(dest + Vec3::Y * 14.0, BurstStyle {
                        count: 105, radius: 46.0, lifetime: Vec2::new(0.28, 0.70),
                        speed: Vec2::new(115.0, 300.0), lift: Vec2::new(60.0, 195.0),
                        gravity: 240.0, stretch: 2.6, size: Vec2::new(6.0, 14.0),
                        color: Color::srgb(1.0, 0.82, 0.32),
                        end_color: Color::srgba(0.95, 0.20, 0.08, 0.0),
                        ..default()
                    }).with_priority(EffectPriority::Critical),
                ));
            }
            HeroArchetype::Ghost => {
                let em = LinearRgba::rgb(8.8, 1.6, 13.0);
                let col = Color::srgba(0.86, 0.38, 1.0, 0.96);
                // Void dash ribbon + twin crossed crimson-violet X-slash blades
                spawn_beam(&mut commands, &mut pool, &mut materials, m.pillar.clone(), orig + Vec3::Y * 16.0, dest + Vec3::Y * 16.0, 18.0, 0.32, col, em);
                for yaw in [0.78_f32, -0.78_f32] {
                    spawn_vfx(&mut commands, &mut pool, &mut materials, m.pillar.clone(), VfxSpec {
                        pos: dest + Vec3::Y * 22.0,
                        rot: Quat::from_rotation_y(yaw) * Quat::from_rotation_z(FRAC_PI_2),
                        start: Vec3::new(18.0, 60.0, 4.0), end: Vec3::new(8.0, 290.0, 4.0),
                        life: 0.36, spin: 0.0, rise: 10.0,
                        color: Color::srgba(1.0, 0.28, 0.78, 0.96),
                        emissive: LinearRgba::rgb(12.0, 1.8, 9.5),
                    });
                }
                spawn_vfx(&mut commands, &mut pool, &mut materials, m.ring.clone(), VfxSpec {
                    pos: dest + Vec3::Y * 8.0, rot: Quat::from_rotation_x(FRAC_PI_2 * 0.12),
                    start: Vec3::new(30.0, 14.0, 30.0), end: Vec3::new(255.0, 4.0, 255.0),
                    life: 0.42, spin: 12.0, rise: 0.0, color: col, emissive: em,
                });
                spawn_vfx(&mut commands, &mut pool, &mut materials, m.disc.clone(), VfxSpec {
                    pos: dest, rot: Quat::IDENTITY,
                    start: Vec3::new(190.0, 1.0, 190.0), end: Vec3::new(24.0, 1.0, 24.0),
                    life: 0.42, spin: -8.0, rise: 0.0,
                    color: Color::srgba(0.68, 0.18, 0.98, 0.45),
                    emissive: LinearRgba::rgb(4.6, 0.9, 7.2),
                });
                spawn_flash(&mut commands, dest, Color::srgb(0.84, 0.28, 1.0), 2_200_000.0, 580.0, 0.40);
                particles.write(ParticleRequest::Burst(
                    ParticleBurst::at(dest + Vec3::Y * 14.0, BurstStyle {
                        count: 110, radius: 44.0, lifetime: Vec2::new(0.26, 0.66),
                        speed: Vec2::new(115.0, 310.0), lift: Vec2::new(55.0, 180.0),
                        gravity: 110.0, stretch: 3.2, size: Vec2::new(5.5, 13.5),
                        color: Color::srgb(0.95, 0.42, 1.0),
                        end_color: Color::srgba(0.42, 0.05, 0.85, 0.0),
                        ..default()
                    }).with_priority(EffectPriority::Critical),
                ));
            }
            HeroArchetype::Necromancer => {
                let em = LinearRgba::rgb(2.2, 12.5, 8.8);
                let col = Color::srgba(0.28, 1.0, 0.78, 0.95);
                spawn_vfx(&mut commands, &mut pool, &mut materials, m.ring.clone(), VfxSpec {
                    pos: dest, rot: Quat::IDENTITY,
                    start: Vec3::new(24.0, 12.0, 24.0), end: Vec3::new(220.0, 4.0, 220.0),
                    life: 0.44, spin: 7.0, rise: 0.0, color: col, emissive: em,
                });
                spawn_flash(&mut commands, dest, Color::srgb(0.24, 1.0, 0.78), 2_000_000.0, 540.0, 0.36);
            }
            HeroArchetype::Artificer => {
                let em = LinearRgba::rgb(12.0, 8.2, 1.8);
                let col = Color::srgba(1.0, 0.78, 0.28, 0.96);
                spawn_vfx(&mut commands, &mut pool, &mut materials, m.ring.clone(), VfxSpec {
                    pos: dest, rot: Quat::IDENTITY,
                    start: Vec3::new(22.0, 10.0, 22.0), end: Vec3::new(210.0, 4.0, 210.0),
                    life: 0.40, spin: -8.0, rise: 0.0, color: col, emissive: em,
                });
                spawn_flash(&mut commands, dest, Color::srgb(1.0, 0.76, 0.24), 2_000_000.0, 540.0, 0.34);
            }
        }
    }
}
