use std::f32::consts::FRAC_PI_2;

use bevy::{light::NotShadowCaster, prelude::*};
use survivors_presentation::{WorldVisual, facing_rotation, world_transform};

use super::{
    sprites::{Hd2dBillboard, RotatingRune, SpriteVisualAssets},
    vfx::VfxMeshes,
};
use crate::game::{
    WorldPosition,
    hero_arts::{GravityVortex, RollingMeteor, SoulWave},
    hero_summons::{RuneTurret, SoulWraith},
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

