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

    #[test]
    fn waypoint_escapes_blocked_cells() {
        let arena = Arena::default();
        let trapped = Vec2::new(650.0, 0.0);
        let next = arena.waypoint(trapped, Vec2::ZERO, 20.0);
        assert!(!arena.obstacles().overlaps(next, 20.0));
        assert_ne!(next, trapped);
    }
}
