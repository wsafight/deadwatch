use crate::WorldPosition;
use bevy::prelude::*;

/// Hosts opt into these ordered stages and gate them with their own playing state.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SimulationStage {
    Prepare,
    Move,
    Index,
    Attack,
    Resolve,
    Cleanup,
}

#[derive(Component, Debug, Clone, Copy)]
pub struct PreviousPosition(pub Vec2);

/// Teleports without leaving a swept-collision or interpolation segment across the map.
pub fn teleport_position(
    position: &mut WorldPosition,
    previous: &mut PreviousPosition,
    destination: Vec2,
) -> bool {
    if !destination.is_finite() {
        return false;
    }
    position.0 = destination;
    previous.0 = destination;
    true
}

pub fn snapshot_positions(
    mut commands: Commands,
    mut positions: Query<(Entity, &WorldPosition, Option<&mut PreviousPosition>)>,
) {
    for (entity, position, previous) in &mut positions {
        if let Some(mut previous) = previous {
            previous.0 = position.0;
        } else {
            commands.entity(entity).insert(PreviousPosition(position.0));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn teleport_resets_history_and_rejects_nonfinite_destinations() {
        let mut position = WorldPosition::default();
        let mut previous = PreviousPosition(Vec2::ZERO);
        assert!(teleport_position(
            &mut position,
            &mut previous,
            Vec2::splat(100.0)
        ));
        assert_eq!(position.0, previous.0);
        assert!(!teleport_position(
            &mut position,
            &mut previous,
            Vec2::splat(f32::NAN)
        ));
        assert_eq!(position.0, Vec2::splat(100.0));
    }
}
