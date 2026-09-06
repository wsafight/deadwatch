use bevy::prelude::*;
use parry2d::{
    math::{Pose, Vector},
    query::{ShapeCastOptions, cast_shapes},
    shape::Ball,
};

/// First contact in [0, 1] for two linearly moving circles. Invalid inputs produce no hit.
pub fn sweep_circles(
    a: Vec2,
    a_end: Vec2,
    a_radius: f32,
    b: Vec2,
    b_end: Vec2,
    b_radius: f32,
) -> Option<f32> {
    if ![a, a_end, b, b_end]
        .into_iter()
        .all(|point| point.is_finite())
        || ![a_radius, b_radius]
            .into_iter()
            .all(|r| r.is_finite() && r > 0.0)
    {
        return None;
    }
    let av = a_end - a;
    let bv = b_end - b;
    if !av.is_finite() || !bv.is_finite() {
        return None;
    }
    cast_shapes(
        &Pose::translation(a.x, a.y),
        Vector::new(av.x, av.y),
        &Ball::new(a_radius),
        &Pose::translation(b.x, b.y),
        Vector::new(bv.x, bv.y),
        &Ball::new(b_radius),
        ShapeCastOptions::with_max_time_of_impact(1.0),
    )
    .ok()
    .flatten()
    .map(|hit| hit.time_of_impact)
}

#[derive(Component, Clone, Copy, Debug)]
pub struct CollisionLayers {
    pub membership: u32,
    pub filter: u32,
}

impl CollisionLayers {
    pub fn interacts(self, other: Self) -> bool {
        self.membership & other.filter != 0 && other.membership & self.filter != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catches_crossing_motion_and_rejects_a_miss() {
        let hit = sweep_circles(
            Vec2::ZERO,
            Vec2::new(100.0, 0.0),
            1.0,
            Vec2::new(50.0, 0.0),
            Vec2::new(50.0, 0.0),
            1.0,
        )
        .unwrap();
        assert!((hit - 0.48).abs() < 0.001);
        assert!(
            sweep_circles(
                Vec2::ZERO,
                Vec2::X,
                1.0,
                Vec2::splat(50.0),
                Vec2::splat(50.0),
                1.0
            )
            .is_none()
        );
        assert!(
            sweep_circles(
                Vec2::ZERO,
                Vec2::ZERO,
                1.0,
                Vec2::X * 10.0,
                Vec2::X * -10.0,
                1.0
            )
            .is_some()
        );
    }
}
