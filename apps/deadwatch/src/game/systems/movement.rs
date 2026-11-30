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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::EnemyKind;

    fn movement_app() -> App {
        let mut app = App::new();
        app.init_resource::<GameplayConfig>()
            .init_resource::<CrowdWork>()
            .add_systems(Update, separate_enemies);
        app
    }

    fn enemy_at(app: &mut App, position: Vec2, health: f32) -> Entity {
        app.world_mut()
            .spawn((
                Enemy {
                    speed: 1.0,
                    contact_damage: 1.0,
                    experience: 1,
                    kind: EnemyKind::Walker,
                },
                Health::new(health),
                Collider { radius: 16.0 },
                WorldPosition(position),
                SimId(0),
            ))
            .id()
    }

    #[test]
    fn overlapping_enemies_are_pushed_apart() {
        let mut app = movement_app();
        let a = enemy_at(&mut app, Vec2::new(0.0, 0.0), 10.0);
        let b = enemy_at(&mut app, Vec2::new(4.0, 0.0), 10.0);
        let before = app.world().get::<WorldPosition>(a).unwrap().0
            .distance(app.world().get::<WorldPosition>(b).unwrap().0);
        app.update();
        let after = app.world().get::<WorldPosition>(a).unwrap().0
            .distance(app.world().get::<WorldPosition>(b).unwrap().0);
        assert!(
            after > before,
            "overlapping enemies separate: {before} -> {after}"
        );
    }

    #[test]
    fn distant_enemies_are_left_alone() {
        let mut app = movement_app();
        let a = enemy_at(&mut app, Vec2::new(0.0, 0.0), 10.0);
        let b = enemy_at(&mut app, Vec2::new(500.0, 0.0), 10.0);
        app.update();
        assert_eq!(app.world().get::<WorldPosition>(a).unwrap().0, Vec2::ZERO);
        assert_eq!(
            app.world().get::<WorldPosition>(b).unwrap().0,
            Vec2::new(500.0, 0.0)
        );
    }

    #[test]
    fn dead_enemies_do_not_block_the_living() {
        let mut app = movement_app();
        let living = enemy_at(&mut app, Vec2::new(0.0, 0.0), 10.0);
        enemy_at(&mut app, Vec2::new(4.0, 0.0), 0.0);
        app.update();
        assert_eq!(
            app.world().get::<WorldPosition>(living).unwrap().0,
            Vec2::ZERO,
            "corpses exert no separation pressure"
        );
    }
}
