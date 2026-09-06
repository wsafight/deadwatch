use crate::spawn_pooled;
use bevy::prelude::*;

#[derive(Default, Debug, Clone, Copy)]
pub struct PoolStats {
    pub reused: u64,
    pub allocated: u64,
    pub prewarmed: u64,
    pub rejected: u64,
}
impl PoolStats {
    pub fn reuse_ratio(&self) -> Option<f64> {
        let total = self.reused as f64 + self.allocated as f64;
        (total > 0.0).then(|| self.reused as f64 / total)
    }
}
/// One batch per pool per simulation step. Active and allocation limits are independent.
pub struct PoolBatch<'a, I> {
    available: I,
    slots: usize,
    allocations: usize,
    stats: &'a mut PoolStats,
}
impl<'a, I: ExactSizeIterator<Item = Entity>> PoolBatch<'a, I> {
    pub fn new(
        available: I,
        active_slots: usize,
        new_entities: usize,
        stats: &'a mut PoolStats,
    ) -> Self {
        Self {
            available,
            slots: active_slots,
            allocations: new_entities,
            stats,
        }
    }
    pub fn can_spawn(&self, count: usize) -> bool {
        count <= self.slots && count.saturating_sub(self.available.len()) <= self.allocations
    }
    pub fn reject(&mut self, count: usize) {
        self.stats.rejected = self.stats.rejected.saturating_add(count as u64);
    }
    pub fn remaining(&self) -> usize {
        self.slots
    }
    pub fn spawn<M: Component, B: Bundle>(
        &mut self,
        commands: &mut Commands,
        bundle: B,
    ) -> Option<Entity> {
        if !self.can_spawn(1) {
            self.reject(1);
            return None;
        }
        if self.available.len() == 0 {
            self.allocations -= 1;
            self.stats.allocated = self.stats.allocated.saturating_add(1);
        } else {
            self.stats.reused = self.stats.reused.saturating_add(1);
        }
        self.slots -= 1;
        Some(spawn_pooled::<M, B>(commands, &mut self.available, bundle))
    }
}
/// Call once per pool after prior commands are flushed. The factory must return inactive-only data.
pub fn prewarm_pool<M: Component + Default, B: Bundle>(
    commands: &mut Commands,
    inactive_count: usize,
    desired: usize,
    max_new: usize,
    stats: &mut PoolStats,
    mut factory: impl FnMut() -> B,
) -> usize {
    let count = desired.saturating_sub(inactive_count).min(max_new);
    for _ in 0..count {
        commands.spawn((M::default(), factory()));
    }
    stats.prewarmed = stats.prewarmed.saturating_add(count as u64);
    count
}

#[cfg(test)]
mod tests {
    use super::*;
    #[derive(Component, Default)]
    struct Inactive;
    #[derive(Component)]
    struct Active;
    #[test]
    fn prewarming_is_bounded_and_not_counted_as_an_active_allocation() {
        let mut world = World::new();
        let mut stats = PoolStats::default();
        assert_eq!(
            prewarm_pool::<Inactive, _>(&mut world.commands(), 0, 10, 2, &mut stats, || ()),
            2
        );
        world.flush();
        assert_eq!(world.query::<&Inactive>().iter(&world).count(), 2);
        assert_eq!(stats.prewarmed, 2);
        assert_eq!(stats.allocated, 0);
        assert_eq!(stats.reuse_ratio(), None);
    }
    #[test]
    fn batch_enforces_allocation_and_active_budgets_separately() {
        let mut world = World::new();
        let pooled = world.spawn(Inactive).id();
        let mut stats = PoolStats::default();
        let mut batch = PoolBatch::new([pooled].into_iter(), 3, 1, &mut stats);
        assert!(!batch.can_spawn(3));
        assert!(batch.can_spawn(2));
        assert_eq!(
            batch.spawn::<Inactive, _>(&mut world.commands(), Active),
            Some(pooled)
        );
        assert!(
            batch
                .spawn::<Inactive, _>(&mut world.commands(), Active)
                .is_some()
        );
        assert!(
            batch
                .spawn::<Inactive, _>(&mut world.commands(), Active)
                .is_none()
        );
        assert_eq!(stats.reused, 1);
        assert_eq!(stats.allocated, 1);
        assert_eq!(stats.rejected, 1);
        world.flush();
        assert!(world.get::<Inactive>(pooled).is_none());
    }
}
