use bevy::prelude::*;
use survivors_gameplay::{
    abilities::AbilityHealing,
    pickups::HealingCollected,
};
use survivors_presentation::{WorldCamera, logical_to_world};

use crate::{
    app_state::GameState,
    game::{
        DamageApplied, DamageSource, Player, RunStats, WorldPosition,
        profile::{Language, Profile},
    },
};

const MAX_FLOATING_NUMBERS: usize = 42;

pub(super) struct CombatTextPlugin;

impl Plugin for CombatTextPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                spawn_damage_numbers,
                spawn_heal_numbers,
                animate_floating_numbers,
            )
                .run_if(not(in_state(GameState::Paused))),
        );
    }
}

#[derive(Component)]
struct FloatingNumber {
    world_pos: Vec3,
    age: f32,
    lifetime: f32,
    drift: Vec2,
    base_color: Color,
}

#[allow(clippy::too_many_arguments)]
fn spawn_damage_numbers(
    mut commands: Commands,
    state: Res<State<GameState>>,
    profile: Res<Profile>,
    stats: Res<RunStats>,
    mut applied: MessageReader<DamageApplied>,
    positions: Query<&WorldPosition>,
    players: Query<(), With<Player>>,
    existing: Query<(), With<FloatingNumber>>,
    cameras: Query<(&Camera, &GlobalTransform), With<WorldCamera>>,
    mut scatter: Local<u32>,
) {
    if *state.get() != GameState::Playing {
        applied.clear();
        return;
    }
    let Ok((camera, cam_transform)) = cameras.single() else {
        applied.clear();
        return;
    };
    let mut active = existing.iter().count();
    let lang = profile.data().language;
    let high_combo = stats.combo >= 30;

    for hit in applied.read() {
        if active >= MAX_FLOATING_NUMBERS || hit.amount < 1.0 {
            continue;
        }
        let Ok(pos) = positions.get(hit.target) else {
            continue;
        };
        let is_player = players.contains(hit.target);
        let world_pos = logical_to_world(pos.0, if is_player { 44.0 } else { 32.0 });
        let Ok(screen) = camera.world_to_viewport(cam_transform, world_pos) else {
            continue;
        };
        *scatter = scatter.wrapping_add(1);
        let spread_x = ((*scatter % 7) as f32 - 3.0) * 9.0;

        let (label, color, size, life) = if is_player {
            (
                format!("-{}", hit.amount.round() as i32),
                Color::srgb(1.0, 0.28, 0.26),
                18.0,
                0.72,
            )
        } else if hit.amount >= 900.0 {
            (
                if lang == Language::Chinese {
                    "处决!".into()
                } else {
                    "EXEC!".into()
                },
                Color::srgb(0.95, 0.45, 1.0),
                24.0,
                0.85,
            )
        } else if matches!(hit.source, DamageSource::Ability) || hit.amount >= 42.0 || high_combo {
            (
                format!("{}!", hit.amount.round() as i32),
                Color::srgb(1.0, 0.80, 0.28),
                20.0,
                0.72,
            )
        } else {
            (
                format!("{}", hit.amount.round() as i32),
                Color::srgb(0.96, 0.93, 0.86),
                15.0,
                0.56,
            )
        };

        commands.spawn((
            FloatingNumber {
                world_pos,
                age: 0.0,
                lifetime: life,
                drift: Vec2::new(spread_x, -46.0),
                base_color: color,
            },
            Text::new(label),
            TextFont::from_font_size(size),
            TextColor(color),
            Node {
                position_type: PositionType::Absolute,
                left: px(screen.x - 18.0),
                top: px(screen.y - 12.0),
                ..default()
            },
            GlobalZIndex(95),
        ));
        active += 1;
    }
}

#[allow(clippy::too_many_arguments)]
fn spawn_heal_numbers(
    mut commands: Commands,
    state: Res<State<GameState>>,
    mut ability_heals: MessageReader<AbilityHealing>,
    mut pickup_heals: MessageReader<HealingCollected>,
    players: Query<&WorldPosition, With<Player>>,
    existing: Query<(), With<FloatingNumber>>,
    cameras: Query<(&Camera, &GlobalTransform), With<WorldCamera>>,
) {
    if *state.get() != GameState::Playing {
        ability_heals.clear();
        pickup_heals.clear();
        return;
    }
    let (Ok(player_pos), Ok((camera, cam_transform))) = (players.single(), cameras.single()) else {
        ability_heals.clear();
        pickup_heals.clear();
        return;
    };
    let mut total = 0.0_f32;
    for h in ability_heals.read() {
        if h.amount.is_finite() && h.amount > 0.0 {
            total += h.amount;
        }
    }
    for h in pickup_heals.read() {
        if h.amount.is_finite() && h.amount > 0.0 {
            total += h.amount;
        }
    }
    if total < 1.0 || existing.iter().count() >= MAX_FLOATING_NUMBERS {
        return;
    }
    let world_pos = logical_to_world(player_pos.0, 50.0);
    let Ok(screen) = camera.world_to_viewport(cam_transform, world_pos) else {
        return;
    };
    let color = Color::srgb(0.32, 0.98, 0.56);
    commands.spawn((
        FloatingNumber {
            world_pos,
            age: 0.0,
            lifetime: 0.80,
            drift: Vec2::new(0.0, -52.0),
            base_color: color,
        },
        Text::new(format!("+{}", total.round() as i32)),
        TextFont::from_font_size(17.0),
        TextColor(color),
        Node {
            position_type: PositionType::Absolute,
            left: px(screen.x - 16.0),
            top: px(screen.y - 16.0),
            ..default()
        },
        GlobalZIndex(96),
    ));
}

fn animate_floating_numbers(
    mut commands: Commands,
    time: Res<Time>,
    state: Res<State<GameState>>,
    cameras: Query<(&Camera, &GlobalTransform), With<WorldCamera>>,
    mut query: Query<(Entity, &mut FloatingNumber, &mut Node, &mut TextColor)>,
) {
    let dt = time.delta_secs();
    let playing = *state.get() == GameState::Playing;
    let cam = cameras.single().ok();
    for (entity, mut num, mut node, mut color) in &mut query {
        num.age += dt;
        if !playing || num.age >= num.lifetime {
            commands.entity(entity).despawn();
            continue;
        }
        let t = (num.age / num.lifetime).clamp(0.0, 1.0);
        let ease = 1.0 - (1.0 - t) * (1.0 - t);
        if let Some((camera, cam_transform)) = cam
            && let Ok(screen) = camera.world_to_viewport(cam_transform, num.world_pos)
        {
            node.left = px(screen.x - 18.0 + num.drift.x * ease);
            node.top = px(screen.y - 12.0 + num.drift.y * ease);
        }
        let alpha = (1.0 - t * t).clamp(0.0, 1.0);
        color.0 = num.base_color.with_alpha(alpha);
    }
}
