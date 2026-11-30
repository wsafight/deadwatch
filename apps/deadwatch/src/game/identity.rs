use super::{Enemy, ExperienceGem, Health, Player, Projectile, Velocity, WorldPosition};
use bevy::prelude::*;

pub use survivors_gameplay::{RunIds, SimId};

#[allow(clippy::type_complexity)]
pub fn assign_ids(
    mut commands: Commands,
    mut ids: ResMut<RunIds>,
    actors: Query<
        (
            Entity,
            &WorldPosition,
            Option<&Velocity>,
            Option<&Health>,
            Option<&Player>,
            Option<&Enemy>,
            Option<&Projectile>,
            Option<&ExperienceGem>,
        ),
        Without<SimId>,
    >,
) {
    let mut pending: Vec<_> = actors
        .iter()
        .map(|(entity, p, v, h, player, enemy, projectile, gem)| {
            let kind = if player.is_some() {
                0
            } else if enemy.is_some() {
                1
            } else if projectile.is_some() {
                2
            } else if gem.is_some() {
                3
            } else {
                4
            };
            (
                entity,
                kind,
                [
                    p.0.x,
                    p.0.y,
                    v.map_or(0.0, |v| v.0.x),
                    v.map_or(0.0, |v| v.0.y),
                    h.map_or(0.0, |h| h.max),
                ],
            )
        })
        .collect();
    pending.sort_by(|a, b| {
        a.1.cmp(&b.1).then_with(|| {
            a.2.iter()
                .zip(b.2)
                .map(|(a, b)| a.total_cmp(&b))
                .find(|c| !c.is_eq())
                .unwrap_or(std::cmp::Ordering::Equal)
        })
    });
    for (entity, _, _) in pending {
        commands
            .entity(entity)
            .insert(ids.allocate().expect("bounded run entity count"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{ExperienceGem, Health, Velocity};

    fn enemy() -> crate::game::Enemy {
        crate::game::Enemy {
            speed: 1.0,
            contact_damage: 1.0,
            experience: 1,
            kind: crate::game::EnemyKind::Walker,
        }
    }

    fn id_app() -> App {
        let mut app = App::new();
        app.init_resource::<RunIds>().add_systems(Update, assign_ids);
        app
    }

    #[test]
    fn assigns_unique_monotonic_ids_to_new_entities() {
        let mut app = id_app();
        let mut entities = Vec::new();
        for idx in 0..4 {
            entities.push(
                app.world_mut()
                    .spawn((
                        crate::game::Enemy {
                            speed: 1.0,
                            contact_damage: 1.0,
                            experience: 1,
                            kind: crate::game::EnemyKind::Walker,
                        },
                        WorldPosition(Vec2::new(idx as f32 * 10.0, 0.0)),
                    ))
                    .id(),
            );
        }
        app.update();
        let mut ids: Vec<u64> = entities
            .iter()
            .map(|&e| app.world().get::<SimId>(e).expect("id assigned").0)
            .collect();
        let unique: std::collections::HashSet<_> = ids.iter().copied().collect();
        assert_eq!(unique.len(), 4, "every actor gets a distinct id");
        ids.sort_unstable();
        assert_eq!(ids, vec![1, 2, 3, 4], "allocation starts at one, no gaps");
    }

    #[test]
    fn entities_with_existing_ids_are_not_reassigned() {
        let mut app = id_app();
        let tagged = app
            .world_mut()
            .spawn((enemy(), WorldPosition(Vec2::ZERO), SimId(99)))
            .id();
        let untagged = app
            .world_mut()
            .spawn((enemy(), WorldPosition(Vec2::new(10.0, 0.0))))
            .id();
        app.update();
        assert_eq!(app.world().get::<SimId>(tagged).unwrap().0, 99);
        assert_eq!(app.world().get::<SimId>(untagged).unwrap().0, 1);
    }

    #[test]
    fn ordering_is_deterministic_regardless_of_spawn_order() {
        let build_ids = |reverse: bool| -> Vec<u64> {
            let mut app = id_app();
            let mut positions = vec![
                Vec2::new(30.0, 0.0),
                Vec2::new(10.0, 0.0),
                Vec2::new(20.0, 0.0),
            ];
            if reverse {
                positions.reverse();
            }
            let mut by_position = Vec::new();
            for pos in positions {
                let e = app
                    .world_mut()
                    .spawn((enemy(), WorldPosition(pos)))
                    .id();
                by_position.push((pos, e));
            }
            app.update();
            by_position.sort_by(|a, b| a.0.x.total_cmp(&b.0.x));
            by_position
                .iter()
                .map(|(_, e)| app.world().get::<SimId>(*e).unwrap().0)
                .collect()
        };
        // Enemies at x=10,20,30 must receive ids 1,2,3 in positional order
        // whichever order they were spawned in.
        assert_eq!(build_ids(false), vec![1, 2, 3]);
        assert_eq!(build_ids(true), vec![1, 2, 3]);
    }

    #[test]
    fn players_sort_before_enemies_and_projectiles() {
        let mut app = id_app();
        let projectile = app
            .world_mut()
            .spawn((
                Projectile {
                    damage: 1.0,
                    weapon: 0,
                    pierce: 0,
                },
                WorldPosition(Vec2::ZERO),
            ))
            .id();
        let enemy = app
            .world_mut()
            .spawn((enemy(), WorldPosition(Vec2::ZERO)))
            .id();
        let player = app
            .world_mut()
            .spawn((Player, WorldPosition(Vec2::ZERO)))
            .id();
        app.update();
        let player_id = app.world().get::<SimId>(player).unwrap().0;
        let enemy_id = app.world().get::<SimId>(enemy).unwrap().0;
        let projectile_id = app.world().get::<SimId>(projectile).unwrap().0;
        assert!(player_id < enemy_id);
        assert!(enemy_id < projectile_id);
    }

    #[test]
    fn non_actor_entities_still_receive_ids_after_known_kinds() {
        let mut app = id_app();
        let gem = app
            .world_mut()
            .spawn((ExperienceGem { value: 1 }, WorldPosition(Vec2::ZERO)))
            .id();
        let misc = app
            .world_mut()
            .spawn((
                WorldPosition(Vec2::ZERO),
                Velocity(Vec2::X),
                Health::new(1.0),
            ))
            .id();
        app.update();
        let gem_id = app.world().get::<SimId>(gem).unwrap().0;
        let misc_id = app.world().get::<SimId>(misc).unwrap().0;
        assert!(gem_id < misc_id, "unknown kinds sort after gems");
    }
}
