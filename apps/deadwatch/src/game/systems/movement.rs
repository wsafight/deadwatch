use bevy::prelude::*;
use survivors_core::{SeparationBody, SeparationSettings, SeparationSolver, SeparationWork};

use super::super::{Collider, Enemy, GameplayConfig, Health, WorldPosition, identity::SimId};

#[derive(Resource, Default)]
pub struct CrowdWork(pub SeparationWork);

type EnemySnapshotQuery<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static WorldPosition,
        &'static Collider,
        &'static Health,
        &'static SimId,
    ),
    With<Enemy>,
>;

pub fn separate_enemies(
    config: Res<GameplayConfig>,
    mut queries: ParamSet<(EnemySnapshotQuery, Query<&mut WorldPosition, With<Enemy>>)>,
    mut solver: Local<SeparationSolver<Entity>>,
    mut work: ResMut<CrowdWork>,
) {
    let separation = &config.enemies;
    // Include this tick's movement and newly spawned actors in the broadphase.
    solver.solve(
        queries
            .p0()
            .iter()
            .filter(|(_, _, _, health, _)| health.current > 0.0)
            .map(|(entity, position, collider, _, id)| SeparationBody {
                key: id.0,
                value: entity,
                position: position.0,
                radius: collider.radius,
            }),
        SeparationSettings {
            cell_size: config.spatial_cell_size,
            padding: separation.separation_padding,
            strength: separation.separation_strength,
            maximum_step: separation.maximum_separation_step,
        },
    );
    work.0 = solver.work();
    let mut positions = queries.p1();
    for (entity, correction) in solver.corrections() {
        if let Ok(mut position) = positions.get_mut(entity) {
            position.0 += correction;
        }
    }
}
