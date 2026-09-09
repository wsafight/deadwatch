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

#[derive(Debug, Clone, Copy)]
pub struct SweptCircleTarget<T> {
    pub target: T,
    pub stable_id: u64,
    pub start: Vec2,
    pub end: Vec2,
    pub radius: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SweptCircleHit<T> {
    pub target: T,
    pub time: f32,
    stable_id: u64,
}

/// Collect contacts in deterministic time/stable-ID order. Callers must provide
/// unique stable IDs for deterministic ties. `maximum_time` can be supplied by a
/// wall cast so targets at or behind the first blocker are excluded.
pub fn collect_swept_circle_hits<T: Copy>(
    start: Vec2,
    end: Vec2,
    radius: f32,
    targets: impl IntoIterator<Item = SweptCircleTarget<T>>,
    maximum_time: Option<f32>,
    output: &mut Vec<SweptCircleHit<T>>,
) {
    output.clear();
    if maximum_time.is_some_and(|time| !time.is_finite() || time < 0.0) {
        return;
    }
    for target in targets {
        if let Some(time) =
            sweep_circles(start, end, radius, target.start, target.end, target.radius)
            && maximum_time.is_none_or(|maximum| time < maximum)
        {
            output.push(SweptCircleHit {
                target: target.target,
                time,
                stable_id: target.stable_id,
            });
        }
    }
    output.sort_unstable_by(|a, b| {
        a.time
            .total_cmp(&b.time)
            .then(a.stable_id.cmp(&b.stable_id))
    });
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

    #[test]
    fn collected_hits_are_stable_and_stop_at_blockers() {
        let targets = [
            SweptCircleTarget {
                target: 'b',
                stable_id: 2,
                start: Vec2::new(50.0, 0.0),
                end: Vec2::new(50.0, 0.0),
                radius: 2.0,
            },
            SweptCircleTarget {
                target: 'a',
                stable_id: 1,
                start: Vec2::new(50.0, 0.0),
                end: Vec2::new(50.0, 0.0),
                radius: 2.0,
            },
            SweptCircleTarget {
                target: 'c',
                stable_id: 3,
                start: Vec2::new(90.0, 0.0),
                end: Vec2::new(90.0, 0.0),
                radius: 2.0,
            },
        ];
        let mut hits = Vec::new();
        collect_swept_circle_hits(
            Vec2::ZERO,
            Vec2::X * 100.0,
            2.0,
            targets,
            Some(0.75),
            &mut hits,
        );
        assert_eq!(
            hits.iter().map(|hit| hit.target).collect::<Vec<_>>(),
            ['a', 'b']
        );
        collect_swept_circle_hits(
            Vec2::ZERO,
            Vec2::X * 100.0,
            2.0,
            targets,
            Some(f32::NAN),
            &mut hits,
        );
        assert!(hits.is_empty());
    }
}
