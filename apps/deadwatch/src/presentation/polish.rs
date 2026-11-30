use crate::{
    app_state::GameState,
    game::{
        AltarKind, Boss, EnemySkillEvent, WorldAltar, WorldPosition,
        hero_arts::ArtVfxEvent,
        hero_powers::{HeroArchetype, HeroSkillTriggered},
    },
};
use bevy::prelude::*;
use std::f32::consts::FRAC_PI_2;
use survivors_gameplay::{ActorDefeated, HitFeedback};
use survivors_presentation::{
    PresentationClock, PresentationSet,
    camera_shake::{CameraShake, apply_camera_shake, remove_previous_shake},
    logical_to_world,
};

const MAX_HIT_FLASHES: usize = 32;
const HIT_FLASH_DURATION: f32 = 0.14;

pub(super) struct GamePolishPlugin;

impl Plugin for GamePolishPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CameraShake>().add_systems(
            PostUpdate,
            (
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

/// Signature (ring_color, lantern_tint) for each playable hero from `docs/art/art-bible.md`.
pub(super) fn hero_visual_palette(loadout: &str) -> (Color, Color) {
    match loadout {
        "runner" => (Color::srgb(0.30, 0.90, 1.00), Color::srgb(0.72, 0.95, 1.00)),
        "medic" => (Color::srgb(0.30, 1.00, 0.57), Color::srgb(0.79, 1.00, 0.88)),
        "breaker" => (Color::srgb(1.00, 0.45, 0.15), Color::srgb(1.00, 0.72, 0.50)),
        "warden" => (Color::srgb(1.00, 0.80, 0.30), Color::srgb(1.00, 0.90, 0.64)),
        "ghost" => (Color::srgb(0.76, 0.40, 1.00), Color::srgb(0.88, 0.70, 1.00)),
        "necromancer" => (Color::srgb(0.24, 1.00, 0.78), Color::srgb(0.58, 1.00, 0.88)),
        "artificer" => (Color::srgb(1.00, 0.72, 0.22), Color::srgb(1.00, 0.88, 0.56)),
        _ => (Color::srgb(0.16, 0.92, 0.64), Color::srgb(1.00, 0.86, 0.62)),
    }
}

#[allow(clippy::too_many_arguments)]
fn accumulate_shake(
    state: Res<State<GameState>>,
    clock: Res<PresentationClock>,
    mut shake: ResMut<CameraShake>,
    mut hits: MessageReader<HitFeedback>,
    mut defeats: MessageReader<ActorDefeated>,
    mut hero_skills: MessageReader<HeroSkillTriggered>,
    mut art_vfx: MessageReader<ArtVfxEvent>,
    mut enemy_skills: MessageReader<EnemySkillEvent>,
    bosses: Query<&Boss>,
    mut boss_telegraph_active: Local<bool>,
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
    for ev in art_vfx.read() {
        if active {
            let trauma = match ev {
                ArtVfxEvent::PhantomSlashStep { execute: true, .. } => 0.34,
                ArtVfxEvent::PhantomSlashStep { execute: false, .. }
                | ArtVfxEvent::SkyThunder { .. } => 0.16,
                _ => 0.0,
            };
            delta = delta.max(trauma);
        }
    }
    for ev in enemy_skills.read() {
        if active {
            let trauma = match ev {
                EnemySkillEvent::BossBarrage { .. } | EnemySkillEvent::BossChargeStart { .. } => {
                    0.34
                }
                EnemySkillEvent::ExploderDetonate { .. }
                | EnemySkillEvent::VolatileNova { .. } => 0.26,
                EnemySkillEvent::BruteSlam { .. } | EnemySkillEvent::BossSummon { .. } => 0.20,
                _ => 0.0,
            };
            delta = delta.max(trauma);
        }
    }
    let telegraphing = active
        && bosses
            .iter()
            .any(|boss| (3.0..4.0).contains(&boss.timer));
    if telegraphing && !*boss_telegraph_active {
        delta = delta.max(0.22);
    }
    *boss_telegraph_active = telegraphing;
    if !active {
        shake.reset();
        return;
    }
    shake.add_trauma(delta);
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
    fn runner_and_ghost_have_distinct_palettes() {
        assert_ne!(hero_visual_palette("runner"), hero_visual_palette("ghost"));
        assert_ne!(hero_visual_palette("breaker"), hero_visual_palette("warden"));
        assert_ne!(
            hero_visual_palette("necromancer"),
            hero_visual_palette("artificer")
        );
    }
}
