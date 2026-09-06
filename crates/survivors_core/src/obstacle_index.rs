use crate::{
    Obstacle,
    obstacles::{recover_circle, slide_circle_with},
};
use bevy::prelude::*;
use parry2d::{
    bounding_volume::{Aabb, BoundingVolume},
    math::Vector,
    partitioning::{Bvh, BvhBuildStrategy},
};

/// Immutable static obstacle broadphase, backed by Parry's BVH. Rebuild by replacing
/// the index when map geometry changes; callers cannot mutate indexed geometry.
#[derive(Debug, Default)]
pub struct ObstacleIndex {
    obstacles: Vec<Obstacle>,
    tree: Bvh,
}
impl ObstacleIndex {
    pub fn new(obstacles: Vec<Obstacle>) -> Result<Self, &'static str> {
        if obstacles.len() > u32::MAX as usize
            || obstacles.iter().any(|o| {
                !o.valid()
                    || !(o.center - o.half_extents).is_finite()
                    || !(o.center + o.half_extents).is_finite()
            })
        {
            return Err("invalid static obstacle geometry");
        }
        let tree = Bvh::from_iter(
            BvhBuildStrategy::default(),
            obstacles.iter().enumerate().map(|(i, o)| {
                (
                    i,
                    bounds(o.center - o.half_extents, o.center + o.half_extents),
                )
            }),
        );
        Ok(Self { obstacles, tree })
    }
    pub fn obstacles(&self) -> &[Obstacle] {
        &self.obstacles
    }

    /// Unordered candidate indices for a swept circle. Invalid queries return no candidates.
    pub fn candidates(
        &self,
        start: Vec2,
        end: Vec2,
        radius: f32,
    ) -> impl Iterator<Item = usize> + '_ {
        let min = start.min(end) - Vec2::splat(radius);
        let max = start.max(end) + Vec2::splat(radius);
        let valid = start.is_finite()
            && end.is_finite()
            && radius.is_finite()
            && radius >= 0.0
            && min.is_finite()
            && max.is_finite();
        let query = if valid {
            bounds(min, max)
        } else {
            bounds(Vec2::ZERO, Vec2::ZERO)
        };
        self.tree
            .leaves(move |node| valid && node.aabb().intersects(&query))
            .map(|i| i as usize)
    }
    pub fn overlaps(&self, point: Vec2, radius: f32) -> bool {
        self.candidates(point, point, radius)
            .any(|i| self.obstacles[i].overlaps(point, radius))
    }
    pub fn blocked(&self, start: Vec2, end: Vec2, radius: f32) -> bool {
        self.candidates(start, end, radius)
            .any(|i| self.obstacles[i].cast(start, end, radius).is_some())
    }
    pub fn cast(&self, start: Vec2, end: Vec2, radius: f32) -> Option<(f32, Vec2)> {
        self.candidates(start, end, radius)
            .filter_map(|i| {
                self.obstacles[i]
                    .cast(start, end, radius)
                    .map(|hit| (i, hit))
            })
            .min_by(|a, b| a.1.0.total_cmp(&b.1.0).then(a.0.cmp(&b.0)))
            .map(|(_, hit)| hit)
    }
    /// Same sweep/slide and insertion-order recovery as `slide_circle`, with broadphase
    /// queries repeated after sliding or depenetration changes the trajectory.
    pub fn slide_circle(&self, start: Vec2, end: Vec2, radius: f32) -> Vec2 {
        slide_circle_with(
            start,
            end,
            radius,
            |from, to| self.cast(from, to, radius),
            |mut point| {
                let mut cursor = 0;
                while let Some(i) = self
                    .candidates(point, point, radius)
                    .filter(|i| *i >= cursor)
                    .min()
                {
                    point = recover_circle(self.obstacles[i], point, radius);
                    cursor = i + 1;
                }
                point
            },
        )
    }
}
fn bounds(min: Vec2, max: Vec2) -> Aabb {
    Aabb::new(Vector::new(min.x, min.y), Vector::new(max.x, max.y))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn indexed_motion_matches_linear_reference() {
        let index = ObstacleIndex::new(vec![
            Obstacle {
                center: Vec2::new(50.0, 0.0),
                half_extents: Vec2::new(5.0, 100.0),
            },
            Obstacle {
                center: Vec2::new(0.0, 50.0),
                half_extents: Vec2::new(100.0, 5.0),
            },
            Obstacle {
                center: Vec2::splat(1000.0),
                half_extents: Vec2::splat(20.0),
            },
        ])
        .unwrap();
        for (start, end) in [
            (Vec2::ZERO, Vec2::new(100.0, 20.0)),
            (Vec2::ZERO, Vec2::splat(100.0)),
            (Vec2::splat(48.0), Vec2::splat(48.0)),
            (Vec2::splat(-100.0), Vec2::ZERO),
        ] {
            assert_eq!(
                index.slide_circle(start, end, 2.0),
                crate::slide_circle(start, end, 2.0, index.obstacles())
            );
        }
        assert_eq!(
            index
                .candidates(Vec2::ZERO, Vec2::new(100.0, 20.0), 2.0)
                .count(),
            1
        );
        assert_eq!(
            index.candidates(Vec2::ZERO, Vec2::ZERO, f32::NAN).count(),
            0
        );
        assert!(!ObstacleIndex::default().blocked(Vec2::ZERO, Vec2::X, 2.0));
    }
}
