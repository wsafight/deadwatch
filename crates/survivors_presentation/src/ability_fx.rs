use crate::{PresentationClock, logical_to_world};
use bevy::prelude::*;
use survivors_core::WorldPosition;
use survivors_gameplay::abilities::{AbilityHealing, AbilityPulse, AbilityStats};

/// Bounded, shared gizmo geometry. No per-hit mesh/material allocation.
pub struct AbilityFxPlugin;
impl Plugin for AbilityFxPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PresentationClock>()
            .add_message::<AbilityPulse>()
            .add_message::<AbilityHealing>()
            .add_systems(PostUpdate, draw);
    }
}
struct Pulse {
    actor: Entity,
    position: Vec2,
    radius: f32,
    age: f32,
}
#[derive(Default)]
struct Effects {
    pulses: Vec<Pulse>,
    healing: Vec<(Entity, f32)>,
}

#[allow(clippy::too_many_arguments)]
fn draw(
    mut gizmos: Gizmos,
    time: Res<Time>,
    clock: Res<PresentationClock>,
    mut pulses: MessageReader<AbilityPulse>,
    mut healing: MessageReader<AbilityHealing>,
    actors: Query<(&WorldPosition, &AbilityStats)>,
    mut effects: Local<Effects>,
) {
    let dt = if clock.running {
        time.delta_secs()
    } else {
        0.0
    };
    for pulse in &mut effects.pulses {
        pulse.age += dt;
    }
    effects
        .pulses
        .retain(|p| p.age < 0.45 && actors.contains(p.actor));
    for (_, age) in &mut effects.healing {
        *age += dt;
    }
    effects
        .healing
        .retain(|(actor, age)| *age < 0.3 && actors.contains(*actor));
    for pulse in pulses.read() {
        if effects.pulses.len() < 32 {
            effects.pulses.push(Pulse {
                actor: pulse.actor,
                position: pulse.position,
                radius: pulse.radius,
                age: 0.0,
            });
        }
    }
    for heal in healing.read() {
        if let Some((_, age)) = effects
            .healing
            .iter_mut()
            .find(|(actor, _)| *actor == heal.actor)
        {
            *age = 0.0;
        } else if effects.healing.len() < 32 {
            effects.healing.push((heal.actor, 0.0));
        }
    }
    let rotation = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
    for pulse in &effects.pulses {
        let ratio = pulse.age / 0.45;
        gizmos
            .circle(
                Isometry3d::new(logical_to_world(pulse.position, 3.0), rotation),
                pulse.radius * (0.15 + 0.85 * ratio),
                Color::srgba(0.25, 0.85, 1.0, 1.0 - ratio),
            )
            .resolution(48);
    }
    for (actor, age) in &effects.healing {
        let Ok((position, _)) = actors.get(*actor) else {
            continue;
        };
        gizmos
            .circle(
                Isometry3d::new(logical_to_world(position.0, 3.5), rotation),
                23.0,
                Color::srgba(0.2, 1.0, 0.45, 0.7 * (1.0 - age / 0.3)),
            )
            .resolution(24);
    }
}
