use bevy::prelude::*;

#[derive(Component, Debug, Default, Clone, Copy)]
pub struct Barrier {
    current: f32,
    capacity: f32,
}
impl Barrier {
    pub fn current(&self) -> f32 {
        self.current
    }
    pub fn capacity(&self) -> f32 {
        self.capacity
    }
    pub fn configure(&mut self, capacity: f32) {
        if capacity.is_finite() && (0.0..=10000.0).contains(&capacity) {
            self.capacity = capacity;
            self.current = self.current.min(capacity);
        }
    }
    pub fn refill(&mut self) -> bool {
        let changed = self.current < self.capacity;
        self.current = self.capacity;
        changed
    }
    /// Return unabsorbed, post-defense damage. Never heals or modifies health.
    pub fn absorb(&mut self, amount: f32) -> f32 {
        if !amount.is_finite() || amount <= 0.0 {
            return 0.0;
        }
        let absorbed = amount.min(self.current);
        self.current -= absorbed;
        amount - absorbed
    }
}
