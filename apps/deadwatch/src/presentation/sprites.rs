use bevy::prelude::*;

use crate::game::{DamageApplied, DamageSource, EliteAffix, Enemy, EnemyKind, Facing, Velocity};

/// Pitch angle tilting upright HD-2D quads toward the orthographic camera at (0, 680, 760).
const BILLBOARD_PITCH: f32 = -0.55;

#[derive(Resource)]
pub(super) struct SpriteVisualAssets {
    pub quad_mesh: Handle<Mesh>,
    pub ground_quad_mesh: Handle<Mesh>,
    pub shadow_material: Handle<StandardMaterial>,
    pub elite_ring_material: Handle<StandardMaterial>,
    pub boss_ring_material: Handle<StandardMaterial>,
    pub affix_rings: [Handle<StandardMaterial>; 4],
    heroes: [Handle<StandardMaterial>; 6],
    enemies: [Handle<StandardMaterial>; 6],
    enemies_flash: [Handle<StandardMaterial>; 6],
}

impl SpriteVisualAssets {
    pub(super) fn hero_material(&self, loadout: &str) -> Handle<StandardMaterial> {
        let index = match loadout {
            "runner" => 1,
            "medic" => 2,
            "breaker" => 3,
            "warden" => 4,
            "ghost" => 5,
            _ => 0,
        };
        self.heroes[index].clone()
    }

    pub(super) fn enemy_material(&self, kind: EnemyKind, is_boss: bool) -> Handle<StandardMaterial> {
        self.enemies[enemy_index(kind, is_boss)].clone()
    }

    pub(super) fn enemy_flash_material(
        &self,
        kind: EnemyKind,
        is_boss: bool,
    ) -> Handle<StandardMaterial> {
        self.enemies_flash[enemy_index(kind, is_boss)].clone()
    }

    pub(super) fn affix_ring_material(&self, affix: EliteAffix) -> Handle<StandardMaterial> {
        let index = match affix {
            EliteAffix::Armored => 0,
            EliteAffix::Swift => 1,
            EliteAffix::Volatile => 2,
            EliteAffix::Commander => 3,
        };
        self.affix_rings[index].clone()
    }
}

fn enemy_index(kind: EnemyKind, is_boss: bool) -> usize {
    if is_boss {
        5
    } else {
        match kind {
            EnemyKind::Walker => 0,
            EnemyKind::Brute => 1,
            EnemyKind::Hunter => 2,
            EnemyKind::Ranged => 3,
            EnemyKind::Exploder => 4,
        }
    }
}

#[derive(Component)]
pub(super) struct HitFlash {
    pub remaining: f32,
}

#[derive(Component)]
pub(super) struct Hd2dBillboard {
    pub base_size: f32,
    pub feet_offset_y: f32,
    pub default_faces_right: bool,
    pub bob_phase: f32,
    pub bob_speed: f32,
    pub last_sign: f32,
    pub normal_material: Handle<StandardMaterial>,
    pub flash_material: Option<Handle<StandardMaterial>>,
}

#[derive(Component)]
pub(super) struct RotatingRune {
    pub speed: f32,
}

