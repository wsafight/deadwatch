use super::logical_to_world;
use crate::game::{Boss, Health, WorldPosition};
use bevy::prelude::*;
use std::f32::consts::FRAC_PI_2;

pub(super) struct FeedbackPlugin;
impl Plugin for FeedbackPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(survivors_presentation::feedback::FeedbackPlugin)
            .add_systems(Startup, setup)
            .add_systems(
                PostUpdate,
                boss_feedback.after(bevy::transform::TransformSystems::Propagate),
            );
    }
}

#[derive(Component)]
struct BossBarRoot;
#[derive(Component)]
struct BossBarLabel;
#[derive(Component)]
struct BossBarFill;

fn setup(mut commands: Commands) {
    commands
        .spawn((
            BossBarRoot,
            GlobalZIndex(110),
            Node {
                position_type: PositionType::Absolute,
                top: px(124),
                width: percent(100),
                display: Display::None,
                justify_content: JustifyContent::Center,
                ..default()
            },
        ))
        .with_children(|outer| {
            outer
                .spawn((
                    Node {
                        width: px(460),
                        max_width: percent(86),
                        padding: UiRect::axes(px(14), px(8)),
                        display: Display::Flex,
                        flex_direction: FlexDirection::Column,
                        row_gap: px(6),
                        border: UiRect::all(px(1)),
                        border_radius: BorderRadius::all(px(10)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.06, 0.03, 0.035, 0.92)),
                    BorderColor::all(Color::srgba(0.95, 0.30, 0.24, 0.55)),
                ))
                .with_children(|panel| {
                    panel.spawn((
                        BossBarLabel,
                        Text::new(""),
                        TextFont {
                            font_size: FontSize::Px(15.0),
                            ..default()
                        },
                        TextColor(Color::srgb(1.0, 0.84, 0.78)),
                    ));
                    panel
                        .spawn((
                            Node {
                                width: percent(100),
                                height: px(10),
                                border_radius: BorderRadius::MAX,
                                ..default()
                            },
                            BackgroundColor(Color::srgb(0.12, 0.05, 0.06)),
                        ))
                        .with_children(|track| {
                            track.spawn((
                                BossBarFill,
                                Node {
                                    width: percent(100),
                                    height: percent(100),
                                    border_radius: BorderRadius::MAX,
                                    ..default()
                                },
                                BackgroundColor(Color::srgb(0.92, 0.22, 0.18)),
                            ));
                        });
                });
        });
}

fn boss_feedback(
    mut gizmos: Gizmos,
    bosses: Query<(&WorldPosition, &Boss, &Health)>,
    mut roots: Query<&mut Node, (With<BossBarRoot>, Without<BossBarFill>)>,
    mut fills: Query<(&mut Node, &mut BackgroundColor), With<BossBarFill>>,
    mut labels: Query<&mut Text, With<BossBarLabel>>,
) {
    let boss = bosses.iter().next();
    for mut root in &mut roots {
        root.display = if boss.is_some() {
            Display::Flex
        } else {
            Display::None
        };
    }
    let Some((position, boss, health)) = boss else {
        return;
    };
    let ratio = (health.current / health.max.max(1.0)).clamp(0.0, 1.0);
    let phase = if ratio <= 0.30 {
        3
    } else if ratio <= 0.60 {
        2
    } else {
        1
    };
    let charging = (3.0..4.0).contains(&boss.timer);
    for mut label in &mut labels {
        label.0 = if charging {
            format!(
                "OVERSEER  [P{phase}]  ! CHARGE !   {:.0} / {:.0}",
                health.current.ceil(),
                health.max.ceil()
            )
        } else {
            format!(
                "OVERSEER  [P{phase}]   {:.0} / {:.0}",
                health.current.ceil(),
                health.max.ceil()
            )
        };
    }
    for (mut fill, mut color) in &mut fills {
        fill.width = percent(ratio * 100.0);
        color.0 = if charging {
            Color::srgb(1.0, 0.56, 0.16)
        } else if phase == 3 {
            Color::srgb(1.0, 0.18, 0.32)
        } else {
            Color::srgb(0.92, 0.22, 0.18)
        };
    }
    if charging {
        let progress = (boss.timer - 3.0).clamp(0.0, 1.0);
        let start = logical_to_world(position.0, 2.5);
        let end = logical_to_world(position.0 + boss.direction * 368.0, 2.5);
        let side = Vec3::new(-boss.direction.y, 0.0, -boss.direction.x) * 48.0;
        let line_color = Color::srgb(1.0, 0.22 + progress * 0.55, 0.10);
        for offset in [-side, Vec3::ZERO, side] {
            gizmos.line(start + offset, end + offset, line_color);
        }
        // End-cap and advancing charge front bar for clear 2.5D spatial readability.
        gizmos.line(end - side, end + side, line_color);
        let front = start.lerp(end, progress);
        gizmos.line(front - side, front + side, Color::srgb(1.0, 0.88, 0.35));
        let ring_iso = Isometry3d::new(start, Quat::from_rotation_x(FRAC_PI_2));
        gizmos.circle(ring_iso, 46.0 + progress * 16.0, line_color);
    }
    // Phase 2 & 3 radial barrage telegraph ring right before burst release.
    let barrage_soon =
        (phase >= 2 && (4.45..4.8).contains(&boss.timer)) || (phase == 3 && (5.65..6.0).contains(&boss.timer));
    if barrage_soon {
        let start = logical_to_world(position.0, 3.0);
        let ring_iso = Isometry3d::new(start, Quat::from_rotation_x(FRAC_PI_2));
        let pulse = if boss.timer >= 5.65 {
            (boss.timer - 5.65) / 0.35
        } else {
            (boss.timer - 4.45) / 0.35
        }
        .clamp(0.0, 1.0);
        gizmos.circle(
            ring_iso,
            34.0 + pulse * 58.0,
            Color::srgb(1.0, 0.25 + pulse * 0.5, 0.55),
        );
    }
}
