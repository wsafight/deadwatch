use crate::{
    app_state::GameState,
    game::{
        AltarKind, Boss, EnemyBolt, WorldAltar, WorldPosition,
        hero_powers::{HeroArchetype, HeroSkillTriggered},
    },
};
use bevy::{light::NotShadowCaster, prelude::*};
use std::f32::consts::FRAC_PI_2;
use survivors_gameplay::{ActorDefeated, HitFeedback};
use survivors_presentation::{
    PresentationClock, PresentationSet, WorldCamera, WorldVisual, logical_to_world, world_transform,
};

const MAX_SHAKE_OFFSET: f32 = 16.0;
const TRAUMA_DECAY: f32 = 2.6;
const MAX_HIT_FLASHES: usize = 32;
const HIT_FLASH_DURATION: f32 = 0.14;

pub(super) struct GamePolishPlugin;

impl Plugin for GamePolishPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CameraShake>()
            .add_systems(Startup, setup_polish_assets)
            .add_systems(
                PostUpdate,
                (
                    attach_enemy_bolt_visuals.in_set(PresentationSet::Proxies),
                    remove_previous_shake.before(PresentationSet::Camera),
                    (accumulate_shake, apply_camera_shake)
                        .chain()
                        .after(PresentationSet::Camera),
                    (draw_hit_flashes, draw_altar_beacons)
                        .after(bevy::transform::TransformSystems::Propagate),
                ),
            );
    }
}

#[derive(Resource)]
struct PolishVisualAssets {
    enemy_bolt_mesh: Handle<Mesh>,
    enemy_bolt_material: Handle<StandardMaterial>,
}

fn setup_polish_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(PolishVisualAssets {
        enemy_bolt_mesh: meshes.add(Sphere::new(7.5)),
        enemy_bolt_material: materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.24, 0.18),
            emissive: LinearRgba::rgb(12.0, 2.4, 0.9),
            perceptual_roughness: 0.2,
            ..default()
        }),
    });
}

fn attach_enemy_bolt_visuals(
    mut commands: Commands,
    assets: Option<Res<PolishVisualAssets>>,
    bolts: Query<(Entity, &WorldPosition), Added<EnemyBolt>>,
) {
    let Some(assets) = assets else {
        return;
    };
    for (entity, position) in &bolts {
        commands.entity(entity).insert((
            Mesh3d(assets.enemy_bolt_mesh.clone()),
            MeshMaterial3d(assets.enemy_bolt_material.clone()),
            world_transform(position.0, 14.0),
            WorldVisual::at_height(14.0),
            Visibility::Visible,
            NotShadowCaster,
        ));
    }
}

/// Signature (ring_color, lantern_tint) for each playable hero from `docs/art/art-bible.md`.
pub(super) fn hero_visual_palette(loadout: &str) -> (Color, Color) {
    match loadout {
        "runner" => (Color::srgb(0.30, 0.90, 1.00), Color::srgb(0.72, 0.95, 1.00)),
        "medic" => (Color::srgb(0.30, 1.00, 0.57), Color::srgb(0.79, 1.00, 0.88)),
        "breaker" => (Color::srgb(1.00, 0.45, 0.15), Color::srgb(1.00, 0.72, 0.50)),
        "warden" => (Color::srgb(1.00, 0.80, 0.30), Color::srgb(1.00, 0.90, 0.64)),
        "ghost" => (Color::srgb(0.76, 0.40, 1.00), Color::srgb(0.88, 0.70, 1.00)),
        _ => (Color::srgb(0.16, 0.92, 0.64), Color::srgb(1.00, 0.86, 0.62)),
    }
}

#[derive(Resource, Default)]
pub(super) struct CameraShake {
    trauma: f32,
    phase: f32,
    previous_offset: Vec3,
    boss_telegraph_active: bool,
}

impl CameraShake {
    pub(super) fn add_trauma(&mut self, amount: f32) {
        if amount.is_finite() && amount > 0.0 {
            self.trauma = (self.trauma + amount).clamp(0.0, 1.0);
        }
    }

    fn step_offset(&mut self, dt: f32) -> Vec3 {
        self.trauma = (self.trauma - TRAUMA_DECAY * dt).max(0.0);
        if self.trauma <= 0.001 {
            self.trauma = 0.0;
            return Vec3::ZERO;
        }
        self.phase += dt * 42.0;
        let magnitude = self.trauma * self.trauma * MAX_SHAKE_OFFSET;
        let x = (self.phase * 1.13).sin() * 0.65 + (self.phase * 2.41).cos() * 0.35;
        let z = (self.phase * 1.37).cos() * 0.65 + (self.phase * 2.19).sin() * 0.35;
        Vec3::new(x * magnitude, 0.0, z * magnitude)
    }
}

fn remove_previous_shake(
    mut shake: ResMut<CameraShake>,
    mut cameras: Query<&mut Transform, With<WorldCamera>>,
) {
    if shake.previous_offset == Vec3::ZERO {
        return;
    }
    for mut transform in &mut cameras {
        transform.translation -= shake.previous_offset;
    }
    shake.previous_offset = Vec3::ZERO;
}

