use super::{Collider, Enemy, Player, WorldPosition};
use bevy::prelude::*;
use survivors_core::{FlowField, NavigationGrid, Obstacle, ObstacleIndex, PreviousPosition};

pub const ARENA_HALF: f32 = 2000.0;
const CELL: f32 = 80.0;
const CELLS: usize = 50;

#[derive(Resource)]
pub struct Arena {
    pub obstacles: ObstacleIndex,
    grid: NavigationGrid,
    field: Option<FlowField>,
    goal: Option<(usize, usize)>,
    cooldown: f32,
    grid_radius: f32,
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
        let obstacles = ObstacleIndex::new(obstacles).expect("valid arena obstacles");
        let mut grid = NavigationGrid::new(CELLS, CELLS).unwrap();
        for y in 0..CELLS {
            for x in 0..CELLS {
                let center = Self::center((x, y));
                grid.block(x, y, obstacles.overlaps(center, 62.0));
            }
        }
        Self {
            obstacles,
            grid,
            field: None,
            goal: None,
            cooldown: 0.0,
            grid_radius: 62.0,
        }
    }
}
impl Arena {
    fn cell(point: Vec2) -> (usize, usize) {
        let cell = ((point + Vec2::splat(ARENA_HALF)) / CELL)
            .floor()
            .clamp(Vec2::ZERO, Vec2::splat((CELLS - 1) as f32));
        (cell.x as usize, cell.y as usize)
    }
    fn center(cell: (usize, usize)) -> Vec2 {
        Vec2::new(cell.0 as f32 + 0.5, cell.1 as f32 + 0.5) * CELL - Vec2::splat(ARENA_HALF)
    }
    pub fn waypoint(&self, point: Vec2, target: Vec2, radius: f32) -> Vec2 {
        if !self.obstacles.blocked(point, target, radius + 2.0) {
            return target;
        }
        let cell = Self::cell(point);
        if let Some(next) = self.field.as_ref().and_then(|f| f.next(cell.0, cell.1)) {
            return Self::center(next);
        }
        self.nearest_open(cell).map_or(target, Self::center)
    }
    fn nearest_open(&self, cell: (usize, usize)) -> Option<(usize, usize)> {
        for reach in 1..=8 {
            for dy in -(reach as i32)..=reach as i32 {
                for dx in -(reach as i32)..=reach as i32 {
                    if dx.abs().max(dy.abs()) != reach as i32 {
                        continue;
                    }
                    let x = cell.0 as i32 + dx;
                    let y = cell.1 as i32 + dy;
                    if x < 0 || y < 0 {
                        continue;
                    }
                    let next = (x as usize, y as usize);
                    if !self.grid.is_blocked(next.0, next.1) {
                        return Some(next);
                    }
                }
            }
        }
        None
    }
    pub fn spawn_position(&self, point: Vec2, radius: f32) -> Vec2 {
        let limit = ARENA_HALF - radius - 1.0;
        let point = point.clamp(Vec2::splat(-limit), Vec2::splat(limit));
        self.obstacles.slide_circle(point, point, radius)
    }
}
pub fn update_navigation(
    config: Res<super::GameplayConfig>,
    time: Res<Time<Fixed>>,
    players: Query<&WorldPosition, With<Player>>,
    mut arena: ResMut<Arena>,
) {
    let radius = config.max_enemy_radius().max(config.player.radius) + 2.0;
    if arena.grid_radius != radius {
        for y in 0..CELLS {
            for x in 0..CELLS {
                let blocked = arena.obstacles.overlaps(Arena::center((x, y)), radius);
                arena.grid.block(x, y, blocked);
            }
        }
        arena.grid_radius = radius;
        arena.goal = None;
    }
    arena.cooldown -= time.delta_secs();
    let Ok(player) = players.single() else {
        return;
    };
    let goal = Arena::cell(player.0);
    if arena.cooldown > 0.0 || arena.goal == Some(goal) {
        return;
    }
    arena.cooldown = 0.25;
    arena.goal = Some(goal);
    arena.field = Some(arena.grid.flow(goal));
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
        let limit = ARENA_HALF - collider.radius;
        let mut next = arena
            .obstacles
            .slide_circle(previous.0, position.0, collider.radius);
        if arena.obstacles.overlaps(next, collider.radius) {
            next = arena.spawn_position(next, collider.radius);
        }
        position.0 = next.clamp(Vec2::splat(-limit), Vec2::splat(limit));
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
        assert!(!arena.obstacles.overlaps(next, 20.0));
        assert_ne!(next, trapped);
    }
}
