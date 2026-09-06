use bevy::prelude::*;
use survivors_core::PreviousPosition;

use super::super::{Enemy, EnemySpatialIndex, GameplayConfig, WorldPosition};

#[allow(clippy::type_complexity)]
pub fn rebuild_enemy_spatial_index(
    config: Res<GameplayConfig>,
    mut index: ResMut<EnemySpatialIndex>,
    enemies: Query<
        (
            Entity,
            &WorldPosition,
            Option<&PreviousPosition>,
            Option<&super::super::identity::SimId>,
        ),
        With<Enemy>,
    >,
    mut ordered: Local<Vec<(u64, Entity, Vec2)>>,
) {
    ordered.clear();
    let mut max_travel_squared = 0.0_f32;
    ordered.extend(enemies.iter().map(|(entity, position, previous, id)| {
        max_travel_squared =
            max_travel_squared.max(previous.map_or(0.0, |p| p.0.distance_squared(position.0)));
        (id.map_or(entity.to_bits(), |id| id.0), entity, position.0)
    }));
    ordered.sort_unstable_by_key(|(id, entity, _)| (*id, *entity));
    index.rebuild(
        config.spatial_cell_size,
        ordered
            .iter()
            .map(|(_, entity, position)| (*entity, *position)),
    );
    index.max_travel = max_travel_squared.sqrt();
}
