//! HD-2D tilted billboard sprites, hit-flash material swapping, and rotating ground runes.

use bevy::prelude::*;
use survivors_core::{Facing, Velocity};

/// Pitch angle tilting upright HD-2D quads toward an overhead orthographic 2.5D camera.
pub const BILLBOARD_PITCH: f32 = -0.55;

/// Temporary hit-flash timer attached to an actor entity.
#[derive(Component, Debug, Clone, Copy)]
pub struct HitFlash {
    pub remaining: f32,
}

/// Child billboard visual driven by its parent entity's [`Facing`], [`Velocity`], and [`HitFlash`].
#[derive(Component)]
pub struct Hd2dBillboard {
    pub base_size: f32,
    pub feet_offset_y: f32,
    pub default_faces_right: bool,
    pub bob_phase: f32,
    pub bob_speed: f32,
    pub last_sign: f32,
    pub walk_cycle: f32,
    pub move_blend: f32,
    pub normal_material: Handle<StandardMaterial>,
    pub flash_material: Option<Handle<StandardMaterial>>,
}

/// Continuously rotates a ground-plane rune or aura mesh around the Y axis.
#[derive(Component, Debug, Clone, Copy)]
pub struct RotatingRune {
    pub speed: f32,
}

type BillboardParentQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static Transform,
        Option<&'static Facing>,
        Option<&'static Velocity>,
        Option<&'static HitFlash>,
    ),
    Without<Hd2dBillboard>,
>;

/// Decays and removes expired [`HitFlash`] components.
pub fn tick_hit_flashes(
    mut commands: Commands,
    time: Res<Time>,
    mut flashes: Query<(Entity, &mut HitFlash)>,
) {
    let dt = time.delta_secs();
    for (entity, mut flash) in &mut flashes {
        flash.remaining -= dt;
        if flash.remaining <= 0.0 {
            commands.entity(entity).remove::<HitFlash>();
        }
    }
}

/// Updates all [`Hd2dBillboard`] transforms with smooth grounded stride, velocity-based facing
/// hysteresis, subtle forward lean, and hit-flash material swaps.
pub fn update_hd2d_billboards(
    time: Res<Time>,
    parents: BillboardParentQuery,
    mut billboards: Query<(
        &ChildOf,
        &mut Hd2dBillboard,
        &mut Transform,
        &mut MeshMaterial3d<StandardMaterial>,
    )>,
) {
    let dt = time.delta_secs().min(0.05);
    let elapsed = time.elapsed_secs();
    let base_rot = Quat::from_rotation_x(BILLBOARD_PITCH);
    for (parent, mut billboard, mut transform, mut material) in &mut billboards {
        let Ok((parent_tf, facing, velocity, hit_flash)) = parents.get(parent.parent()) else {
            continue;
        };
        let vel = velocity.map_or(Vec2::ZERO, |v| v.0);
        let speed = vel.length();
        // Prefer horizontal movement direction when moving so characters never moonwalk;
        // fall back to Facing only when idle with a generous deadzone to prevent jitter.
        let desired_dir_x = if vel.x.abs() > 14.0 {
            Some(vel.x)
        } else if speed <= 14.0 {
            facing.filter(|f| f.0.x.abs() > 0.25).map(|f| f.0.x)
        } else {
            None
        };
        if let Some(dir_x) = desired_dir_x {
            billboard.last_sign = if (dir_x >= 0.0) == billboard.default_faces_right {
                1.0
            } else {
                -1.0
            };
        }

        let moving = speed > 14.0;
        let target_blend = if moving { 1.0 } else { 0.0 };
        billboard.move_blend += (target_blend - billboard.move_blend) * (dt * 14.0).min(1.0);
        if billboard.move_blend > 0.01 {
            let speed_scale = (speed / 170.0).clamp(0.65, 1.35);
            billboard.walk_cycle += dt * billboard.bob_speed * speed_scale;
        }

        let blend = billboard.move_blend;
        let lean_x = (vel.x / 220.0).clamp(-1.0, 1.0);
        // Each trig term is gated behind the blend that weights it: idlers skip
        // the stride cycle, movers skip idle breathing.
        let (mut step_lift, mut stride_tilt, mut footfall_squash) = (0.0, 0.0, 0.0);
        if blend > 0.01 {
            let step_sin = (billboard.walk_cycle + billboard.bob_phase).sin();
            // Grounded step arc: subtle foot lift without pogo-stick hopping
            step_lift = step_sin.abs() * (billboard.base_size * 0.024) * blend;
            // Gentle stride sway + subtle forward lean into horizontal velocity
            stride_tilt = (step_sin * 0.028 - lean_x * 0.042) * blend;
            footfall_squash = (1.0 - step_sin.abs()) * 0.018 * blend;
        }
        // Calm idle breathing blended smoothly into crisp footfall compression
        let idle_breath = if blend < 0.99 {
            (elapsed * 2.4 + billboard.bob_phase).sin() * 0.010 * (1.0 - blend)
        } else {
            0.0
        };
        let stretch_y = 1.0 + idle_breath - footfall_squash;
        let stretch_x = 1.0 + footfall_squash * 0.6;

        let flashing = hit_flash.is_some_and(|flash| flash.remaining > 0.0);
        if let Some(flash_mat) = &billboard.flash_material {
            let desired = if flashing {
                flash_mat
            } else {
                &billboard.normal_material
            };
            if material.0 != *desired {
                material.0 = desired.clone();
            }
        }
        let (punch_x, punch_y) = if flashing { (1.14, 0.88) } else { (1.0, 1.0) };
        transform.translation = Vec3::new(
            0.0,
            billboard.feet_offset_y + billboard.base_size * 0.48 + step_lift,
            0.0,
        );
        transform.rotation =
            parent_tf.rotation.inverse() * base_rot * Quat::from_rotation_z(stride_tilt);
        transform.scale = Vec3::new(
            billboard.base_size * billboard.last_sign * stretch_x * punch_x,
            billboard.base_size * stretch_y * punch_y,
            1.0,
        );
    }
}

