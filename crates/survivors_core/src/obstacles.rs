use bevy::prelude::*;
use parry2d::{
    math::{Pose, Vector},
    query::{ShapeCastOptions, cast_shapes, contact},
    shape::{Ball, Cuboid},
};

#[derive(Debug, Clone, Copy)]
pub struct Obstacle {
    pub center: Vec2,
    pub half_extents: Vec2,
}
impl Obstacle {
    pub fn valid(self) -> bool {
        self.center.is_finite()
            && self.half_extents.is_finite()
            && self.half_extents.min_element() > 0.0
    }
    pub fn overlaps(self, point: Vec2, radius: f32) -> bool {
        let closest = point.clamp(
            self.center - self.half_extents,
            self.center + self.half_extents,
        );
        point.distance_squared(closest) <= radius * radius
    }
    pub fn cast(self, start: Vec2, end: Vec2, radius: f32) -> Option<(f32, Vec2)> {
        if !self.valid()
            || !start.is_finite()
            || !end.is_finite()
            || !radius.is_finite()
            || radius <= 0.0
        {
            return None;
        }
        let delta = end - start;
        let min = start.min(end) - Vec2::splat(radius);
        let max = start.max(end) + Vec2::splat(radius);
        if (max.cmplt(self.center - self.half_extents) | min.cmpgt(self.center + self.half_extents))
            .any()
        {
            return None;
        }
        cast_shapes(
            &Pose::translation(start.x, start.y),
            Vector::new(delta.x, delta.y),
            &Ball::new(radius),
            &Pose::translation(self.center.x, self.center.y),
            Vector::ZERO,
            &Cuboid::new(Vector::new(self.half_extents.x, self.half_extents.y)),
            ShapeCastOptions {
                max_time_of_impact: 1.0,
                stop_at_penetration: false,
                ..default()
            },
        )
        .ok()
        .flatten()
        .map(|hit| (hit.time_of_impact, Vec2::new(hit.normal2.x, hit.normal2.y)))
    }
}

/// Bounded sweep-and-slide with a penetration recovery pass. Obstacles must be static for this step.
pub fn slide_circle(start: Vec2, end: Vec2, radius: f32, obstacles: &[Obstacle]) -> Vec2 {
    slide_circle_with(
        start,
        end,
        radius,
        |from, to| {
            obstacles
                .iter()
                .filter_map(|o| o.cast(from, to, radius))
                .min_by(|a, b| a.0.total_cmp(&b.0))
        },
        |mut position| {
            for obstacle in obstacles {
                position = recover_circle(*obstacle, position, radius);
            }
            position
        },
    )
}

pub(super) fn slide_circle_with(
    start: Vec2,
    end: Vec2,
    radius: f32,
    mut closest: impl FnMut(Vec2, Vec2) -> Option<(f32, Vec2)>,
    recover: impl FnOnce(Vec2) -> Vec2,
) -> Vec2 {
    if !start.is_finite() || !end.is_finite() || !radius.is_finite() || radius <= 0.0 {
        return start;
    }
    let mut position = start;
    let mut remaining = end - start;
    for _ in 0..3 {
        let hit = closest(position, position + remaining);
        let Some((time, normal)) = hit else {
            position += remaining;
            break;
        };
        position += remaining * (time - 0.001).max(0.0);
        remaining *= 1.0 - time;
        remaining -= normal * remaining.dot(normal).min(0.0);
        if remaining.length_squared() < 0.0001 {
            break;
        }
    }
    recover(position)
}

pub(super) fn recover_circle(obstacle: Obstacle, mut position: Vec2, radius: f32) -> Vec2 {
    if obstacle.valid()
        && obstacle.overlaps(position, radius)
        && let Ok(Some(hit)) = contact(
            &Pose::translation(position.x, position.y),
            &Ball::new(radius),
            &Pose::translation(obstacle.center.x, obstacle.center.y),
            &Cuboid::new(Vector::new(
                obstacle.half_extents.x,
                obstacle.half_extents.y,
            )),
            0.0,
        )
        && hit.dist < 0.0
    {
        position += Vec2::new(hit.normal2.x, hit.normal2.y) * (-hit.dist + 0.01);
    }
    position
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fast_motion_stops_at_wall_and_slides() {
        let wall = Obstacle {
            center: Vec2::new(50.0, 0.0),
            half_extents: Vec2::new(5.0, 100.0),
        };
        let result = slide_circle(Vec2::ZERO, Vec2::new(100.0, 20.0), 2.0, &[wall]);
        assert!(result.x < 43.1 && result.x > 42.0);
        assert!(result.y > 19.0);
    }
}
