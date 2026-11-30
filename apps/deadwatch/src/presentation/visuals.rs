use std::f32::consts::FRAC_PI_4;

use bevy::{light::NotShadowCaster, prelude::*};
use survivors_presentation::{WorldVisual, facing_rotation, world_transform};

use super::{
    VisualAssets, polish,
    sprites::{Hd2dBillboard, RotatingRune, SpriteVisualAssets, hero_ring_material},
};
use crate::game::{
    AltarKind, Boss, Collider, Elite, EliteAffix, Enemy, EnemyAction, EnemyKind, ExperienceGem,
    Facing, GameplayConfig, GoldPickup, HealingPickup, Health, InactiveEnemy,
    InactiveExperienceGem, InactiveGoldPickup, InactiveHealingPickup, InactiveProjectile,
    Invulnerability, Player, RunKit, WorldAltar, WorldPosition,
    props::{BreakableProp, MagnetOrb},
};

#[derive(Component)]
pub(super) struct AttackTelegraph(Entity);

type NewEnemyQuery<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static Enemy,
        &'static WorldPosition,
        Option<&'static Elite>,
        Option<&'static EliteAffix>,
        Option<&'static Boss>,
        &'static Collider,
    ),
    Added<Enemy>,
>;

type TelegraphActorQuery<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static WorldPosition,
        &'static Facing,
        &'static EnemyAction,
        Option<&'static Boss>,
        Option<&'static Enemy>,
    ),
    Without<AttackTelegraph>,
>;

type InactiveVisualFilter = Or<(
    Added<InactiveEnemy>,
    Added<InactiveProjectile>,
    Added<InactiveExperienceGem>,
    Added<InactiveGoldPickup>,
    Added<InactiveHealingPickup>,
)>;

type PickupVisualFilter = (Or<(With<ExperienceGem>, With<GoldPickup>)>, Without<Player>);

pub(super) fn attach_player_visual(
    mut commands: Commands,
    server: Res<AssetServer>,
    sprites: Res<SpriteVisualAssets>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    config: Res<GameplayConfig>,
    kit: Res<RunKit>,
    players: Query<(Entity, &WorldPosition), Added<Player>>,
) {
    let loadout = kit.loadout.as_ref().map_or("survivor", |id| id.as_str());
    let (ring_color, lantern_color) = polish::hero_visual_palette(loadout);
    let hero_mat = sprites.hero_material(loadout);
    for (entity, position) in &players {
        let center_height = config.player.radius;
        let sprite_size = config.player.radius * 5.0;
        let ring_size = config.player.radius * 3.2;
        let shadow_size = config.player.radius * 2.6;
        let ring_material = hero_ring_material(&server, &mut materials, ring_color);
        commands
            .entity(entity)
            .insert((
                world_transform(position.0, center_height),
                WorldVisual::at_height(center_height),
                survivors_presentation::interpolation::InterpolatedVisual::default(),
                Visibility::Visible,
            ))
            .with_child((
                Mesh3d(sprites.quad_mesh.clone()),
                MeshMaterial3d(hero_mat.clone()),
                Transform::from_xyz(0.0, -center_height + sprite_size * 0.46, 0.0)
                    .with_scale(Vec3::new(sprite_size, sprite_size, 1.0)),
                Hd2dBillboard {
                    base_size: sprite_size,
                    feet_offset_y: -center_height,
                    default_faces_right: true,
                    bob_phase: 0.0,
                    bob_speed: 11.5,
                    last_sign: 1.0,
                    normal_material: hero_mat.clone(),
                    flash_material: None,
                },
                NotShadowCaster,
            ))
            .with_child((
                Mesh3d(sprites.ground_quad_mesh.clone()),
                MeshMaterial3d(sprites.shadow_material.clone()),
                Transform::from_xyz(0.0, -center_height + 0.55, 0.0)
                    .with_scale(Vec3::new(shadow_size, 1.0, shadow_size * 0.72)),
                NotShadowCaster,
            ))
            .with_child((
                Mesh3d(sprites.ground_quad_mesh.clone()),
                MeshMaterial3d(ring_material),
                Transform::from_xyz(0.0, -center_height + 0.9, 0.0)
                    .with_scale(Vec3::new(ring_size, 1.0, ring_size)),
                RotatingRune { speed: 0.65 },
                NotShadowCaster,
            ))
            .with_child((
                PointLight {
                    color: lantern_color,
                    intensity: 2_400_000.0,
                    range: 260.0,
                    radius: 18.0,
                    shadow_maps_enabled: false,
                    ..default()
                },
                Transform::from_xyz(0.0, 52.0, 0.0),
            ));
    }
}

