use super::{
    AltarKind, Collider, CorpseBlock, Enemy, Player, RunStats, WorldAltar, WorldPosition,
};
use bevy::prelude::*;
use survivors_core::{FlowNavigation2d, FlowNavigationSettings, Obstacle, PreviousPosition};
use survivors_gameplay::{
    pickups::{GoldCollected, HealingCollected},
    skills::Overdrive,
};

pub const ARENA_HALF: f32 = 2000.0;
const CELL: f32 = 80.0;

#[derive(Resource)]
pub struct Arena {
    navigation: FlowNavigation2d,
    cooldown: f32,
}
impl Default for Arena {
    fn default() -> Self {
        let mut obstacles = Vec::new();
        for x in -2_i32..=2 {
            for y in -2_i32..=2 {
                if x == 0 && y == 0 {
                    continue;
                }
                obstacles.push(Obstacle {
                    center: Vec2::new(x as f32 * 650.0, y as f32 * 650.0),
                    half_extents: if (x + y) % 2 == 0 {
                        Vec2::new(88.0, 36.0)
                    } else {
                        Vec2::new(36.0, 88.0)
                    },
                });
            }
        }
        let navigation = FlowNavigation2d::new(
            FlowNavigationSettings {
                min: Vec2::splat(-ARENA_HALF),
                max: Vec2::splat(ARENA_HALF),
                cell_size: CELL,
                direct_path_padding: 2.0,
                boundary_margin: 1.0,
                fallback_search_cells: 8,
            },
            obstacles,
            62.0,
        )
        .expect("valid arena navigation");
        Self {
            navigation,
            cooldown: 0.0,
        }
    }
}
impl Arena {
    pub fn obstacles(&self) -> &survivors_core::ObstacleIndex {
        self.navigation.obstacles()
    }
    pub fn waypoint(&self, point: Vec2, target: Vec2, radius: f32) -> Vec2 {
        self.navigation.waypoint(point, target, radius)
    }
    pub fn spawn_position(&self, point: Vec2, radius: f32) -> Vec2 {
        self.navigation.project_position(point, radius)
    }
}
pub fn update_navigation(
    config: Res<super::GameplayConfig>,
    time: Res<Time<Fixed>>,
    players: Query<&WorldPosition, With<Player>>,
    mut arena: ResMut<Arena>,
) {
    let radius = config.max_enemy_radius().max(config.player.radius) + 2.0;
    arena.navigation.refresh_clearance(radius);
    arena.cooldown -= time.delta_secs();
    let Ok(player) = players.single() else {
        return;
    };
    if arena.cooldown > 0.0 {
        return;
    }
    if arena.navigation.update_goal(player.0) {
        arena.cooldown = 0.25;
    }
}
#[allow(clippy::type_complexity)]
pub fn collide_actors(
    arena: Res<Arena>,
    mut actors: Query<
        (&mut WorldPosition, &PreviousPosition, &Collider),
        Or<(With<Player>, With<Enemy>)>,
    >,
) {
    for (mut position, previous, collider) in &mut actors {
        position.0 = arena
            .navigation
            .constrain_motion(previous.0, position.0, collider.radius);
    }
}

pub fn tick_corpse_blocks(
    mut commands: Commands,
    time: Res<Time<Fixed>>,
    mut blocks: Query<(Entity, &mut CorpseBlock)>,
) {
    let dt = time.delta_secs();
    for (entity, mut block) in &mut blocks {
        block.remaining -= dt;
        if block.remaining <= 0.0 {
            commands.entity(entity).try_despawn();
        }
    }
}

type CorpseActorFilter = (With<Enemy>, Without<CorpseBlock>);
type AltarPlayerFilter = (With<Player>, Without<WorldAltar>);

