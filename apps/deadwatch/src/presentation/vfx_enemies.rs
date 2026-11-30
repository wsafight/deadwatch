use std::f32::consts::FRAC_PI_2;

use bevy::{light::NotShadowCaster, prelude::*};
use survivors_presentation::{
    WorldVisual, facing_rotation, logical_to_world,
    particles::{BurstStyle, EffectPriority, ParticleBurst, ParticleRequest},
    world_transform,
};

use super::vfx::VfxMeshes;
use crate::{
    app_state::GameState,
    game::{
        Boss, EliteAffix, Enemy, EnemyAction, EnemyBolt, EnemyBoltKind, EnemyKind, Facing,
        Velocity, WorldPosition,
    },
};

#[derive(Resource)]
pub(super) struct EnemyBoltAssets {
    spear_core: Handle<StandardMaterial>,
    spear_halo: Handle<StandardMaterial>,
    cursed_core: Handle<StandardMaterial>,
    cursed_halo: Handle<StandardMaterial>,
    spiral_core: Handle<StandardMaterial>,
    spiral_halo: Handle<StandardMaterial>,
    bright_center: Handle<StandardMaterial>,
}

#[derive(Component)]
pub(super) struct BoltHaloSpin(f32);

pub(super) fn setup_enemy_bolt_assets(
    mut commands: Commands,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let add_mat = |mats: &mut Assets<StandardMaterial>, base: Color, em: LinearRgba| {
        mats.add(StandardMaterial {
            base_color: base,
            emissive: em,
            unlit: true,
            alpha_mode: AlphaMode::Add,
            double_sided: true,
            cull_mode: None,
            ..default()
        })
    };
    let solid_mat = |mats: &mut Assets<StandardMaterial>, base: Color, em: LinearRgba| {
        mats.add(StandardMaterial {
            base_color: base,
            emissive: em,
            unlit: true,
            ..default()
        })
    };
    commands.insert_resource(EnemyBoltAssets {
        spear_core: solid_mat(
            &mut materials,
            Color::srgb(1.0, 0.24, 0.56),
            LinearRgba::rgb(13.0, 1.8, 5.8),
        ),
        spear_halo: add_mat(
            &mut materials,
            Color::srgba(1.0, 0.42, 0.78, 0.85),
            LinearRgba::rgb(9.5, 1.6, 7.2),
        ),
        cursed_core: solid_mat(
            &mut materials,
            Color::srgb(1.0, 0.20, 0.14),
            LinearRgba::rgb(14.0, 2.2, 0.8),
        ),
        cursed_halo: add_mat(
            &mut materials,
            Color::srgba(1.0, 0.48, 0.16, 0.88),
            LinearRgba::rgb(11.0, 3.4, 0.7),
        ),
        spiral_core: solid_mat(
            &mut materials,
            Color::srgb(0.86, 0.28, 1.0),
            LinearRgba::rgb(11.5, 2.2, 14.0),
        ),
        spiral_halo: add_mat(
            &mut materials,
            Color::srgba(1.0, 0.72, 0.26, 0.88),
            LinearRgba::rgb(11.0, 6.2, 1.4),
        ),
        bright_center: solid_mat(
            &mut materials,
            Color::srgb(1.0, 0.92, 0.86),
            LinearRgba::rgb(14.0, 11.5, 9.0),
        ),
    });
}