pub(super) fn attach_enemy_visuals(
    mut commands: Commands,
    sprites: Res<SpriteVisualAssets>,
    config: Res<GameplayConfig>,
    enemies: NewEnemyQuery,
) {
    for (entity, enemy, position, elite, affix, boss, collider) in &enemies {
        let is_boss = boss.is_some();
        let (base_height, base_size, bob_speed) = if is_boss {
            (22.0, 78.0, 6.2)
        } else {
            match enemy.kind {
                EnemyKind::Walker => (14.0, 66.0, 8.8),
                EnemyKind::Brute => (17.0, 80.0, 6.8),
                EnemyKind::Hunter => (16.0, 68.0, 13.0),
                EnemyKind::Ranged => (16.0, 70.0, 7.6),
                EnemyKind::Exploder => (15.0, 68.0, 10.2),
            }
        };
        let scale = collider.radius / config.enemies.base_radius;
        let center_height = base_height * scale;
        let feet_offset_y = -center_height / scale;
        let phase = (entity.index_u32() as f32) * 1.37;
        let sprite_mat = sprites.enemy_material(enemy.kind, is_boss);
        let flash_mat = sprites.enemy_flash_material(enemy.kind, is_boss);
        let shadow_size = config.enemies.base_radius * 2.4;

        let mut actor = commands.entity(entity);
        actor
            .insert((
                world_transform(position.0, center_height).with_scale(Vec3::splat(scale)),
                WorldVisual::at_height(center_height),
                survivors_presentation::interpolation::InterpolatedVisual::default(),
                Visibility::Visible,
            ))
            .with_child((
                Mesh3d(sprites.quad_mesh.clone()),
                MeshMaterial3d(sprite_mat.clone()),
                Transform::from_xyz(0.0, feet_offset_y + base_size * 0.46, 0.0)
                    .with_scale(Vec3::new(base_size, base_size, 1.0)),
                Hd2dBillboard {
                    base_size,
                    feet_offset_y,
                    default_faces_right: false,
                    bob_phase: phase,
                    bob_speed,
                    last_sign: 1.0,
                    normal_material: sprite_mat,
                    flash_material: Some(flash_mat),
                },
                NotShadowCaster,
            ))
            .with_child((
                Mesh3d(sprites.ground_quad_mesh.clone()),
                MeshMaterial3d(sprites.shadow_material.clone()),
                Transform::from_xyz(0.0, feet_offset_y + 0.45, 0.0)
                    .with_scale(Vec3::new(shadow_size, 1.0, shadow_size * 0.72)),
                NotShadowCaster,
            ));

        if is_boss || elite.is_some() {
            let ring_mat = if is_boss {
                sprites.boss_ring_material.clone()
            } else if let Some(affix) = affix {
                sprites.affix_ring_material(*affix)
            } else {
                sprites.elite_ring_material.clone()
            };
            let ring_size = config.enemies.base_radius * if is_boss { 3.5 } else { 3.0 };
            actor.with_child((
                Mesh3d(sprites.ground_quad_mesh.clone()),
                MeshMaterial3d(ring_mat),
                Transform::from_xyz(0.0, feet_offset_y + 0.85, 0.0)
                    .with_scale(Vec3::new(ring_size, 1.0, ring_size)),
                RotatingRune {
                    speed: if is_boss { -0.55 } else { -0.85 },
                },
                NotShadowCaster,
            ));
        }
    }
}

pub(super) fn attach_gem_visuals(
    mut commands: Commands,
    assets: Res<VisualAssets>,
    gems: Query<(Entity, &WorldPosition), Added<ExperienceGem>>,
) {
    for (entity, position) in &gems {
        let mut visual = WorldVisual::at_height(10.0);
        visual.rotation_offset = Quat::from_rotation_z(FRAC_PI_4);
        commands.entity(entity).insert((
            Mesh3d(assets.gem_mesh.clone()),
            MeshMaterial3d(assets.gem_material.clone()),
            world_transform(position.0, visual.center_height).with_rotation(visual.rotation_offset),
            visual,
            Visibility::Visible,
            NotShadowCaster,
        ));
    }
}

