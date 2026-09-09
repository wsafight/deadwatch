use crate::{FlowField, NavigationGrid, Obstacle, ObstacleIndex};
use bevy::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlowNavigationSettings {
    pub min: Vec2,
    pub max: Vec2,
    pub cell_size: f32,
    pub direct_path_padding: f32,
    pub boundary_margin: f32,
    pub fallback_search_cells: usize,
}
impl FlowNavigationSettings {
    pub fn validate(self) -> Result<(), &'static str> {
        let size = self.max - self.min;
        if !self.min.is_finite()
            || !self.max.is_finite()
            || !size.is_finite()
            || size.min_element() <= 0.0
            || !self.cell_size.is_finite()
            || self.cell_size <= 0.0
            || !self.direct_path_padding.is_finite()
            || self.direct_path_padding < 0.0
            || !self.boundary_margin.is_finite()
            || self.boundary_margin < 0.0
            || self.fallback_search_cells > 256
        {
            return Err("invalid flow navigation settings");
        }
        Ok(())
    }
}

/// Obstacle-aware flow field for a bounded 2D simulation area.
#[derive(Resource, Debug)]
pub struct FlowNavigation2d {
    settings: FlowNavigationSettings,
    obstacles: ObstacleIndex,
    grid: NavigationGrid,
    field: Option<FlowField>,
    goal: Option<(usize, usize)>,
    clearance: f32,
    width: usize,
    height: usize,
}
impl FlowNavigation2d {
    pub fn new(
        settings: FlowNavigationSettings,
        obstacles: Vec<Obstacle>,
        clearance: f32,
    ) -> Result<Self, &'static str> {
        settings.validate()?;
        if !clearance.is_finite() || clearance < 0.0 {
            return Err("invalid flow navigation clearance");
        }
        let size = settings.max - settings.min;
        let width = (size.x / settings.cell_size).ceil() as usize;
        let height = (size.y / settings.cell_size).ceil() as usize;
        let obstacles = ObstacleIndex::new(obstacles)?;
        let grid = NavigationGrid::new(width, height)?;
        let mut navigation = Self {
            settings,
            obstacles,
            grid,
            field: None,
            goal: None,
            clearance: f32::NAN,
            width,
            height,
        };
        navigation.refresh_clearance(clearance);
        Ok(navigation)
    }

    pub fn obstacles(&self) -> &ObstacleIndex {
        &self.obstacles
    }

    pub fn refresh_clearance(&mut self, clearance: f32) -> bool {
        if !clearance.is_finite() || clearance < 0.0 || self.clearance == clearance {
            return false;
        }
        for y in 0..self.height {
            for x in 0..self.width {
                let blocked = self.obstacles.overlaps(self.cell_center((x, y)), clearance);
                self.grid.block(x, y, blocked);
            }
        }
        self.clearance = clearance;
        self.field = None;
        self.goal = None;
        true
    }

    pub fn update_goal(&mut self, point: Vec2) -> bool {
        if !point.is_finite() {
            return false;
        }
        let goal = self.point_cell(point);
        if self.goal == Some(goal) {
            return false;
        }
        self.goal = Some(goal);
        self.field = Some(self.grid.flow(goal));
        true
    }

    pub fn waypoint(&self, point: Vec2, target: Vec2, radius: f32) -> Vec2 {
        if !point.is_finite() || !target.is_finite() || !radius.is_finite() || radius < 0.0 {
            return point;
        }
        let path_radius = radius + self.settings.direct_path_padding;
        if !path_radius.is_finite() {
            return point;
        }
        if !self.obstacles.blocked(point, target, path_radius) {
            return target;
        }
        let cell = self.point_cell(point);
        if let Some(next) = self
            .field
            .as_ref()
            .and_then(|field| field.next(cell.0, cell.1))
        {
            return self.cell_center(next);
        }
        self.nearest_open(cell)
            .map_or(target, |cell| self.cell_center(cell))
    }

    pub fn project_position(&self, point: Vec2, radius: f32) -> Vec2 {
        let Some((min, max)) = self.actor_bounds(radius, self.settings.boundary_margin) else {
            return point;
        };
        let point = point.clamp(min, max);
        self.obstacles.slide_circle(point, point, radius)
    }

    pub fn constrain_motion(&self, start: Vec2, end: Vec2, radius: f32) -> Vec2 {
        let Some((min, max)) = self.actor_bounds(radius, 0.0) else {
            return end;
        };
        let mut next = self.obstacles.slide_circle(start, end, radius);
        if self.obstacles.overlaps(next, radius) {
            next = self.project_position(next, radius);
        }
        next.clamp(min, max)
    }

    fn actor_bounds(&self, radius: f32, margin: f32) -> Option<(Vec2, Vec2)> {
        if !radius.is_finite() || radius < 0.0 || !margin.is_finite() || margin < 0.0 {
            return None;
        }
        let inset = Vec2::splat(radius + margin);
        let min = self.settings.min + inset;
        let max = self.settings.max - inset;
        min.cmple(max).all().then_some((min, max))
    }

    fn point_cell(&self, point: Vec2) -> (usize, usize) {
        let cell = ((point - self.settings.min) / self.settings.cell_size)
            .floor()
            .clamp(
                Vec2::ZERO,
                Vec2::new((self.width - 1) as f32, (self.height - 1) as f32),
            );
        (cell.x as usize, cell.y as usize)
    }

    fn cell_center(&self, cell: (usize, usize)) -> Vec2 {
        let cell_min =
            self.settings.min + Vec2::new(cell.0 as f32, cell.1 as f32) * self.settings.cell_size;
        let cell_max = (cell_min + Vec2::splat(self.settings.cell_size)).min(self.settings.max);
        (cell_min + cell_max) * 0.5
    }

    fn nearest_open(&self, cell: (usize, usize)) -> Option<(usize, usize)> {
        for reach in 1..=self.settings.fallback_search_cells {
            for dy in -(reach as i32)..=reach as i32 {
                for dx in -(reach as i32)..=reach as i32 {
                    if dx.abs().max(dy.abs()) != reach as i32 {
                        continue;
                    }
                    let x = cell.0 as i32 + dx;
                    let y = cell.1 as i32 + dy;
                    if x >= 0 && y >= 0 && !self.grid.is_blocked(x as usize, y as usize) {
                        return Some((x as usize, y as usize));
                    }
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn navigation() -> FlowNavigation2d {
        FlowNavigation2d::new(
            FlowNavigationSettings {
                min: Vec2::splat(-100.0),
                max: Vec2::splat(100.0),
                cell_size: 20.0,
                direct_path_padding: 2.0,
                boundary_margin: 1.0,
                fallback_search_cells: 4,
            },
            vec![Obstacle {
                center: Vec2::ZERO,
                half_extents: Vec2::new(5.0, 60.0),
            }],
            8.0,
        )
        .unwrap()
    }

    #[test]
    fn routes_around_obstacles_and_constrains_positions() {
        let mut navigation = navigation();
        assert!(navigation.update_goal(Vec2::new(80.0, 0.0)));
        let next = navigation.waypoint(Vec2::new(-80.0, 0.0), Vec2::new(80.0, 0.0), 6.0);
        assert_ne!(next, Vec2::new(80.0, 0.0));
        assert!(!navigation.obstacles().overlaps(next, 6.0));
        let projected = navigation.project_position(Vec2::splat(500.0), 6.0);
        assert!(projected.cmple(Vec2::splat(93.0)).all());
        let constrained =
            navigation.constrain_motion(Vec2::new(-80.0, 80.0), Vec2::new(500.0, 80.0), 6.0);
        assert_eq!(constrained, Vec2::new(94.0, 80.0));
    }

    #[test]
    fn partial_edge_cells_keep_waypoints_inside_bounds() {
        let navigation = FlowNavigation2d::new(
            FlowNavigationSettings {
                min: Vec2::ZERO,
                max: Vec2::splat(25.0),
                cell_size: 20.0,
                direct_path_padding: f32::MAX,
                boundary_margin: 0.0,
                fallback_search_cells: 1,
            },
            Vec::new(),
            0.0,
        )
        .unwrap();
        assert_eq!(navigation.cell_center((1, 1)), Vec2::splat(22.5));
        assert_eq!(
            navigation.waypoint(Vec2::ONE, Vec2::splat(24.0), f32::MAX),
            Vec2::ONE
        );
    }
}
