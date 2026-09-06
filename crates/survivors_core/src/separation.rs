use crate::SpatialHash2d;
use bevy::prelude::*;
use std::f32::consts::TAU;

#[derive(Debug, Clone, Copy)]
pub struct SeparationBody<T> {
    /// Unique, stable simulation identifier; independent of ECS iteration order.
    pub key: u64,
    pub value: T,
    pub position: Vec2,
    pub radius: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct SeparationSettings {
    pub cell_size: f32,
    pub padding: f32,
    pub strength: f32,
    pub maximum_step: f32,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct SeparationWork {
    pub candidates: usize,
    pub overlaps: usize,
}

/// Reusable snapshots, spatial buckets and dense correction storage. Each unordered pair is
/// resolved once. This does not cap neighbors or change behavior based on render frame rate.
pub struct SeparationSolver<T> {
    bodies: Vec<SeparationBody<T>>,
    corrections: Vec<Vec2>,
    index: SpatialHash2d<usize>,
    work: SeparationWork,
}
impl<T> Default for SeparationSolver<T> {
    fn default() -> Self {
        Self {
            bodies: Vec::new(),
            corrections: Vec::new(),
            index: SpatialHash2d::default(),
            work: SeparationWork::default(),
        }
    }
}
impl<T: Copy> SeparationSolver<T> {
    /// Invalid bodies are ignored. Keys must be unique within the supplied snapshot.
    /// Invalid settings produce no corrections. Storage retains its high-water capacity.
    pub fn solve(
        &mut self,
        bodies: impl IntoIterator<Item = SeparationBody<T>>,
        settings: SeparationSettings,
    ) {
        self.bodies.clear();
        self.corrections.clear();
        self.work = SeparationWork::default();
        if !settings.cell_size.is_finite()
            || settings.cell_size <= 0.0
            || [settings.padding, settings.strength, settings.maximum_step]
                .iter()
                .any(|v| !v.is_finite() || *v < 0.0)
        {
            return;
        }
        self.bodies.extend(bodies.into_iter().filter(|body| {
            body.position.is_finite() && body.radius.is_finite() && body.radius > 0.0
        }));
        self.bodies.sort_unstable_by_key(|body| body.key);
        self.corrections.resize(self.bodies.len(), Vec2::ZERO);
        let maximum_radius = self.bodies.iter().map(|b| b.radius).fold(0.0, f32::max);
        self.index.rebuild(
            settings.cell_size,
            self.bodies
                .iter()
                .enumerate()
                .map(|(i, body)| (i, body.position)),
        );
        for (i, body) in self.bodies.iter().enumerate() {
            for j in self.index.nearby(
                body.position,
                body.radius + maximum_radius + settings.padding,
            ) {
                if j <= i {
                    continue;
                }
                self.work.candidates += 1;
                let other = &self.bodies[j];
                let minimum = body.radius + other.radius + settings.padding;
                let offset = body.position - other.position;
                let distance_squared = offset.length_squared();
                if distance_squared >= minimum * minimum {
                    continue;
                }
                self.work.overlaps += 1;
                let (normal, distance) = if distance_squared > f32::EPSILON {
                    let distance = distance_squared.sqrt();
                    (offset / distance, distance)
                } else {
                    let mixed = body.key.wrapping_mul(0x9E37_79B9).wrapping_add(other.key);
                    (Vec2::from_angle(mixed as f32 / u64::MAX as f32 * TAU), 0.0)
                };
                let correction = normal * (minimum - distance) * 0.5 * settings.strength;
                self.corrections[i] += correction;
                self.corrections[j] -= correction;
            }
        }
        for correction in &mut self.corrections {
            *correction = correction.clamp_length_max(settings.maximum_step);
        }
    }
    pub fn corrections(&self) -> impl Iterator<Item = (T, Vec2)> + '_ {
        self.bodies
            .iter()
            .zip(&self.corrections)
            .filter(|(_, correction)| **correction != Vec2::ZERO)
            .map(|(body, correction)| (body.value, *correction))
    }
    pub fn work(&self) -> SeparationWork {
        self.work
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pairs_are_symmetric_order_independent_and_current() {
        let settings = SeparationSettings {
            cell_size: 10.0,
            padding: 0.0,
            strength: 1.0,
            maximum_step: 10.0,
        };
        let bodies = [
            SeparationBody {
                key: 1,
                value: 1,
                position: Vec2::ZERO,
                radius: 2.0,
            },
            SeparationBody {
                key: 2,
                value: 2,
                position: Vec2::X,
                radius: 2.0,
            },
        ];
        let mut solver = SeparationSolver::default();
        solver.solve(bodies, settings);
        let expected: Vec<_> = solver.corrections().collect();
        assert_eq!(expected[0].1, -expected[1].1);
        assert_eq!(solver.work().overlaps, 1);
        solver.solve(bodies.into_iter().rev(), settings);
        assert_eq!(solver.corrections().collect::<Vec<_>>(), expected);
        solver.solve([bodies[0]], settings);
        assert_eq!(solver.work().candidates, 0);
        assert_eq!(solver.corrections().count(), 0);
    }
}
