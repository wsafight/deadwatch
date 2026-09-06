use bevy::diagnostic::{
    DiagnosticsStore, EntityCountDiagnosticsPlugin, FrameTimeDiagnosticsPlugin,
};
use bevy::prelude::*;

use crate::game::{
    Enemy, EnemySpatialIndex, ExperienceGem, HealingPickup, InactiveEnemy, InactiveExperienceGem,
    InactiveHealingPickup, InactiveProjectile, Projectile,
};

#[derive(Resource)]
pub(super) struct PerformanceOverlayState {
    visible: bool,
    refresh: Timer,
}

impl Default for PerformanceOverlayState {
    fn default() -> Self {
        Self {
            visible: false,
            refresh: Timer::from_seconds(0.25, TimerMode::Repeating),
        }
    }
}

#[derive(Component)]
pub(super) struct PerformanceOverlay;

#[derive(Component)]
pub(super) struct PerformanceText;

pub(super) fn setup_performance_overlay(mut commands: Commands) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: px(112),
                right: px(18),
                width: px(250),
                padding: UiRect::all(px(12)),
                display: Display::None,
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(5)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.02, 0.025, 0.027, 0.90)),
            BorderColor::all(Color::srgba(0.62, 0.74, 0.72, 0.24)),
            GlobalZIndex(160),
            PerformanceOverlay,
        ))
        .with_child((
            Text::new("FPS --\nFRAME -- ms\nENTITIES --\nENEMY --  SHOTS --\nGEMS --  HEALS --\nPOOLED --\nGRID -- CELLS / -- INDEXED"),
            TextFont {
                font_size: FontSize::Px(12.0),
                ..default()
            },
            TextColor(Color::srgb(0.72, 0.84, 0.81)),
            PerformanceText,
        ));
}

pub(super) fn toggle_performance_overlay(
    keys: Res<ButtonInput<KeyCode>>,
    mut state: ResMut<PerformanceOverlayState>,
    mut overlays: Query<&mut Node, With<PerformanceOverlay>>,
) {
    if !keys.just_pressed(KeyCode::F3) {
        return;
    }

    state.visible = !state.visible;
    for mut node in &mut overlays {
        node.display = if state.visible {
            Display::Flex
        } else {
            Display::None
        };
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn update_performance_overlay(
    report: Res<crate::diagnostics::PerformanceReport>,
    time: Res<Time>,
    diagnostics: Res<DiagnosticsStore>,
    spatial_index: Res<EnemySpatialIndex>,
    mut state: ResMut<PerformanceOverlayState>,
    enemies: Query<(), With<Enemy>>,
    projectiles: Query<(), With<Projectile>>,
    gems: Query<(), With<ExperienceGem>>,
    healing: Query<(), With<HealingPickup>>,
    pooled_enemies: Query<(), With<InactiveEnemy>>,
    pooled_projectiles: Query<(), With<InactiveProjectile>>,
    pooled_gems: Query<(), With<InactiveExperienceGem>>,
    pooled_healing: Query<(), With<InactiveHealingPickup>>,
    mut texts: Query<&mut Text, With<PerformanceText>>,
    mut scratch: Local<Vec<f64>>,
    particles: Res<survivors_presentation::particles::ParticleStats>,
) {
    if !state.visible || !state.refresh.tick(time.delta()).just_finished() {
        return;
    }

    let fps = diagnostic_value(&diagnostics, &FrameTimeDiagnosticsPlugin::FPS);
    let frame_time = diagnostic_value(&diagnostics, &FrameTimeDiagnosticsPlugin::FRAME_TIME);
    let entity_count = diagnostic_value(&diagnostics, &EntityCountDiagnosticsPlugin::ENTITY_COUNT);

    for mut text in &mut texts {
        text.0 = format!(
            "FPS {fps:>5.1}\nFRAME {frame_time:>5.2} ms\nENTITIES {entity_count:>5.0}\nENEMY {:>3}  SHOTS {:>3}\nGEMS {:>3}  HEALS {:>3}\nPOOL E{:>3} / S{:>3}\nPOOL G{:>3} / H{:>3}\nGRID {:>3} CELLS / {:>3} INDEXED",
            enemies.iter().count(),
            projectiles.iter().count(),
            gems.iter().count(),
            healing.iter().count(),
            pooled_enemies.iter().count(),
            pooled_projectiles.iter().count(),
            pooled_gems.iter().count(),
            pooled_healing.iter().count(),
            spatial_index.occupied_cells(),
            spatial_index.indexed_entities(),
        );
        let frames = report.frames.summary_with_scratch(&mut scratch);
        text.0.push_str(&format!(
            "\nPARTICLES {}  PEAK {}\nFX SKIPPED {} bursts",
            particles.active, particles.peak, particles.dropped_bursts
        ));
        let simulation = report.simulation.summary_with_scratch(&mut scratch);
        text.0.push_str(&format!(
            "\nP95 {:.2}  P99 {:.2} ms\nSIM P95 {:.2} ms",
            frames.p95, frames.p99, simulation.p95
        ));
    }
}

fn diagnostic_value(
    diagnostics: &DiagnosticsStore,
    path: &bevy::diagnostic::DiagnosticPath,
) -> f64 {
    diagnostics
        .get(path)
        .and_then(|diagnostic| diagnostic.smoothed().or_else(|| diagnostic.value()))
        .unwrap_or(0.0)
}