pub(super) fn setup_sprite_assets(
    mut commands: Commands,
    server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let sprite_mat = |materials: &mut Assets<StandardMaterial>, path: &str, tint: Color| {
        materials.add(StandardMaterial {
            base_color: tint,
            base_color_texture: Some(server.load(path.to_owned())),
            alpha_mode: AlphaMode::Mask(0.42),
            unlit: true,
            cull_mode: None,
            double_sided: true,
            ..default()
        })
    };

    let ring_mat = |materials: &mut Assets<StandardMaterial>, color: Color, strength: f32| {
        materials.add(StandardMaterial {
            base_color: color,
            base_color_texture: Some(server.load("textures/vfx/magic_ring.png")),
            emissive: LinearRgba::from(color) * strength,
            alpha_mode: AlphaMode::Add,
            unlit: true,
            cull_mode: None,
            double_sided: true,
            ..default()
        })
    };

    let hero_tint = Color::srgb(1.08, 1.06, 1.02);
    let enemy_tint = Color::srgb(1.04, 1.00, 0.98);
    let boss_tint = Color::srgb(1.12, 0.96, 0.94);

    let heroes = [
        sprite_mat(&mut materials, "textures/sprites/hero_survivor.png", hero_tint),
        sprite_mat(&mut materials, "textures/sprites/hero_runner.png", hero_tint),
        sprite_mat(&mut materials, "textures/sprites/hero_medic.png", hero_tint),
        sprite_mat(&mut materials, "textures/sprites/hero_breaker.png", hero_tint),
        sprite_mat(&mut materials, "textures/sprites/hero_warden.png", hero_tint),
        sprite_mat(&mut materials, "textures/sprites/hero_ghost.png", hero_tint),
    ];

    let enemies = [
        sprite_mat(&mut materials, "textures/sprites/enemy_walker.png", enemy_tint),
        sprite_mat(&mut materials, "textures/sprites/enemy_brute.png", enemy_tint),
        sprite_mat(&mut materials, "textures/sprites/enemy_hunter.png", enemy_tint),
        sprite_mat(&mut materials, "textures/sprites/enemy_ranged.png", enemy_tint),
        sprite_mat(&mut materials, "textures/sprites/enemy_exploder.png", enemy_tint),
        sprite_mat(&mut materials, "textures/sprites/enemy_boss.png", boss_tint),
    ];

    let flash_tint = Color::srgb(3.4, 3.1, 2.7);
    let enemies_flash = [
        sprite_mat(&mut materials, "textures/sprites/enemy_walker.png", flash_tint),
        sprite_mat(&mut materials, "textures/sprites/enemy_brute.png", flash_tint),
        sprite_mat(&mut materials, "textures/sprites/enemy_hunter.png", flash_tint),
        sprite_mat(&mut materials, "textures/sprites/enemy_ranged.png", flash_tint),
        sprite_mat(&mut materials, "textures/sprites/enemy_exploder.png", flash_tint),
        sprite_mat(&mut materials, "textures/sprites/enemy_boss.png", flash_tint),
    ];

    let affix_rings = [
        ring_mat(&mut materials, Color::srgb(0.45, 0.65, 0.95), 4.0),
        ring_mat(&mut materials, Color::srgb(0.20, 0.88, 0.95), 4.5),
        ring_mat(&mut materials, Color::srgb(0.95, 0.85, 0.18), 5.0),
        ring_mat(&mut materials, Color::srgb(0.76, 0.32, 0.95), 4.5),
    ];

    let shadow_material = materials.add(StandardMaterial {
        base_color: Color::srgba(1.0, 1.0, 1.0, 0.80),
        base_color_texture: Some(server.load("textures/vfx/contact_shadow.png")),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        cull_mode: None,
        double_sided: true,
        ..default()
    });

    let elite_ring_material = ring_mat(&mut materials, Color::srgb(1.0, 0.46, 0.14), 4.8);
    let boss_ring_material = ring_mat(&mut materials, Color::srgb(1.0, 0.16, 0.18), 6.0);

    commands.insert_resource(SpriteVisualAssets {
        quad_mesh: meshes.add(Rectangle::new(1.0, 1.0)),
        ground_quad_mesh: meshes.add(Plane3d::default().mesh().size(1.0, 1.0)),
        shadow_material,
        elite_ring_material,
        boss_ring_material,
        affix_rings,
        heroes,
        enemies,
        enemies_flash,
    });
}

pub(super) fn hero_ring_material(
    server: &AssetServer,
    materials: &mut Assets<StandardMaterial>,
    color: Color,
) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial {
        base_color: color,
        base_color_texture: Some(server.load("textures/vfx/magic_ring.png")),
        emissive: LinearRgba::from(color) * 4.2,
        alpha_mode: AlphaMode::Add,
        unlit: true,
        cull_mode: None,
        double_sided: true,
        ..default()
    })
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

pub(super) fn trigger_hit_flash(
    mut commands: Commands,
    time: Res<Time>,
    mut applied: MessageReader<DamageApplied>,
    enemies: Query<(), With<Enemy>>,
    mut flashes: Query<(Entity, &mut HitFlash)>,
) {
    let dt = time.delta_secs();
    for (entity, mut flash) in &mut flashes {
        flash.remaining -= dt;
        if flash.remaining <= 0.0 {
            commands.entity(entity).remove::<HitFlash>();
        }
    }
    for hit in applied.read() {
        if !matches!(hit.source, DamageSource::EnemyContact) && enemies.contains(hit.target) {
            commands.entity(hit.target).insert(HitFlash { remaining: 0.11 });
        }
    }
}

pub(super) fn update_hd2d_billboards(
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

pub(super) fn rotate_runes(time: Res<Time>, mut runes: Query<(&RotatingRune, &mut Transform)>) {
    let dt = time.delta_secs();
    for (rune, mut transform) in &mut runes {
        transform.rotate_y(rune.speed * dt);
    }
}
