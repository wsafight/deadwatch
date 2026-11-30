use bevy::prelude::*;
use survivors_gameplay::ActorDefeated;
use survivors_presentation::logical_to_world;
pub(super) use survivors_presentation::transient_vfx::{
    VfxBudget, VfxMaterialPool, VfxMeshes, VfxSpec, setup_vfx_meshes, spawn_beam, spawn_flash, spawn_vfx,
    tick_transient_lights, tick_transient_vfx,
};

use super::vfx_art_events::{animate_art_entities, spawn_art_vfx_events};
use super::vfx_arts::{attach_art_entity_visuals, setup_art_entity_assets};
use super::vfx_enemies::{
    animate_enemy_bolts, attach_enemy_bolt_visuals, draw_enemy_telegraphs_and_auras,
    setup_enemy_bolt_assets,
};
use super::vfx_enemy_skills::spawn_enemy_skill_vfx;
use super::vfx_skills::{spawn_cast_skill_vfx, spawn_hero_skill_vfx};
use crate::{
    app_state::GameState,
    game::{Player, RunStats, WorldPosition, props::MagnetSurge},
};

pub struct CombatVfxPlugin;

impl Plugin for CombatVfxPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<VfxBudget>()
            .init_resource::<VfxMaterialPool>()
            .add_systems(
                Startup,
                (
                    setup_vfx_meshes,
                    setup_enemy_bolt_assets,
                    setup_art_entity_assets,
                ),
            )
            .add_systems(
                Update,
                (
                    spawn_cast_skill_vfx,
                    spawn_hero_skill_vfx,
                    spawn_art_vfx_events,
                    spawn_enemy_skill_vfx,
                    attach_art_entity_visuals,
                    attach_enemy_bolt_visuals,
                    animate_art_entities,
                    animate_enemy_bolts,
                    draw_enemy_telegraphs_and_auras,
                    spawn_level_up_vfx,
                    spawn_defeat_vfx,
                    spawn_magnet_vfx,
                    tick_transient_vfx,
                    tick_transient_lights,
                )
                    .run_if(not(in_state(GameState::Paused))),
            );
    }
}

#[allow(clippy::too_many_arguments)]
fn spawn_level_up_vfx(
    mut commands: Commands,
    state: Res<State<GameState>>,
    stats: Res<RunStats>,
    meshes: Option<Res<VfxMeshes>>,
    mut pool: ResMut<VfxMaterialPool>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    players: Query<&WorldPosition, With<Player>>,
    mut last_level: Local<u32>,
) {
    let level = stats.progression.level();
    if *state.get() == GameState::Menu || level <= 1 {
        *last_level = level;
        return;
    }
    if level <= *last_level {
        return;
    }
    *last_level = level;
    let (Some(m), Ok(player)) = (meshes, players.single()) else {
        return;
    };
    let pos = logical_to_world(player.0, 8.0);
    spawn_vfx(&mut commands, &mut pool, &mut materials, m.pillar.clone(), VfxSpec {
        pos: pos + Vec3::Y * 210.0, rot: Quat::IDENTITY,
        start: Vec3::new(56.0, 440.0, 56.0), end: Vec3::new(10.0, 520.0, 10.0),
        life: 0.65, spin: 2.5, rise: 45.0,
        color: Color::srgba(1.0, 0.9, 0.42, 0.85),
        emissive: LinearRgba::rgb(9.5, 7.2, 1.6),
    });
    spawn_vfx(&mut commands, &mut pool, &mut materials, m.ring.clone(), VfxSpec {
        pos, rot: Quat::IDENTITY,
        start: Vec3::new(28.0, 14.0, 28.0), end: Vec3::new(255.0, 4.0, 255.0),
        life: 0.52, spin: 3.5, rise: 0.0,
        color: Color::srgba(1.0, 0.88, 0.36, 0.95),
        emissive: LinearRgba::rgb(10.5, 7.8, 1.8),
    });
    spawn_flash(&mut commands, pos, Color::srgb(1.0, 0.88, 0.42), 2_400_000.0, 640.0, 0.55);
}

fn spawn_defeat_vfx(
    mut commands: Commands,
    state: Res<State<GameState>>,
    meshes: Option<Res<VfxMeshes>>,
    mut pool: ResMut<VfxMaterialPool>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut defeated: MessageReader<ActorDefeated>,
) {
    let Some(m) = meshes else {
        defeated.clear();
        return;
    };
    if *state.get() != GameState::Playing {
        defeated.clear();
        return;
    }
    for ev in defeated.read().take(6) {
        if ev.importance == 0 {
            continue;
        }
        let pos = logical_to_world(ev.position, 10.0);
        let boss = ev.importance >= 2;
        let radius = if boss { 230.0 } else { 115.0 };
        spawn_vfx(&mut commands, &mut pool, &mut materials, m.ring.clone(), VfxSpec {
            pos, rot: Quat::IDENTITY,
            start: Vec3::new(20.0, 10.0, 20.0), end: Vec3::new(radius, 3.0, radius),
            life: if boss { 0.58 } else { 0.36 }, spin: 4.0, rise: 0.0,
            color: Color::srgba(1.0, 0.45, 0.25, 0.9),
            emissive: if boss { LinearRgba::rgb(10.0, 2.4, 1.4) } else { LinearRgba::rgb(7.5, 3.0, 0.9) },
        });
        if boss {
            spawn_vfx(&mut commands, &mut pool, &mut materials, m.pillar.clone(), VfxSpec {
                pos: pos + Vec3::Y * 180.0, rot: Quat::IDENTITY,
                start: Vec3::new(62.0, 380.0, 62.0), end: Vec3::new(14.0, 460.0, 14.0),
                life: 0.70, spin: 3.0, rise: 35.0,
                color: Color::srgba(1.0, 0.35, 0.22, 0.85),
                emissive: LinearRgba::rgb(9.5, 2.0, 1.0),
            });
            spawn_flash(&mut commands, pos, Color::srgb(1.0, 0.35, 0.2), 2_600_000.0, 680.0, 0.6);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn spawn_magnet_vfx(
    mut commands: Commands,
    state: Res<State<GameState>>,
    surge: Res<MagnetSurge>,
    meshes: Option<Res<VfxMeshes>>,
    mut pool: ResMut<VfxMaterialPool>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    players: Query<&WorldPosition, With<Player>>,
    mut was_active: Local<bool>,
) {
    let active = *state.get() == GameState::Playing && surge.remaining > 0.0;
    if active && !*was_active && let (Some(m), Ok(player)) = (meshes, players.single()) {
        let pos = logical_to_world(player.0, 10.0);
        spawn_vfx(&mut commands, &mut pool, &mut materials, m.ring.clone(), VfxSpec {
            pos, rot: Quat::IDENTITY,
            start: Vec3::new(280.0, 8.0, 280.0), end: Vec3::new(24.0, 14.0, 24.0),
            life: 0.55, spin: -6.0, rise: 0.0,
            color: Color::srgba(0.45, 0.92, 1.0, 0.9),
            emissive: LinearRgba::rgb(2.2, 7.2, 10.5),
        });
        spawn_flash(&mut commands, pos, Color::srgb(0.4, 0.9, 1.0), 1_600_000.0, 520.0, 0.45);
    }
    *was_active = active;
}
