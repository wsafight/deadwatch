use bevy::prelude::*;

use crate::{Velocity, WorldPosition};

pub fn integrate_velocity(
    time: Res<Time<Fixed>>,
    mut entities: Query<(&Velocity, &mut WorldPosition)>,
) {
    for (velocity, mut position) in &mut entities {
        position.0 += velocity.0 * time.delta_secs();
    }
}
