use super::{CastOrigin, MAX_AREA_TARGETS, SkillTargeting};
use crate::targeting::{TargetCandidate, TargetPriority, TargetQuery, select_target};
use bevy::prelude::*;

#[derive(Debug, Clone, Copy)]
pub struct SkillTarget {
    pub entity: Entity,
    pub stable_id: u64,
    pub position: Vec2,
    pub from: Vec2,
    pub multiplier: f32,
}
/// Fixed-capacity scratch storage; selecting a pattern never allocates on the heap.
pub struct SkillTargets {
    entries: [Option<SkillTarget>; MAX_AREA_TARGETS],
    len: usize,
    center: Option<Vec2>,
}
impl Default for SkillTargets {
    fn default() -> Self {
        Self {
            entries: [None; MAX_AREA_TARGETS],
            len: 0,
            center: None,
        }
    }
}
impl SkillTargets {
    pub fn clear(&mut self) {
        self.len = 0;
        self.center = None;
    }
    pub fn iter(&self) -> impl Iterator<Item = &SkillTarget> {
        self.entries[..self.len].iter().flatten()
    }
    pub fn len(&self) -> usize {
        self.len
    }
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
    pub fn center(&self) -> Option<Vec2> {
        self.center
    }
    fn insert(&mut self, index: usize, target: SkillTarget, limit: usize) {
        if index >= limit {
            return;
        }
        self.len = self.len.min(limit - 1);
        self.entries.copy_within(index..self.len, index + 1);
        self.entries[index] = Some(target);
        self.len += 1;
    }
}

/// Stable nearest-first selection. Invalid input clears the previous selection.
/// The host supplies consistent candidate snapshots and may prefilter visibility.
pub fn select_skill_targets(
    origin: &CastOrigin,
    pattern: SkillTargeting,
    candidates: &[TargetCandidate<Entity>],
    output: &mut SkillTargets,
) {
    output.clear();
    if !origin.position.is_finite() || !pattern.validate() {
        return;
    }
    let nearest = |from, range, excluded: &SkillTargets| {
        select_target(
            &query(origin, from, range),
            candidates
                .iter()
                .copied()
                .filter(|c| c.id != origin.actor && !excluded.iter().any(|t| t.entity == c.id)),
            |_, _| true,
        )
    };
    let entry = |c: TargetCandidate<Entity>, from, multiplier| SkillTarget {
        entity: c.id,
        stable_id: c.stable_id,
        position: c.position,
        from,
        multiplier,
    };
    match pattern {
        SkillTargeting::Single { range } => {
            if let Some(target) = nearest(origin.position, range, output) {
                output.insert(0, entry(target, origin.position, 1.0), 1);
            }
        }
        SkillTargeting::Chain {
            range,
            jump_range,
            targets,
            falloff,
        } => {
            let mut from = origin.position;
            let mut multiplier = 1.0;
            for index in 0..usize::from(targets) {
                let Some(target) =
                    nearest(from, if index == 0 { range } else { jump_range }, output)
                else {
                    break;
                };
                output.insert(index, entry(target, from, multiplier), usize::from(targets));
                from = target.position;
                multiplier *= falloff;
            }
        }
        SkillTargeting::Area { radius, targets } => {
            area(
                origin,
                origin.position,
                radius,
                targets.into(),
                candidates,
                output,
            );
        }
        SkillTargeting::TargetArea {
            range,
            radius,
            targets,
        } => {
            if let Some(target) = nearest(origin.position, range, output) {
                area(
                    origin,
                    target.position,
                    radius,
                    targets.into(),
                    candidates,
                    output,
                );
            }
        }
    }
}

fn query(origin: &CastOrigin, center: Vec2, range: f32) -> TargetQuery {
    TargetQuery {
        origin: center,
        range,
        allegiance: Some(origin.allegiance),
        priority: TargetPriority::Nearest,
    }
}
fn area(
    origin: &CastOrigin,
    center: Vec2,
    radius: f32,
    limit: usize,
    candidates: &[TargetCandidate<Entity>],
    output: &mut SkillTargets,
) {
    output.center = Some(center);
    let query = query(origin, center, radius);
    for candidate in candidates {
        if candidate.id == origin.actor || output.iter().any(|t| t.entity == candidate.id) {
            continue;
        }
        let Some(target) = select_target(&query, [*candidate], |_, _| true) else {
            continue;
        };
        let distance = center.distance_squared(target.position);
        let index = output.entries[..output.len]
            .binary_search_by(|entry| {
                let hit = entry.as_ref().expect("occupied selection slot");
                center
                    .distance_squared(hit.position)
                    .total_cmp(&distance)
                    .then(hit.stable_id.cmp(&target.stable_id))
                    .then(hit.entity.cmp(&target.id))
            })
            .unwrap_or_else(|index| index);
        output.insert(
            index,
            SkillTarget {
                entity: target.id,
                stable_id: target.stable_id,
                position: target.position,
                from: origin.position,
                multiplier: 1.0,
            },
            limit,
        );
    }
}