pub(super) fn attach_gold_visuals(
    mut commands: Commands,
    assets: Res<VisualAssets>,
    golds: Query<(Entity, &WorldPosition), Added<GoldPickup>>,
) {
    for (entity, position) in &golds {
        commands.entity(entity).insert((
            Mesh3d(assets.gold_mesh.clone()),
            MeshMaterial3d(assets.gold_material.clone()),
            world_transform(position.0, 4.0),
            WorldVisual::at_height(4.0),
            Visibility::Visible,
            NotShadowCaster,
        ));
    }
}

pub(super) fn attach_healing_visuals(
    mut commands: Commands,
    assets: Res<VisualAssets>,
    pickups: Query<(Entity, &WorldPosition), Added<HealingPickup>>,
) {
    for (entity, position) in &pickups {
        commands.entity(entity).insert((
            Mesh3d(assets.healing_mesh.clone()),
            MeshMaterial3d(assets.healing_material.clone()),
            world_transform(position.0, 11.0),
            WorldVisual::at_height(11.0),
            Visibility::Visible,
            NotShadowCaster,
        ));
    }
}

pub(super) fn attach_altar_visuals(
    mut commands: Commands,
    assets: Res<VisualAssets>,
    altars: Query<(Entity, &WorldPosition, &WorldAltar), Added<WorldAltar>>,
) {
    for (entity, position, altar) in &altars {
        let material = match altar.kind {
            AltarKind::Healing => assets.altar_material.clone(),
            AltarKind::Overdrive => assets.gem_material.clone(),
            AltarKind::Greed => assets.gold_material.clone(),
        };
        commands.entity(entity).insert((
            Mesh3d(assets.healing_mesh.clone()),
            MeshMaterial3d(material),
            world_transform(position.0, 16.0).with_scale(Vec3::splat(1.6)),
            WorldVisual::at_height(16.0),
            Visibility::Visible,
            NotShadowCaster,
        ));
    }
}

pub(super) fn sync_telegraphs(
    mut commands: Commands,
    assets: Res<VisualAssets>,
    enemies: TelegraphActorQuery,
    existing: Query<(Entity, &AttackTelegraph), Without<EnemyAction>>,
) {
    let mut needed = std::collections::HashSet::new();
    for (entity, position, facing, action, boss, enemy) in &enemies {
        let winding = if let Some(boss) = boss {
            (3.0..4.0).contains(&boss.timer)
        } else {
            let windup = match enemy.map(|e| e.kind) {
                Some(EnemyKind::Hunter) => 0.7,
                Some(EnemyKind::Brute) => 0.8,
                Some(EnemyKind::Ranged) => 0.7,
                Some(EnemyKind::Exploder) => 0.8,
                _ => 0.0,
            };
            windup > 0.0 && action.phase == 1 && action.timer < windup
        };
        if !winding {
            continue;
        }
        needed.insert(entity);
        let dir = facing.0.normalize_or_zero();
        let mut transform = world_transform(position.0 + dir * 55.0, 1.4);
        transform.rotation = facing_rotation(if dir == Vec2::ZERO { Vec2::Y } else { dir });
        if let Some((telegraph, _)) = existing.iter().find(|(_, mark)| mark.0 == entity) {
            commands.entity(telegraph).insert(transform);
        } else {
            commands.spawn((
                AttackTelegraph(entity),
                Mesh3d(assets.telegraph_mesh.clone()),
                MeshMaterial3d(assets.telegraph_material.clone()),
                transform,
                NotShadowCaster,
                Visibility::Visible,
            ));
        }
    }
    for (telegraph, mark) in &existing {
        if !needed.contains(&mark.0) {
            commands.entity(telegraph).try_despawn();
        }
    }
}

pub(super) fn hide_inactive_visuals(mut visuals: Query<&mut Visibility, InactiveVisualFilter>) {
    for mut visibility in &mut visuals {
        *visibility = Visibility::Hidden;
    }
}

