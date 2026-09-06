use bevy::prelude::*;
use survivors_core::{Allegiance, ValidationError, validate_range};

#[derive(Clone, Copy, Default)]
pub enum TargetPriority {
    #[default]
    Nearest,
    LowestHealth,
}
pub struct TargetQuery {
    pub origin: Vec2,
    pub range: f32,
    pub allegiance: Option<Allegiance>,
    pub priority: TargetPriority,
}
impl TargetQuery {
    pub fn validate(&self) -> Result<(), ValidationError> {
        if !self.origin.is_finite() {
            return Err(ValidationError::new("target.origin", "must be finite"));
        }
        validate_range("target.range", self.range, 0.0..=f32::MAX.sqrt())
    }
}
#[derive(Clone, Copy)]
pub struct TargetCandidate<K> {
    pub id: K,
    pub stable_id: u64,
    pub position: Vec2,
    pub health: f32,
    pub allegiance: Option<Allegiance>,
}
/// Feed candidates from the host's spatial index. Visibility is evaluated after cheap filters.
/// Stable IDs determine ties; use the same IDs in replay snapshots.
pub fn select_target<K: Copy + Ord>(
    query: &TargetQuery,
    candidates: impl IntoIterator<Item = TargetCandidate<K>>,
    mut visible: impl FnMut(Vec2, Vec2) -> bool,
) -> Option<TargetCandidate<K>> {
    if query.validate().is_err() {
        return None;
    }
    candidates
        .into_iter()
        .filter_map(|candidate| {
            let distance = query.origin.distance_squared(candidate.position);
            if !candidate.health.is_finite()
                || candidate.health <= 0.0
                || !distance.is_finite()
                || distance > query.range * query.range
                || query.allegiance.is_some_and(|source| {
                    candidate
                        .allegiance
                        .is_none_or(|target| !source.can_damage(target))
                })
                || !visible(query.origin, candidate.position)
            {
                return None;
            }
            let score = match query.priority {
                TargetPriority::Nearest => distance,
                TargetPriority::LowestHealth => candidate.health,
            };
            Some((candidate, score, distance))
        })
        .min_by(|(a, score_a, distance_a), (b, score_b, distance_b)| {
            score_a
                .total_cmp(score_b)
                .then(distance_a.total_cmp(distance_b))
                .then(a.stable_id.cmp(&b.stable_id))
                .then(a.id.cmp(&b.id))
        })
        .map(|(candidate, _, _)| candidate)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selection_filters_allies_dead_hidden_and_breaks_ties_stably() {
        let friend = Allegiance {
            team: 1,
            hostile_to: 2,
        };
        let enemy = Allegiance {
            team: 2,
            hostile_to: 1,
        };
        let query = TargetQuery {
            origin: Vec2::ZERO,
            range: 10.0,
            allegiance: Some(friend),
            priority: TargetPriority::Nearest,
        };
        let candidates = [
            (1, friend, 1.0),
            (2, enemy, 0.0),
            (3, enemy, 5.0),
            (4, enemy, 5.0),
        ]
        .map(|(id, allegiance, health)| TargetCandidate {
            id,
            stable_id: id as u64,
            position: Vec2::X,
            health,
            allegiance: Some(allegiance),
        });
        assert_eq!(
            select_target(&query, candidates.into_iter().rev(), |_, _| true)
                .unwrap()
                .id,
            3
        );
        assert!(select_target(&query, candidates, |_, _| false).is_none());
    }
}
