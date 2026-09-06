use super::logical_to_world;
use crate::game::{Boss, Health, WorldPosition};
use bevy::prelude::*;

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
struct BossBar;
fn setup(mut commands: Commands) {
    commands.spawn((
        BossBar,
        Text::new(""),
        TextFont {
            font_size: FontSize::Px(18.0),
            ..default()
        },
        TextColor(Color::srgb(1.0, 0.38, 0.28)),
        GlobalZIndex(110),
        Node {
            position_type: PositionType::Absolute,
            top: px(138),
            width: percent(100),
            justify_content: JustifyContent::Center,
            ..default()
        },
    ));
}
fn boss_feedback(
    mut gizmos: Gizmos,
    bosses: Query<(&WorldPosition, &Boss, &Health)>,
    mut labels: Query<&mut Text, With<BossBar>>,
) {
    let boss = bosses.iter().next();
    for mut label in &mut labels {
        label.0 = boss.map_or_else(String::new, |(_, _, health)| {
            format!("OVERSEER   {:.0} / {:.0}", health.current, health.max)
        });
    }
    if let Some((position, boss, _)) = boss
        && (3.0..4.0).contains(&boss.timer)
    {
        let start = logical_to_world(position.0, 2.0);
        let end = logical_to_world(position.0 + boss.direction * 368.0, 2.0);
        let side = Vec3::new(-boss.direction.y, 0.0, -boss.direction.x) * 48.0;
        for offset in [-side, Vec3::ZERO, side] {
            gizmos.line(start + offset, end + offset, Color::srgb(1.0, 0.22, 0.1));
        }
    }
}