pub(super) fn attach_prop_visuals(
    mut commands: Commands,
    sprites: Res<SpriteVisualAssets>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    barrels: Query<(Entity, &WorldPosition, &BreakableProp), Added<BreakableProp>>,
    orbs: Query<(Entity, &WorldPosition), Added<MagnetOrb>>,
) {
    if !barrels.is_empty() {
        let body_mesh = meshes.add(Cylinder::new(13.5, 24.0));
        let band_mesh = meshes.add(Cylinder::new(14.6, 3.6));
        let wood_mat = materials.add(StandardMaterial {
            base_color: Color::srgb(0.46, 0.27, 0.14),
            perceptual_roughness: 0.85,
            ..default()
        });
        let explosive_body_mat = materials.add(StandardMaterial {
            base_color: Color::srgb(0.68, 0.16, 0.10),
            emissive: LinearRgba::new(0.45, 0.08, 0.03, 1.0),
            perceptual_roughness: 0.65,
            ..default()
        });
        let iron_mat = materials.add(StandardMaterial {
            base_color: Color::srgb(0.28, 0.28, 0.32),
            emissive: LinearRgba::new(0.9, 0.55, 0.18, 1.0),
            metallic: 0.65,
            perceptual_roughness: 0.4,
            ..default()
        });
        let explosive_band_mat = materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.45, 0.15),
            emissive: LinearRgba::new(2.8, 0.85, 0.18, 1.0),
            metallic: 0.4,
            perceptual_roughness: 0.3,
            ..default()
        });
        for (entity, position, prop) in &barrels {
            let body = if prop.explosive {
                explosive_body_mat.clone()
            } else {
                wood_mat.clone()
            };
            let band = if prop.explosive {
                explosive_band_mat.clone()
            } else {
                iron_mat.clone()
            };
            commands
                .entity(entity)
                .insert((
                    world_transform(position.0, 12.0),
                    WorldVisual::at_height(12.0),
                    Visibility::Visible,
                ))
                .with_child((Mesh3d(body_mesh.clone()), MeshMaterial3d(body)))
                .with_child((
                    Mesh3d(band_mesh.clone()),
                    MeshMaterial3d(band.clone()),
                    Transform::from_xyz(0.0, 6.0, 0.0),
                ))
                .with_child((
                    Mesh3d(band_mesh.clone()),
                    MeshMaterial3d(band),
                    Transform::from_xyz(0.0, -6.0, 0.0),
                ));
        }
    }

    if !orbs.is_empty() {
        let orb_mesh = meshes.add(Sphere::new(11.0));
        let orb_mat = materials.add(StandardMaterial {
            base_color: Color::srgb(0.32, 0.92, 1.0),
            emissive: LinearRgba::new(0.6, 3.8, 5.2, 1.0),
            unlit: true,
            ..default()
        });
        for (entity, position) in &orbs {
            commands
                .entity(entity)
                .insert((
                    Mesh3d(orb_mesh.clone()),
                    MeshMaterial3d(orb_mat.clone()),
                    world_transform(position.0, 14.0),
                    WorldVisual::at_height(14.0),
                    Visibility::Visible,
                    NotShadowCaster,
                ))
                .with_child((
                    Mesh3d(sprites.ground_quad_mesh.clone()),
                    MeshMaterial3d(sprites.affix_ring_material(EliteAffix::Swift)),
                    Transform::from_xyz(0.0, -13.0, 0.0).with_scale(Vec3::new(42.0, 1.0, 42.0)),
                    RotatingRune { speed: 2.2 },
                    NotShadowCaster,
                ));
        }
    }
}

pub(super) fn animate_visuals(
    time: Res<Time>,
    mut players: Query<(&Health, &Invulnerability, &mut Visibility), With<Player>>,
    mut gems: Query<(&WorldVisual, &mut Transform), PickupVisualFilter>,
) {
    for (health, invulnerability, mut visibility) in &mut players {
        let next = if health.current > 0.0
            && invulnerability.remaining > 0.0
            && (time.elapsed_secs() * 18.0) as i32 % 2 == 0
        {
            Visibility::Hidden
        } else {
            Visibility::Visible
        };
        visibility.set_if_neq(next);
    }

    for (visual, mut transform) in &mut gems {
        transform.translation.y = visual.center_height + (time.elapsed_secs() * 4.0).sin() * 2.0;
        transform.rotation =
            Quat::from_rotation_y(time.elapsed_secs() * 2.8) * visual.rotation_offset;
    }
}
