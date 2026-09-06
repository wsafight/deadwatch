use bevy::prelude::*;
use survivors_core::{Allegiance, ValidationError, validate_range};

#[derive(Component, Clone, Copy)]
pub struct AttackSource {
    pub owner: Entity,
    pub allegiance: Allegiance,
}
#[derive(Component, Clone, Copy)]
pub struct TargetFilter {
    pub allow_owner: bool,
    pub hostile_only: bool,
}
impl Default for TargetFilter {
    fn default() -> Self {
        Self {
            allow_owner: false,
            hostile_only: true,
        }
    }
}
impl TargetFilter {
    pub fn allows(
        self,
        source: AttackSource,
        target: Entity,
        allegiance: Option<Allegiance>,
    ) -> bool {
        (self.allow_owner || source.owner != target)
            && (!self.hostile_only
                || allegiance.is_some_and(|target| source.allegiance.can_damage(target)))
    }
}
#[derive(Clone, Copy)]
pub struct HitPolicy {
    /// Total accepted hits, including repeated hits. One means no piercing.
    pub max_hits: u32,
    /// None means once per target for the attack's lifetime.
    pub repeat_interval: Option<f32>,
    pub max_tracked_targets: usize,
}
impl Default for HitPolicy {
    fn default() -> Self {
        Self {
            max_hits: 1,
            repeat_interval: None,
            max_tracked_targets: 1,
        }
    }
}
impl HitPolicy {
    pub fn validate(&self) -> Result<(), ValidationError> {
        if self.max_hits == 0 || self.max_tracked_targets == 0 || self.max_tracked_targets > 65_536
        {
            return Err(ValidationError::new(
                "attack.hit_budget",
                "positive hit count and 1..=65536 tracked targets required",
            ));
        }
        if let Some(interval) = self.repeat_interval {
            validate_range(
                "attack.repeat_interval",
                interval,
                f32::MIN_POSITIVE..=f32::MAX,
            )?;
        }
        Ok(())
    }
}
/// Bounded per-attack history. Hosts call after collision/filtering, before emitting damage.
#[derive(Component)]
pub struct HitLedger {
    policy: HitPolicy,
    hits: u32,
    latest: f64,
    targets: Vec<(Entity, f64)>,
}
impl HitLedger {
    pub fn new(policy: HitPolicy) -> Result<Self, ValidationError> {
        policy.validate()?;
        Ok(Self {
            policy,
            hits: 0,
            latest: 0.0,
            targets: Vec::new(),
        })
    }
    pub fn exhausted(&self) -> bool {
        self.hits >= self.policy.max_hits
    }
    pub fn hits(&self) -> u32 {
        self.hits
    }
    pub fn reset(&mut self) {
        self.hits = 0;
        self.latest = 0.0;
        self.targets.clear();
    }
    pub fn try_hit(&mut self, target: Entity, simulation_seconds: f64) -> bool {
        if !simulation_seconds.is_finite() || simulation_seconds < self.latest || self.exhausted() {
            return false;
        }
        self.latest = simulation_seconds;
        let next = self
            .policy
            .repeat_interval
            .map_or(f64::INFINITY, |interval| {
                simulation_seconds + f64::from(interval)
            });
        if self.policy.repeat_interval.is_some() {
            self.targets
                .retain(|(_, until)| *until > simulation_seconds);
        }
        if self.targets.iter().any(|(id, _)| *id == target)
            || self.targets.len() >= self.policy.max_tracked_targets
        {
            return false;
        }
        self.targets.push((target, next));
        self.hits += 1;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn piercing_history_is_bounded_and_resets_for_reuse() {
        let mut world = World::new();
        let a = world.spawn_empty().id();
        let b = world.spawn_empty().id();
        let mut hits = HitLedger::new(HitPolicy {
            max_hits: 2,
            repeat_interval: Some(1.0),
            max_tracked_targets: 1,
        })
        .unwrap();
        assert!(hits.try_hit(a, 0.0));
        assert!(!hits.try_hit(a, 0.5));
        assert!(!hits.try_hit(b, 0.5));
        assert!(!hits.try_hit(b, 0.25));
        assert!(hits.try_hit(a, 1.0));
        assert!(hits.exhausted());
        hits.reset();
        assert!(hits.try_hit(b, 0.0));
        assert!(!hits.try_hit(a, f64::NAN));
    }
    #[test]
    fn source_and_allegiance_prevent_self_and_friendly_hits() {
        let mut world = World::new();
        let owner = world.spawn_empty().id();
        let other = world.spawn_empty().id();
        let ally = Allegiance {
            team: 1,
            hostile_to: 2,
        };
        let source = AttackSource {
            owner,
            allegiance: ally,
        };
        let filter = TargetFilter::default();
        assert!(!filter.allows(source, owner, Some(ally)));
        assert!(!filter.allows(source, other, Some(ally)));
        assert!(filter.allows(
            source,
            other,
            Some(Allegiance {
                team: 2,
                hostile_to: 1
            })
        ));
    }
}
