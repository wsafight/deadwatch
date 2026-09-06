use crate::{PresentationClock, WorldCamera, logical_to_world};
use bevy::prelude::*;
use survivors_gameplay::{HitFeedback, RunEntity};
mod settings;
pub use settings::FeedbackSettings;

pub struct FeedbackPlugin;
impl Plugin for FeedbackPlugin {
    fn build(&self, app: &mut App) {
        crate::schedule::register(app);
        app.init_resource::<PresentationClock>()
            .init_resource::<FeedbackSettings>()
            .add_message::<HitFeedback>()
            .add_systems(
                PostUpdate,
                (spawn_feedback, update_feedback)
                    .chain()
                    .in_set(crate::PresentationSet::Feedback),
            );
    }
}
#[derive(Component)]
struct DamageNumber {
    position: Vec2,
    age: f32,
    duration: f32,
    height: f32,
    rise_speed: f32,
    alpha: f32,
}
fn spawn_feedback(
    mut commands: Commands,
    mut events: MessageReader<HitFeedback>,
    active: Query<(), With<DamageNumber>>,
    settings: Res<FeedbackSettings>,
) {
    if settings.validate().is_err() {
        events.clear();
        return;
    }
    let budget = settings
        .max_active
        .saturating_sub(active.iter().len())
        .min(settings.max_per_frame);
    for (index, hit) in events.read().enumerate() {
        if index >= budget
            || !hit.amount.is_finite()
            || hit.amount <= 0.0
            || !hit.position.is_finite()
        {
            continue;
        }
        let color = if hit.player {
            settings.colors[1]
        } else if hit.critical {
            settings.colors[2]
        } else {
            settings.colors[0]
        };
        commands.spawn((
            RunEntity,
            DamageNumber {
                position: hit.position,
                age: 0.0,
                duration: settings.duration,
                height: settings.height,
                rise_speed: settings.rise_speed,
                alpha: color.alpha(),
            },
            Text::new(format!(
                "{:.0}{}",
                hit.amount,
                if hit.critical { "!" } else { "" }
            )),
            TextFont {
                font: settings.font.clone(),
                font_size: FontSize::Px(if hit.critical {
                    settings.critical_font_size
                } else {
                    settings.font_size
                }),
                ..default()
            },
            TextColor(color),
            GlobalZIndex(settings.z_index),
            Node {
                position_type: PositionType::Absolute,
                ..default()
            },
        ));
    }
}
fn update_feedback(
    mut commands: Commands,
    time: Res<Time>,
    clock: Res<PresentationClock>,
    cameras: Query<(&Camera, &GlobalTransform), With<WorldCamera>>,
    mut numbers: Query<(Entity, &mut DamageNumber, &mut Node, &mut TextColor)>,
) {
    let camera = cameras.single().ok();
    for (entity, mut number, mut node, mut color) in &mut numbers {
        if clock.running {
            number.age += time.delta_secs();
        }
        if number.age >= number.duration {
            commands.entity(entity).despawn();
            continue;
        }
        let Some((camera, transform)) = camera else {
            node.display = Display::None;
            continue;
        };
        if let Ok(screen) = camera.world_to_viewport(
            transform,
            logical_to_world(
                number.position,
                number.height + number.age * number.rise_speed,
            ),
        ) {
            node.display = Display::Flex;
            node.left = px(screen.x - 10.0);
            node.top = px(screen.y);
            color
                .0
                .set_alpha(number.alpha * (1.0 - number.age / number.duration));
        } else {
            node.display = Display::None;
        }
    }
}