pub(super) fn attach_enemy_bolt_visuals(
    mut commands: Commands,
    meshes: Option<Res<VfxMeshes>>,
    assets: Option<Res<EnemyBoltAssets>>,
    bolts: Query<(Entity, &WorldPosition, &Velocity, &EnemyBolt), Added<EnemyBolt>>,
) {
    let (Some(m), Some(a)) = (meshes, assets) else {
        return;
    };
    for (entity, position, velocity, bolt) in &bolts {
        let dir = velocity.0.normalize_or_zero();
        let rot = if dir.length_squared() > 0.01 {
            facing_rotation(dir)
        } else {
            Quat::IDENTITY
        };
        match bolt.kind {
            EnemyBoltKind::ArcaneSpear => {
                commands
                    .entity(entity)
                    .insert((
                        world_transform(position.0, 16.0).with_rotation(rot),
                        WorldVisual::at_height(16.0),
                        Visibility::Visible,
                    ))
                    .with_child((
                        Mesh3d(m.spike.clone()),
                        MeshMaterial3d(a.spear_core.clone()),
                        Transform::from_rotation(Quat::from_rotation_x(-FRAC_PI_2))
                            .with_scale(Vec3::new(9.5, 26.0, 9.5)),
                        NotShadowCaster,
                    ))
                    .with_child((
                        Mesh3d(m.orb.clone()),
                        MeshMaterial3d(a.bright_center.clone()),
                        Transform::from_scale(Vec3::splat(4.8)),
                        NotShadowCaster,
                    ))
                    .with_child((
                        Mesh3d(m.ring.clone()),
                        MeshMaterial3d(a.spear_halo.clone()),
                        Transform::from_rotation(Quat::from_rotation_x(FRAC_PI_2))
                            .with_scale(Vec3::new(11.0, 3.0, 11.0)),
                        BoltHaloSpin(10.0),
                        NotShadowCaster,
                    ));
            }
            EnemyBoltKind::BossCursedOrb => {
                commands
                    .entity(entity)
                    .insert((
                        world_transform(position.0, 18.0),
                        WorldVisual::at_height(18.0),
                        Visibility::Visible,
                    ))
                    .with_child((
                        Mesh3d(m.orb.clone()),
                        MeshMaterial3d(a.cursed_core.clone()),
                        Transform::from_scale(Vec3::splat(9.0)),
                        NotShadowCaster,
                    ))
                    .with_child((
                        Mesh3d(m.orb.clone()),
                        MeshMaterial3d(a.bright_center.clone()),
                        Transform::from_scale(Vec3::splat(4.5)),
                        NotShadowCaster,
                    ))
                    .with_child((
                        Mesh3d(m.ring.clone()),
                        MeshMaterial3d(a.cursed_halo.clone()),
                        Transform::from_rotation(Quat::from_rotation_x(0.45))
                            .with_scale(Vec3::new(15.5, 4.0, 15.5)),
                        BoltHaloSpin(8.5),
                        NotShadowCaster,
                    ));
            }
            EnemyBoltKind::BossSpiralOrb => {
                commands
                    .entity(entity)
                    .insert((
                        world_transform(position.0, 18.0),
                        WorldVisual::at_height(18.0),
                        Visibility::Visible,
                    ))
                    .with_child((
                        Mesh3d(m.orb.clone()),
                        MeshMaterial3d(a.spiral_core.clone()),
                        Transform::from_scale(Vec3::splat(9.5)),
                        NotShadowCaster,
                    ))
                    .with_child((
                        Mesh3d(m.ring.clone()),
                        MeshMaterial3d(a.spiral_halo.clone()),
                        Transform::from_rotation(Quat::from_rotation_x(0.65))
                            .with_scale(Vec3::new(16.5, 4.0, 16.5)),
                        BoltHaloSpin(-11.0),
                        NotShadowCaster,
                    ))
                    .with_child((
                        Mesh3d(m.ring.clone()),
                        MeshMaterial3d(a.spear_halo.clone()),
                        Transform::from_rotation(Quat::from_rotation_z(0.65))
                            .with_scale(Vec3::new(14.5, 3.5, 14.5)),
                        BoltHaloSpin(9.0),
                        NotShadowCaster,
                    ));
            }
        }
    }
}

pub(super) fn animate_enemy_bolts(
    time: Res<Time>,
    state: Res<State<GameState>>,
    mut halos: Query<(&BoltHaloSpin, &mut Transform)>,
    bolts: Query<(&WorldPosition, &EnemyBolt)>,
    mut particles: MessageWriter<ParticleRequest>,
    mut trail_timer: Local<f32>,
) {
    let dt = time.delta_secs();
    for (spin, mut tf) in &mut halos {
        tf.rotate_y(spin.0 * dt);
    }
    if *state.get() != GameState::Playing {
        return;
    }
    *trail_timer += dt;
    if *trail_timer < 0.065 {
        return;
    }
    *trail_timer = 0.0;
    for (pos, bolt) in bolts.iter().take(18) {
        let (color, end_color) = match bolt.kind {
            EnemyBoltKind::ArcaneSpear => (
                Color::srgb(1.0, 0.36, 0.74),
                Color::srgba(0.68, 0.12, 0.55, 0.0),
            ),
            EnemyBoltKind::BossCursedOrb => (
                Color::srgb(1.0, 0.34, 0.16),
                Color::srgba(0.75, 0.08, 0.08, 0.0),
            ),
            EnemyBoltKind::BossSpiralOrb => (
                Color::srgb(0.88, 0.36, 1.0),
                Color::srgba(1.0, 0.52, 0.14, 0.0),
            ),
        };
        particles.write(ParticleRequest::Burst(
            ParticleBurst::at(
                logical_to_world(pos.0, 16.0),
                BurstStyle {
                    count: 2,
                    radius: 4.0,
                    lifetime: Vec2::new(0.14, 0.24),
                    speed: Vec2::new(14.0, 42.0),
                    lift: Vec2::new(4.0, 18.0),
                    gravity: 0.0,
                    stretch: 1.8,
                    size: Vec2::new(3.2, 6.0),
                    color,
                    end_color,
                    ..default()
                },
            )
            .with_priority(EffectPriority::Combat),
        ));
    }
}