/// Spins [`RotatingRune`] meshes around the vertical axis.
pub fn rotate_runes(time: Res<Time>, mut runes: Query<(&RotatingRune, &mut Transform)>) {
    let dt = time.delta_secs();
    for (rune, mut transform) in &mut runes {
        transform.rotate_y(rune.speed * dt);
    }
}

/// Procedural 3D curved crescent blade mesh in the XZ plane (pointing along -Z).
pub fn crescent_arc_mesh(
    inner_r: f32,
    outer_r: f32,
    thickness: f32,
    segments: usize,
    arc_span: f32,
) -> Mesh {
    use bevy::{
        asset::RenderAssetUsages,
        mesh::{Indices, PrimitiveTopology},
    };
    use std::f32::consts::PI;

    let segs = segments.max(4);
    let half_t = thickness * 0.5;
    let mut positions = Vec::with_capacity((segs + 1) * 4);
    let mut normals = Vec::with_capacity((segs + 1) * 4);
    let mut uvs = Vec::with_capacity((segs + 1) * 4);
    let mut indices = Vec::with_capacity(segs * 12);

    for i in 0..=segs {
        let u = i as f32 / segs as f32;
        let angle = -arc_span * 0.5 + u * arc_span;
        let taper = (u * PI).sin().powf(0.65);
        let r_mid = (inner_r + outer_r) * 0.5;
        let half_w = (outer_r - inner_r) * 0.5 * taper.max(0.06);
        let ri = r_mid - half_w;
        let ro = r_mid + half_w;
        let y = half_t * taper.max(0.15);
        let (s, c) = angle.sin_cos();
        let ix = s * ri;
        let iz = -c * ri + inner_r * 0.45;
        let ox = s * ro;
        let oz = -c * ro + inner_r * 0.45;

        positions.push([ix, y, iz]);
        positions.push([ox, y * 0.35, oz]);
        positions.push([ix, -y, iz]);
        positions.push([ox, -y * 0.35, oz]);

        normals.push([0.0, 1.0, 0.0]);
        normals.push([0.0, 1.0, 0.0]);
        normals.push([0.0, -1.0, 0.0]);
        normals.push([0.0, -1.0, 0.0]);

        uvs.push([u, 0.0]);
        uvs.push([u, 1.0]);
        uvs.push([u, 0.0]);
        uvs.push([u, 1.0]);
    }

    for i in 0..segs {
        let a = (i * 4) as u32;
        let b = ((i + 1) * 4) as u32;
        indices.extend_from_slice(&[a, a + 1, b + 1, a, b + 1, b]);
        indices.extend_from_slice(&[a + 2, b + 3, a + 3, a + 2, b + 2, b + 3]);
    }

    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(Indices::U32(indices))
}
