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

/// Updates all [`Hd2dBillboard`] transforms, walk-bobbing, horizontal flip, and hit-flash material swaps.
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
    let elapsed = time.elapsed_secs();
    let base_rot = Quat::from_rotation_x(BILLBOARD_PITCH);
    for (parent, mut billboard, mut transform, mut material) in &mut billboards {
        let Ok((parent_tf, facing, velocity, hit_flash)) = parents.get(parent.parent()) else {
            continue;
        };
        if let Some(facing) = facing
            && facing.0.x.abs() > 0.12
        {
            billboard.last_sign = if (facing.0.x >= 0.0) == billboard.default_faces_right {
                1.0
            } else {
                -1.0
            };
        }
        let speed_sq = velocity.map_or(0.0, |v| v.0.length_squared());
        let (bob, stretch_y, tilt) = if speed_sq > 25.0 {
            let phase = elapsed * billboard.bob_speed + billboard.bob_phase;
            let bob = phase.sin().abs() * (billboard.base_size * 0.055);
            let stretch_y = 1.0 + (phase * 2.0).sin() * 0.032;
            let tilt = phase.sin() * 0.045;
            (bob, stretch_y, tilt)
        } else {
            let phase = elapsed * 2.6 + billboard.bob_phase;
            (0.0, 1.0 + phase.sin() * 0.018, 0.0)
        };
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
        let (punch_x, punch_y) = if flashing { (1.16, 0.86) } else { (1.0, 1.0) };
        transform.translation = Vec3::new(
            0.0,
            billboard.feet_offset_y + billboard.base_size * 0.46 + bob,
            0.0,
        );
        transform.rotation = parent_tf.rotation.inverse() * base_rot * Quat::from_rotation_z(tilt);
        transform.scale = Vec3::new(
            billboard.base_size * billboard.last_sign * punch_x,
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
