use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::prelude::*;
use survivors_presentation::{
    facing_rotation, logical_to_world,
    particles::{BurstStyle, EffectPriority, ParticleBurst, ParticleRequest},
};

use super::vfx::{VfxMaterialPool, VfxMeshes, VfxSpec, spawn_beam, spawn_flash, spawn_vfx};
use crate::{app_state::GameState, game::EnemySkillEvent};

pub(super) fn spawn_enemy_skill_vfx(
    mut commands: Commands,
    state: Res<State<GameState>>,
    meshes: Option<Res<VfxMeshes>>,
    mut pool: ResMut<VfxMaterialPool>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut events: MessageReader<EnemySkillEvent>,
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
            EnemySkillEvent::RangedCast { origin, dir } => {
                let muzzle = logical_to_world(origin + dir * 18.0, 18.0);
                let col = Color::srgba(1.0, 0.34, 0.72, 0.92);
                let em = LinearRgba::rgb(11.5, 2.0, 6.8);
                spawn_vfx(&mut commands, &mut pool, &mut materials, m.ring.clone(), VfxSpec {
                    pos: muzzle, rot: facing_rotation(dir) * Quat::from_rotation_x(FRAC_PI_2),
                    start: Vec3::new(6.0, 3.0, 6.0), end: Vec3::new(30.0, 1.5, 30.0),
                    life: 0.24, spin: 8.0, rise: 0.0, color: col, emissive: em,
                });
                spawn_vfx(&mut commands, &mut pool, &mut materials, m.orb.clone(), VfxSpec {
                    pos: muzzle, rot: Quat::IDENTITY,
                    start: Vec3::splat(10.0), end: Vec3::splat(2.0),
                    life: 0.18, spin: 0.0, rise: 0.0,
                    color: Color::srgba(1.0, 0.76, 0.92, 0.95),
                    emissive: LinearRgba::rgb(14.0, 5.5, 11.0),
                });
                spawn_flash(&mut commands, muzzle, Color::srgb(1.0, 0.32, 0.72), 650_000.0, 220.0, 0.16);
                particles.write(ParticleRequest::Burst(ParticleBurst::at(muzzle, BurstStyle {
                    count: 14, radius: 8.0, lifetime: Vec2::new(0.14, 0.30),
                    speed: Vec2::new(50.0, 145.0), lift: Vec2::new(12.0, 48.0),
                    gravity: 40.0, stretch: 2.4, size: Vec2::new(3.5, 7.0),
                    color: Color::srgb(1.0, 0.45, 0.80),
                    end_color: Color::srgba(0.65, 0.10, 0.55, 0.0), ..default()
                }).with_priority(EffectPriority::Combat)));
            }
            EnemySkillEvent::HunterLunge { origin, dir } => {
                let a = logical_to_world(origin, 18.0);
                let b = logical_to_world(origin + dir * 135.0, 18.0);
                let col = Color::srgba(0.98, 0.22, 0.46, 0.94);
                let em = LinearRgba::rgb(12.0, 1.6, 4.8);
                spawn_beam(&mut commands, &mut pool, &mut materials, m.pillar.clone(), a, b, 9.5, 0.26, col, em);
                for yaw in [0.62_f32, -0.62_f32] {
                    spawn_vfx(&mut commands, &mut pool, &mut materials, m.pillar.clone(), VfxSpec {
                        pos: a, rot: Quat::from_rotation_y(yaw) * Quat::from_rotation_z(FRAC_PI_2),
                        start: Vec3::new(7.0, 18.0, 3.0), end: Vec3::new(2.0, 74.0, 3.0),
                        life: 0.22, spin: 0.0, rise: 4.0, color: col, emissive: em,
                    });
                }
                spawn_vfx(&mut commands, &mut pool, &mut materials, m.ring.clone(), VfxSpec {
                    pos: logical_to_world(origin, 6.0), rot: Quat::IDENTITY,
                    start: Vec3::new(14.0, 4.0, 14.0), end: Vec3::new(48.0, 1.5, 48.0),
                    life: 0.26, spin: 6.0, rise: 0.0, color: col, emissive: em,
                });
                particles.write(ParticleRequest::Burst(ParticleBurst::at(a, BurstStyle {
                    count: 18, radius: 12.0, lifetime: Vec2::new(0.16, 0.34),
                    speed: Vec2::new(65.0, 180.0), lift: Vec2::new(14.0, 56.0),
                    gravity: 60.0, stretch: 3.0, size: Vec2::new(4.0, 8.0),
                    color: Color::srgb(1.0, 0.28, 0.54),
                    end_color: Color::srgba(0.45, 0.06, 0.25, 0.0), ..default()
                }).with_priority(EffectPriority::Combat)));
            }
            EnemySkillEvent::BruteSlam { origin, radius } => {
                let ground = logical_to_world(origin, 5.0);
                let col = Color::srgba(1.0, 0.42, 0.14, 0.95);
                let em = LinearRgba::rgb(12.0, 3.6, 0.6);
                spawn_vfx(&mut commands, &mut pool, &mut materials, m.ring.clone(), VfxSpec {
                    pos: ground, rot: Quat::IDENTITY,
                    start: Vec3::new(16.0, 10.0, 16.0), end: Vec3::new(radius, 2.5, radius),
                    life: 0.34, spin: 3.5, rise: 0.0, color: col, emissive: em,
                });
                spawn_vfx(&mut commands, &mut pool, &mut materials, m.disc.clone(), VfxSpec {
                    pos: ground, rot: Quat::IDENTITY,
                    start: Vec3::new(18.0, 1.0, 18.0), end: Vec3::new(radius * 0.90, 1.0, radius * 0.90),
                    life: 0.38, spin: 0.0, rise: 0.0,
                    color: Color::srgba(1.0, 0.24, 0.10, 0.36),
                    emissive: LinearRgba::rgb(6.0, 1.4, 0.3),
                });
                spawn_spike_ring(&mut commands, &mut pool, &mut materials, &m.spike, ground, 6, radius * 0.48, 44.0, col, em);
                spawn_flash(&mut commands, ground, Color::srgb(1.0, 0.38, 0.14), 1_000_000.0, 320.0, 0.24);
                particles.write(ParticleRequest::Burst(ParticleBurst::at(ground + Vec3::Y * 10.0, BurstStyle {
                    count: 30, radius: radius * 0.35, lifetime: Vec2::new(0.22, 0.48),
                    speed: Vec2::new(85.0, 220.0), lift: Vec2::new(40.0, 135.0),
                    gravity: 280.0, stretch: 2.0, size: Vec2::new(4.5, 9.5),
                    color: Color::srgb(1.0, 0.56, 0.18),
                    end_color: Color::srgba(0.65, 0.12, 0.06, 0.0), ..default()
                }).with_priority(EffectPriority::Critical)));
            }
            EnemySkillEvent::ExploderDetonate { origin, radius }
            | EnemySkillEvent::VolatileNova { origin, radius } => {
                let volatile = matches!(*ev, EnemySkillEvent::VolatileNova { .. });
                let ground = logical_to_world(origin, 6.0);
                let col = if volatile {
                    Color::srgba(1.0, 0.68, 0.16, 0.96)
                } else {
                    Color::srgba(1.0, 0.34, 0.12, 0.98)
                };
                let em = if volatile {
                    LinearRgba::rgb(13.5, 6.2, 0.8)
                } else {
                    LinearRgba::rgb(14.5, 3.6, 0.6)
                };
                spawn_vfx(&mut commands, &mut pool, &mut materials, m.orb.clone(), VfxSpec {
                    pos: ground + Vec3::Y * 16.0, rot: Quat::IDENTITY,
                    start: Vec3::splat(16.0), end: Vec3::splat(radius * 0.66),
                    life: 0.32, spin: 4.0, rise: 8.0, color: col, emissive: em,
                });
                spawn_vfx(&mut commands, &mut pool, &mut materials, m.pillar.clone(), VfxSpec {
                    pos: ground + Vec3::Y * 50.0, rot: Quat::IDENTITY,
                    start: Vec3::new(18.0, 24.0, 18.0), end: Vec3::new(5.0, 145.0, 5.0),
                    life: 0.34, spin: 7.5, rise: 36.0, color: col, emissive: em,
                });
                spawn_vfx(&mut commands, &mut pool, &mut materials, m.ring.clone(), VfxSpec {
                    pos: ground, rot: Quat::IDENTITY,
                    start: Vec3::new(18.0, 12.0, 18.0), end: Vec3::new(radius * 1.12, 2.5, radius * 1.12),
                    life: 0.38, spin: 6.0, rise: 0.0, color: col, emissive: em,
                });
                spawn_vfx(&mut commands, &mut pool, &mut materials, m.disc.clone(), VfxSpec {
                    pos: ground, rot: Quat::IDENTITY,
                    start: Vec3::new(22.0, 1.0, 22.0), end: Vec3::new(radius, 1.0, radius),
                    life: 0.44, spin: -2.5, rise: 0.0,
                    color: Color::srgba(1.0, 0.20, 0.08, 0.38),
                    emissive: LinearRgba::rgb(7.5, 1.6, 0.3),
                });
                spawn_flash(&mut commands, ground, Color::srgb(1.0, 0.42, 0.12), 1_500_000.0, 420.0, 0.30);
                particles.write(ParticleRequest::Burst(ParticleBurst::at(ground + Vec3::Y * 16.0, BurstStyle {
                    count: 42, radius: radius * 0.3, lifetime: Vec2::new(0.24, 0.56),
                    speed: Vec2::new(110.0, 275.0), lift: Vec2::new(50.0, 165.0),
                    gravity: 220.0, stretch: 2.6, size: Vec2::new(5.0, 11.0),
                    color: Color::srgb(1.0, 0.72, 0.24),
                    end_color: Color::srgba(0.85, 0.10, 0.05, 0.0), ..default()
                }).with_priority(EffectPriority::Critical)));
            }
            EnemySkillEvent::BossChargeStart { origin, dir } => {
                let a = logical_to_world(origin, 22.0);
                let b = logical_to_world(origin + dir * 240.0, 22.0);
                let col = Color::srgba(1.0, 0.24, 0.18, 0.96);
                let em = LinearRgba::rgb(14.0, 2.2, 1.0);
                spawn_beam(&mut commands, &mut pool, &mut materials, m.pillar.clone(), a, b, 16.0, 0.34, col, em);
                spawn_vfx(&mut commands, &mut pool, &mut materials, m.ring.clone(), VfxSpec {
                    pos: logical_to_world(origin, 8.0), rot: Quat::IDENTITY,
                    start: Vec3::new(24.0, 12.0, 24.0), end: Vec3::new(125.0, 3.0, 125.0),
                    life: 0.36, spin: 5.5, rise: 0.0, color: col, emissive: em,
                });
                spawn_flash(&mut commands, a, Color::srgb(1.0, 0.26, 0.16), 1_600_000.0, 480.0, 0.28);
                particles.write(ParticleRequest::Burst(ParticleBurst::at(a, BurstStyle {
                    count: 32, radius: 22.0, lifetime: Vec2::new(0.22, 0.50),
                    speed: Vec2::new(90.0, 260.0), lift: Vec2::new(25.0, 110.0),
                    gravity: 140.0, stretch: 3.0, size: Vec2::new(5.0, 11.0),
                    color: Color::srgb(1.0, 0.45, 0.18),
                    end_color: Color::srgba(0.65, 0.06, 0.10, 0.0), ..default()
                }).with_priority(EffectPriority::Critical)));
            }
            EnemySkillEvent::BossBarrage { origin, spiral } => {
                let ground = logical_to_world(origin, 8.0);
                let (col, em, flash_col) = if spiral {
                    (Color::srgba(0.88, 0.30, 1.0, 0.96), LinearRgba::rgb(12.0, 2.2, 14.5), Color::srgb(0.82, 0.28, 1.0))
                } else {
                    (Color::srgba(1.0, 0.22, 0.24, 0.96), LinearRgba::rgb(14.5, 2.0, 1.8), Color::srgb(1.0, 0.22, 0.20))
                };
                spawn_vfx(&mut commands, &mut pool, &mut materials, m.ring.clone(), VfxSpec {
                    pos: ground, rot: Quat::IDENTITY,
                    start: Vec3::new(28.0, 14.0, 28.0), end: Vec3::new(195.0, 3.0, 195.0),
                    life: 0.44, spin: 7.0, rise: 0.0, color: col, emissive: em,
                });
                spawn_spike_ring(&mut commands, &mut pool, &mut materials, &m.spike, ground, 8, 48.0, 62.0, col, em);
                spawn_flash(&mut commands, ground, flash_col, 1_800_000.0, 520.0, 0.34);
                particles.write(ParticleRequest::Burst(ParticleBurst::at(ground + Vec3::Y * 18.0, BurstStyle {
                    count: 48, radius: 30.0, lifetime: Vec2::new(0.24, 0.58),
                    speed: Vec2::new(120.0, 300.0), lift: Vec2::new(35.0, 140.0),
                    gravity: 110.0, stretch: 2.8, size: Vec2::new(5.5, 11.5),
                    color: flash_col, end_color: Color::srgba(0.35, 0.04, 0.28, 0.0), ..default()
                }).with_priority(EffectPriority::Critical)));
            }
            EnemySkillEvent::BossSummon { pos } => {
                let ground = logical_to_world(pos, 6.0);
                let col = Color::srgba(0.76, 0.24, 1.0, 0.94);
                let em = LinearRgba::rgb(9.5, 1.8, 14.0);
                spawn_vfx(&mut commands, &mut pool, &mut materials, m.pillar.clone(), VfxSpec {
                    pos: ground + Vec3::Y * 125.0, rot: Quat::IDENTITY,
                    start: Vec3::new(26.0, 250.0, 26.0), end: Vec3::new(4.0, 290.0, 4.0),
                    life: 0.52, spin: 6.0, rise: 16.0, color: col, emissive: em,
                });
                spawn_vfx(&mut commands, &mut pool, &mut materials, m.ring.clone(), VfxSpec {
                    pos: ground, rot: Quat::IDENTITY,
                    start: Vec3::new(12.0, 8.0, 12.0), end: Vec3::new(72.0, 2.0, 72.0),
                    life: 0.48, spin: -5.5, rise: 0.0, color: col, emissive: em,
                });
                spawn_flash(&mut commands, ground, Color::srgb(0.74, 0.24, 1.0), 1_200_000.0, 360.0, 0.34);
                particles.write(ParticleRequest::Burst(ParticleBurst::at(ground + Vec3::Y * 14.0, BurstStyle {
                    count: 24, radius: 20.0, lifetime: Vec2::new(0.25, 0.55),
                    speed: Vec2::new(35.0, 120.0), lift: Vec2::new(75.0, 190.0),
                    gravity: 30.0, stretch: 2.5, size: Vec2::new(4.5, 9.0),
                    color: Color::srgb(0.84, 0.36, 1.0),
                    end_color: Color::srgba(0.28, 0.05, 0.55, 0.0), ..default()
                }).with_priority(EffectPriority::Critical)));
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn spawn_spike_ring(
    commands: &mut Commands,
    pool: &mut VfxMaterialPool,
    materials: &mut Assets<StandardMaterial>,
    spike: &Handle<Mesh>,
    ground: Vec3,
    count: usize,
    offset: f32,
    height: f32,
    color: Color,
    emissive: LinearRgba,
) {
    for idx in 0..count {
        let angle = idx as f32 * (TAU / count as f32);
        let dir = Vec3::new(angle.cos(), 0.0, angle.sin());
        let rot = Quat::from_rotation_y(-angle) * Quat::from_rotation_z(-0.50);
        spawn_vfx(commands, pool, materials, spike.clone(), VfxSpec {
            pos: ground + dir * offset + Vec3::Y * 16.0, rot,
            start: Vec3::new(9.0, 16.0, 9.0), end: Vec3::new(13.0, height, 13.0),
            life: 0.36, spin: 0.0, rise: 13.0, color, emissive,
        });
    }
}