#[allow(clippy::type_complexity)]
pub(super) fn draw_enemy_telegraphs_and_auras(
    mut gizmos: Gizmos,
    time: Res<Time>,
    state: Res<State<GameState>>,
    enemies: Query<
        (
            &WorldPosition,
            &Facing,
            &Enemy,
            &EnemyAction,
            Option<&EliteAffix>,
        ),
        Without<Boss>,
    >,
) {
    if *state.get() != GameState::Playing {
        return;
    }
    let now = time.elapsed_secs();
    for (pos, facing, enemy, action, affix) in &enemies {
        let ground = logical_to_world(pos.0, 2.5);
        let iso = Isometry3d::new(ground, Quat::from_rotation_x(FRAC_PI_2));

        if let Some(affix) = affix {
            match affix {
                EliteAffix::Commander => {
                    let pulse = (now * 3.2).sin() * 0.5 + 0.5;
                    gizmos.circle(
                        iso,
                        140.0,
                        Color::srgba(1.0, 0.72, 0.22, 0.28 + pulse * 0.22),
                    );
                    for k in 0..4 {
                        let a = now * 0.9 + k as f32 * FRAC_PI_2;
                        let p1 = ground + Vec3::new(a.cos() * 128.0, 0.0, a.sin() * 128.0);
                        let p2 = ground + Vec3::new(a.cos() * 144.0, 0.0, a.sin() * 144.0);
                        gizmos.line(p1, p2, Color::srgba(1.0, 0.84, 0.34, 0.75));
                    }
                }
                EliteAffix::Volatile => {
                    let pulse = (now * 7.5).sin() * 0.5 + 0.5;
                    gizmos.circle(
                        iso,
                        32.0 + pulse * 10.0,
                        Color::srgba(1.0, 0.34, 0.12, 0.50 + pulse * 0.35),
                    );
                }
                _ => {}
            }
        }

        if action.phase != 1 {
            continue;
        }
        let dir = facing.0.normalize_or_zero();
        let dir = if dir.length_squared() > 0.01 {
            dir
        } else {
            Vec2::Y
        };
        let side = Vec3::new(-dir.y, 0.0, -dir.x);

        match enemy.kind {
            EnemyKind::Exploder if action.timer < 0.8 => {
                let p = (action.timer / 0.8).clamp(0.0, 1.0);
                let outer = Color::srgb(1.0, 0.22 + p * 0.45, 0.10);
                gizmos.circle(iso, 96.0, outer);
                gizmos.circle(iso, 14.0 + p * 82.0, Color::srgb(1.0, 0.78, 0.24));
                let r = 24.0 + p * 26.0;
                gizmos.line(ground - Vec3::X * r, ground + Vec3::X * r, outer);
                gizmos.line(ground - Vec3::Z * r, ground + Vec3::Z * r, outer);
            }
            EnemyKind::Ranged if action.timer < 0.7 => {
                let p = (action.timer / 0.7).clamp(0.0, 1.0);
                let end = logical_to_world(pos.0 + dir * 240.0, 3.0);
                let col = Color::srgb(1.0, 0.28 + p * 0.42, 0.72 + p * 0.24);
                let spread = (1.0 - p) * 14.0 + 1.5;
                gizmos.line(ground + side * spread, end, col);
                gizmos.line(ground - side * spread, end, col);
                gizmos.circle(iso, 20.0 + (1.0 - p) * 14.0, col);
            }
            EnemyKind::Hunter if action.timer < 0.7 => {
                let p = (action.timer / 0.7).clamp(0.0, 1.0);
                let end = logical_to_world(pos.0 + dir * 155.0, 3.0);
                let col = Color::srgb(1.0, 0.20 + p * 0.35, 0.46);
                let w = side * 14.0;
                gizmos.line(ground + w, end + w * 0.4, col);
                gizmos.line(ground - w, end - w * 0.4, col);
                let tip = ground.lerp(end, p);
                let back = ground.lerp(end, (p - 0.18).max(0.0));
                gizmos.line(back + w, tip, Color::srgb(1.0, 0.72, 0.84));
                gizmos.line(back - w, tip, Color::srgb(1.0, 0.72, 0.84));
            }
            EnemyKind::Brute if action.timer < 0.8 => {
                let p = (action.timer / 0.8).clamp(0.0, 1.0);
                let end = logical_to_world(pos.0 + dir * 105.0, 3.0);
                let col = Color::srgb(1.0, 0.38 + p * 0.35, 0.14);
                let w = side * 24.0;
                gizmos.line(ground + w, end + w, col);
                gizmos.line(ground - w, end - w, col);
                let slam_iso = Isometry3d::new(end, Quat::from_rotation_x(FRAC_PI_2));
                gizmos.circle(slam_iso, 78.0, col);
                gizmos.circle(slam_iso, 16.0 + p * 62.0, Color::srgb(1.0, 0.76, 0.24));
            }
            _ => {}
        }
    }
}
