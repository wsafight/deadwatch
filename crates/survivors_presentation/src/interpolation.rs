use crate::{PresentationClock, WorldCamera, WorldVisual, facing_rotation, logical_to_world};
use bevy::prelude::*;
use survivors_core::{Facing, PreviousPosition, ValidationError, WorldPosition, validate_range};

/// Opt-in position interpolation with one fixed step of display latency.
#[derive(Component)]
pub struct InterpolatedVisual {
    max_distance: f32,
}
impl InterpolatedVisual {
    pub fn new(max_distance: f32) -> Result<Self, ValidationError> {
        validate_range(
            "interpolation.max_distance",
            max_distance,
            f32::MIN_POSITIVE..=f32::MAX.sqrt(),
        )?;
        Ok(Self { max_distance })
    }
}
impl Default for InterpolatedVisual {
    fn default() -> Self {
        Self {
            max_distance: 128.0,
        }
    }
}

fn sample(previous: Option<Vec2>, current: Vec2, alpha: f32, maximum: f32, snap: bool) -> Vec2 {
    let Some(previous) = previous else {
        return current;
    };
    let distance = previous.distance_squared(current);
    if snap || !distance.is_finite() || distance > maximum * maximum {
        return current;
    }
    previous.lerp(current, alpha.clamp(0.0, 1.0))
}
#[allow(clippy::type_complexity)]
pub fn interpolate_world_transforms(
    time: Res<Time<Fixed>>,
    clock: Res<PresentationClock>,
    mut actors: Query<
        (
            Ref<WorldPosition>,
            &WorldVisual,
            Option<&Facing>,
            Option<&PreviousPosition>,
            Ref<InterpolatedVisual>,
            &mut Transform,
        ),
        Without<WorldCamera>,
    >,
) {
    for (position, visual, facing, previous, policy, mut transform) in &mut actors {
        if !position.0.is_finite() {
            continue;
        }
        let rendered = sample(
            previous.map(|p| p.0),
            position.0,
            time.overstep_fraction(),
            policy.max_distance,
            !clock.running || position.is_added() || policy.is_added(),
        );
        let rotation = facing
            .filter(|f| f.0 != Vec2::ZERO)
            .map_or(transform.rotation, |f| {
                facing_rotation(f.0) * visual.rotation_offset
            });
        let next = Transform {
            translation: logical_to_world(rendered, visual.center_height),
            rotation,
            ..*transform
        };
        transform.set_if_neq(next);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn interpolation_snaps_on_pause_reactivation_and_large_jumps() {
        let old = Some(Vec2::ZERO);
        let now = Vec2::X * 10.0;
        assert_eq!(sample(old, now, 0.5, 100.0, false), Vec2::X * 5.0);
        assert_eq!(sample(old, now, 0.5, 100.0, true), now);
        assert_eq!(sample(old, now, 0.5, 1.0, false), now);
        assert_eq!(sample(None, now, 0.5, 100.0, false), now);
        assert!(InterpolatedVisual::new(f32::NAN).is_err());
    }
}
