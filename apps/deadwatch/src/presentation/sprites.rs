use bevy::prelude::*;
pub(super) use survivors_presentation::hd2d::{
    Hd2dBillboard, HitFlash, RotatingRune, rotate_runes, tick_hit_flashes, update_hd2d_billboards,
};

use crate::game::{DamageApplied, DamageSource, EliteAffix, Enemy, EnemyKind};

#[derive(Resource)]
pub(super) struct SpriteVisualAssets {
    pub quad_mesh: Handle<Mesh>,
    pub ground_quad_mesh: Handle<Mesh>,
    pub shadow_material: Handle<StandardMaterial>,
    pub elite_ring_material: Handle<StandardMaterial>,
    pub boss_ring_material: Handle<StandardMaterial>,
    pub affix_rings: [Handle<StandardMaterial>; 4],
    pub turret_material: Handle<StandardMaterial>,
    pub wraith_material: Handle<StandardMaterial>,
    heroes: [Handle<StandardMaterial>; 8],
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
            "necromancer" => 6,
            "artificer" => 7,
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
        sprite_mat(
            &mut materials,
            "textures/sprites/hero_necromancer.png",
            hero_tint,
        ),
        sprite_mat(
            &mut materials,
            "textures/sprites/hero_artificer.png",
            hero_tint,
        ),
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
    let turret_material = sprite_mat(
        &mut materials,
        "textures/sprites/summon_turret.png",
        Color::srgb(1.14, 1.08, 0.96),
    );
    let wraith_material = sprite_mat(
        &mut materials,
        "textures/sprites/summon_wraith.png",
        Color::srgb(0.92, 1.24, 1.16),
    );

    commands.insert_resource(SpriteVisualAssets {
        quad_mesh: meshes.add(Rectangle::new(1.0, 1.0)),
        ground_quad_mesh: meshes.add(Plane3d::default().mesh().size(1.0, 1.0)),
        shadow_material,
        elite_ring_material,
        boss_ring_material,
        affix_rings,
        turret_material,
        wraith_material,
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

pub(super) fn trigger_hit_flash(
    mut commands: Commands,
    time: Res<Time>,
    mut applied: MessageReader<DamageApplied>,
    enemies: Query<(), With<Enemy>>,
    flashes: Query<(Entity, &mut HitFlash)>,
) {
    tick_hit_flashes(commands.reborrow(), time, flashes);
    for hit in applied.read() {
        if !matches!(hit.source, DamageSource::EnemyContact) && enemies.contains(hit.target) {
            commands.entity(hit.target).insert(HitFlash { remaining: 0.11 });
        }
    }
}
