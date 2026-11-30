use std::f32::consts::FRAC_PI_4;

use bevy::{light::NotShadowCaster, prelude::*};
use survivors_presentation::{WorldVisual, facing_rotation, models, world_transform};

use super::{VisualAssets, adapters, glow, polish};
use crate::game::{
    AltarKind, Boss, Collider, Elite, EliteAffix, Enemy, EnemyAction, EnemyKind, ExperienceGem,
    Facing, GameplayConfig, GoldPickup, HealingPickup, Health, InactiveEnemy,
    InactiveExperienceGem, InactiveGoldPickup, InactiveHealingPickup, InactiveProjectile,
    Invulnerability, Player, RunKit, WorldAltar, WorldPosition,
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
    assets: Res<VisualAssets>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    config: Res<GameplayConfig>,
    kit: Res<RunKit>,
    players: Query<(Entity, &WorldPosition), Added<Player>>,
) {
    let loadout = kit.loadout.as_ref().map_or("survivor", |id| id.as_str());
    let model = adapters::player_model_index(loadout);
    let (ring_color, lantern_color) = polish::hero_visual_palette(loadout);
    for (entity, position) in &players {
        let center_height = config.player.radius;
        let ring_material = materials.add(glow(ring_color, 8.0));
        commands
            .entity(entity)
            .insert((
                Mesh3d(assets.player_mesh.clone()),
                MeshMaterial3d(assets.player_material.clone()),
                world_transform(position.0, center_height),
                WorldVisual::at_height(center_height),
                models::ModelActor(model),
                survivors_presentation::interpolation::InterpolatedVisual::default(),
            ))
            .with_child((
                Mesh3d(assets.player_marker_mesh.clone()),
                MeshMaterial3d(ring_material),
                Transform::from_xyz(0.0, -center_height + 2.0, 0.0),
                NotShadowCaster,
            ))
            .with_child((
                PointLight {
                    color: lantern_color,
                    intensity: 12_000.0,
                    range: 120.0,
                    radius: 18.0,
                    shadow_maps_enabled: false,
                    ..default()
                },
                Transform::from_xyz(0.0, 42.0, 0.0),
            ));
    }
}

pub(super) fn attach_enemy_visuals(
    mut commands: Commands,
    assets: Res<VisualAssets>,
    config: Res<GameplayConfig>,
    enemies: NewEnemyQuery,
) {
    for (entity, enemy, position, elite, affix, boss, collider) in &enemies {
        let (mesh, material, base_height, model) = match enemy.kind {
            EnemyKind::Walker => (&assets.walker_mesh, &assets.walker_material, 14.0, 1),
            EnemyKind::Brute => (&assets.brute_mesh, &assets.brute_material, 17.0, 2),
            EnemyKind::Hunter => (&assets.hunter_mesh, &assets.hunter_material, 17.0, 3),
            EnemyKind::Ranged => (&assets.hunter_mesh, &assets.hunter_material, 16.0, 3),
            EnemyKind::Exploder => (&assets.walker_mesh, &assets.walker_material, 15.0, 1),
        };
        let material = match affix {
            Some(EliteAffix::Armored) => &assets.armored_material,
            Some(EliteAffix::Swift) => &assets.swift_material,
            Some(EliteAffix::Volatile) => &assets.volatile_material,
            Some(EliteAffix::Commander) => &assets.commander_material,
            None if elite.is_some() => &assets.elite_material,
            None => material,
        };
        let scale = collider.radius / config.enemies.base_radius;
        let center_height = base_height * scale;
        let mut actor = commands.entity(entity);
        actor.insert((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            world_transform(position.0, center_height).with_scale(Vec3::splat(scale)),
            WorldVisual::at_height(center_height),
            models::ModelActor(model),
            models::ModelPriority(if boss.is_some() {
                200
            } else if elite.is_some() {
                100
            } else {
                0
            }),
            survivors_presentation::interpolation::InterpolatedVisual::default(),
            Visibility::Visible,
        ));
        if elite.is_some() {
            actor.with_child((
                Mesh3d(assets.elite_marker_mesh.clone()),
                MeshMaterial3d(assets.elite_marker_material.clone()),
                Transform::from_xyz(0.0, -center_height / scale + 2.0, 0.0),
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