fn accumulate_shake(
    state: Res<State<GameState>>,
    clock: Res<PresentationClock>,
    mut shake: ResMut<CameraShake>,
    mut hits: MessageReader<HitFeedback>,
    mut defeats: MessageReader<ActorDefeated>,
    mut hero_skills: MessageReader<HeroSkillTriggered>,
    bosses: Query<&Boss>,
) {
    let active = *state.get() == GameState::Playing && clock.running;
    let mut delta = 0.0_f32;
    for hit in hits.read() {
        if !active {
            continue;
        }
        if hit.player {
            delta = delta.max(0.55);
        } else if hit.critical {
            delta = delta.max(0.14);
        }
    }
    for defeat in defeats.read() {
        if active && defeat.importance > 0 {
            delta = delta.max(0.48);
        }
    }
    for trigger in hero_skills.read() {
        if active {
            let trauma = match trigger.hero {
                HeroArchetype::Breaker | HeroArchetype::Warden => 0.36,
                HeroArchetype::Survivor | HeroArchetype::Ghost => 0.28,
                _ => 0.22,
            };
            delta = delta.max(trauma);
        }
    }
    let telegraphing = active
        && bosses
            .iter()
            .any(|boss| (3.0..4.0).contains(&boss.timer));
    if telegraphing && !shake.boss_telegraph_active {
        delta = delta.max(0.22);
    }
    shake.boss_telegraph_active = telegraphing;
    if !active {
        shake.trauma = 0.0;
        return;
    }
    shake.add_trauma(delta);
}

fn apply_camera_shake(
    time: Res<Time>,
    clock: Res<PresentationClock>,
    mut shake: ResMut<CameraShake>,
    mut cameras: Query<&mut Transform, With<WorldCamera>>,
) {
    if !clock.running {
        shake.trauma = 0.0;
        return;
    }
    let offset = shake.step_offset(time.delta_secs());
    if offset == Vec3::ZERO {
        return;
    }
    for mut transform in &mut cameras {
        transform.translation += offset;
    }
    shake.previous_offset = offset;
}

struct HitFlash {
    position: Vec2,
    age: f32,
    player: bool,
    critical: bool,
}

fn draw_hit_flashes(
    mut gizmos: Gizmos,
    time: Res<Time>,
    state: Res<State<GameState>>,
    clock: Res<PresentationClock>,
    mut hits: MessageReader<HitFeedback>,
    mut flashes: Local<Vec<HitFlash>>,
) {
    if *state.get() == GameState::Menu {
        flashes.clear();
        hits.clear();
        return;
    }
    let dt = if clock.running {
        time.delta_secs()
    } else {
        0.0
    };
    for flash in flashes.iter_mut() {
        flash.age += dt;
    }
    flashes.retain(|flash| flash.age < HIT_FLASH_DURATION);
    for hit in hits.read() {
        if flashes.len() >= MAX_HIT_FLASHES || !hit.position.is_finite() {
            continue;
        }
        flashes.push(HitFlash {
            position: hit.position,
            age: 0.0,
            player: hit.player,
            critical: hit.critical,
        });
    }
    for flash in flashes.iter() {
        let t = (flash.age / HIT_FLASH_DURATION).clamp(0.0, 1.0);
        let alpha = 1.0 - t;
        let (base_radius, grow, color) = if flash.player {
            (22.0, 26.0, Color::srgba(1.0, 0.24, 0.20, alpha * 0.95))
        } else if flash.critical {
            (15.0, 22.0, Color::srgba(1.0, 0.88, 0.32, alpha * 0.92))
        } else {
            (11.0, 14.0, Color::srgba(0.95, 0.96, 1.0, alpha * 0.72))
        };
        let center = logical_to_world(flash.position, 6.0);
        let iso = Isometry3d::new(center, Quat::from_rotation_x(FRAC_PI_2));
        gizmos.circle(iso, base_radius + grow * t, color);
    }
}

fn draw_altar_beacons(
    mut gizmos: Gizmos,
    time: Res<Time>,
    state: Res<State<GameState>>,
    altars: Query<(&WorldPosition, &WorldAltar)>,
) {
    if *state.get() == GameState::Menu {
        return;
    }
    let pulse = (time.elapsed_secs() * 3.4).sin() * 0.5 + 0.5;
    for (position, altar) in &altars {
        let color = match altar.kind {
            AltarKind::Healing => Color::srgba(0.24, 0.96, 0.58, 0.55 + pulse * 0.35),
            AltarKind::Overdrive => Color::srgba(0.28, 0.86, 1.0, 0.55 + pulse * 0.35),
            AltarKind::Greed => Color::srgba(1.0, 0.82, 0.28, 0.55 + pulse * 0.35),
        };
        let center = logical_to_world(position.0, 2.5);
        let iso = Isometry3d::new(center, Quat::from_rotation_x(FRAC_PI_2));
        gizmos.circle(iso, 28.0 + pulse * 10.0, color);
        gizmos.circle(iso, 42.0, color.with_alpha(0.28));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trauma_clamps_and_decays_to_zero() {
        let mut shake = CameraShake::default();
        shake.add_trauma(2.5);
        assert_eq!(shake.trauma, 1.0);
        let offset = shake.step_offset(0.016);
        assert!(offset.length() > 0.0 && offset.length() <= MAX_SHAKE_OFFSET * 1.5);
        for _ in 0..40 {
            shake.step_offset(0.05);
        }
        assert_eq!(shake.trauma, 0.0);
        assert_eq!(shake.step_offset(0.016), Vec3::ZERO);
    }

    #[test]
    fn runner_and_ghost_have_distinct_palettes() {
        assert_ne!(hero_visual_palette("runner"), hero_visual_palette("ghost"));
        assert_ne!(hero_visual_palette("breaker"), hero_visual_palette("warden"));
    }
}