pub fn collide_corpse_blocks(
    blocks: Query<(&WorldPosition, &Collider), With<CorpseBlock>>,
    mut actors: Query<(&mut WorldPosition, &Collider), CorpseActorFilter>,
) {
    if blocks.is_empty() {
        return;
    }
    for (block_pos, block) in &blocks {
        for (mut position, collider) in &mut actors {
            let min = block.radius + collider.radius;
            let delta = position.0 - block_pos.0;
            let dist_sq = delta.length_squared();
            if dist_sq < min * min && dist_sq > 1e-6 {
                let distance = dist_sq.sqrt();
                position.0 += (delta / distance) * (min - distance);
            }
        }
    }
}

pub fn collect_altars(
    mut commands: Commands,
    mut stats: ResMut<RunStats>,
    mut overdrive: ResMut<Overdrive>,
    mut heal_events: MessageWriter<HealingCollected>,
    mut gold_events: MessageWriter<GoldCollected>,
    mut players: Query<(&WorldPosition, &mut super::Health), AltarPlayerFilter>,
    altars: Query<(Entity, &WorldPosition, &WorldAltar), Without<Player>>,
) {
    let Ok((player, mut health)) = players.single_mut() else {
        return;
    };
    for (entity, position, altar) in &altars {
        if player.0.distance_squared(position.0) <= 44.0 * 44.0 {
            match altar.kind {
                AltarKind::Healing => {
                    health.heal(altar.value);
                    heal_events.write(HealingCollected {
                        amount: altar.value,
                    });
                }
                AltarKind::Overdrive => {
                    overdrive.charge(altar.value, 0, false);
                    health.heal(10.0);
                    heal_events.write(HealingCollected { amount: 10.0 });
                }
                AltarKind::Greed => {
                    let bonus = altar.value as u64;
                    stats.gold = stats.gold.saturating_add(bonus);
                    gold_events.write(GoldCollected { value: bonus });
                }
            }
            commands.entity(entity).try_despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Health;
    use std::time::Duration;

    #[test]
    fn waypoint_escapes_blocked_cells() {
        let arena = Arena::default();
        let trapped = Vec2::new(650.0, 0.0);
        let next = arena.waypoint(trapped, Vec2::ZERO, 20.0);
        assert!(!arena.obstacles().overlaps(next, 20.0));
        assert_ne!(next, trapped);
    }

    #[test]
    fn arena_keeps_spawn_positions_out_of_obstacles() {
        let arena = Arena::default();
        for x in -3..=3 {
            for y in -3..=3 {
                let point = Vec2::new(x as f32 * 610.0, y as f32 * 610.0);
                let spawn = arena.spawn_position(point, 20.0);
                assert!(
                    !arena.obstacles().overlaps(spawn, 20.0),
                    "spawn {spawn:?} from {point:?} overlaps an obstacle"
                );
                assert!(spawn.abs_diff_eq(point, 1.0) || spawn.distance(point) < 600.0);
            }
        }
    }

    #[test]
    fn waypoint_reaches_free_targets_directly() {
        let arena = Arena::default();
        let start = Vec2::new(100.0, 100.0);
        let target = Vec2::new(300.0, 100.0);
        let next = arena.waypoint(start, target, 20.0);
        assert!(next.is_finite());
        assert!(next.distance(target) <= start.distance(target));
    }

    #[test]
    fn corpse_blocks_expire_and_stop_colliding() {
        let mut app = App::new();
        app.init_resource::<Time<Fixed>>()
            .add_systems(Update, (tick_corpse_blocks, collide_corpse_blocks).chain());
        let block = app
            .world_mut()
            .spawn((
                CorpseBlock { remaining: 0.05 },
                WorldPosition(Vec2::ZERO),
                Collider { radius: 30.0 },
            ))
            .id();
        let enemy = app
            .world_mut()
            .spawn((
                Enemy {
                    speed: 1.0,
                    contact_damage: 1.0,
                    experience: 1,
                    kind: crate::game::EnemyKind::Walker,
                },
                WorldPosition(Vec2::new(10.0, 0.0)),
                Collider { radius: 10.0 },
            ))
            .id();
        app.world_mut()
            .resource_mut::<Time<Fixed>>()
            .advance_by(Duration::from_secs_f32(0.02));
        app.update();
        // Still alive: the enemy inside the block radius is pushed out.
        let pushed = app.world().get::<WorldPosition>(enemy).unwrap().0;
        assert!(pushed.length() >= 39.9, "pushed to {pushed:?}");

        app.world_mut()
            .resource_mut::<Time<Fixed>>()
            .advance_by(Duration::from_secs_f32(0.2));
        app.update();
        assert!(app.world().get_entity(block).is_err());
    }

    #[test]
    fn exactly_overlapping_corpses_do_not_produce_nan_positions() {
        let mut app = App::new();
        app.add_systems(Update, collide_corpse_blocks);
        app.world_mut().spawn((
            CorpseBlock { remaining: 5.0 },
            WorldPosition(Vec2::ZERO),
            Collider { radius: 30.0 },
        ));
        let enemy = app
            .world_mut()
            .spawn((
                Enemy {
                    speed: 1.0,
                    contact_damage: 1.0,
                    experience: 1,
                    kind: crate::game::EnemyKind::Walker,
                },
                WorldPosition(Vec2::ZERO),
                Collider { radius: 10.0 },
            ))
            .id();
        app.update();
        let pos = app.world().get::<WorldPosition>(enemy).unwrap().0;
        assert!(pos.is_finite(), "position became non-finite: {pos:?}");
    }

    #[test]
    fn altars_apply_their_effect_once_and_despawn() {
        let mut app = App::new();
        app.init_resource::<RunStats>()
            .init_resource::<Overdrive>()
            .add_message::<HealingCollected>()
            .add_message::<GoldCollected>()
            .add_systems(Update, collect_altars);
        app.world_mut()
            .spawn((Player, WorldPosition(Vec2::ZERO), Health::new(100.0)));
        for (kind, offset) in [
            (AltarKind::Healing, Vec2::new(10.0, 0.0)),
            (AltarKind::Greed, Vec2::new(20.0, 0.0)),
            (AltarKind::Overdrive, Vec2::new(30.0, 0.0)),
        ] {
            app.world_mut().spawn((
                WorldAltar { kind, value: 25.0 },
                WorldPosition(offset),
            ));
        }
        app.world_mut()
            .query_filtered::<&mut Health, With<Player>>()
            .single_mut(app.world_mut())
            .unwrap()
            .current = 50.0;
        app.update();
        let health = app
            .world_mut()
            .query_filtered::<&Health, With<Player>>()
            .single(app.world())
            .unwrap();
        assert!(health.current > 50.0);
        assert!(health.current <= 100.0);
        assert_eq!(app.world().resource::<RunStats>().gold, 25);
        assert!(app.world().resource::<Overdrive>().stored >= 1);
        assert!(
            app.world_mut()
                .query::<&WorldAltar>()
                .iter(app.world())
                .next()
                .is_none(),
            "collected altars must despawn"
        );
        app.update();
        assert_eq!(
            app.world().resource::<RunStats>().gold,
            25,
            "altars must not apply twice"
        );
    }

    #[test]
    fn distant_altars_are_ignored() {
        let mut app = App::new();
        app.init_resource::<RunStats>()
            .init_resource::<Overdrive>()
            .add_message::<HealingCollected>()
            .add_message::<GoldCollected>()
            .add_systems(Update, collect_altars);
        app.world_mut()
            .spawn((Player, WorldPosition(Vec2::ZERO), Health::new(100.0)));
        let altar = app
            .world_mut()
            .spawn((
                WorldAltar {
                    kind: AltarKind::Greed,
                    value: 25.0,
                },
                WorldPosition(Vec2::new(500.0, 0.0)),
            ))
            .id();
        app.update();
        assert_eq!(app.world().resource::<RunStats>().gold, 0);
        assert!(app.world().get_entity(altar).is_ok());
    }
}
