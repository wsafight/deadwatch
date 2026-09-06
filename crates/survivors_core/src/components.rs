use bevy::prelude::*;

#[derive(Component, Default)]
pub struct Velocity(pub Vec2);

#[derive(Component, Default, Debug, Clone, Copy)]
pub struct WorldPosition(pub Vec2);

#[derive(Component, Debug, Clone, Copy)]
pub struct Facing(pub Vec2);

impl Default for Facing {
    fn default() -> Self {
        Self(Vec2::X)
    }
}

#[derive(Component)]
pub struct Collider {
    pub radius: f32,
}

#[derive(Component)]
pub struct Health {
    pub current: f32,
    pub max: f32,
}

impl Health {
    pub fn new(max: f32) -> Self {
        let max = if max.is_finite() { max.max(0.0) } else { 0.0 };
        Self { current: max, max }
    }

    pub fn heal(&mut self, amount: f32) -> f32 {
        if !amount.is_finite() || amount <= 0.0 {
            return 0.0;
        }
        self.normalize();
        let applied = amount.max(0.0).min((self.max - self.current).max(0.0));
        self.current += applied;
        applied
    }

    pub fn damage(&mut self, amount: f32) -> f32 {
        if !amount.is_finite() || amount <= 0.0 {
            return 0.0;
        }
        self.normalize();
        let applied = amount.max(0.0).min(self.current.max(0.0));
        self.current = (self.current - applied).max(0.0);
        applied
    }

    fn normalize(&mut self) {
        self.max = if self.max.is_finite() {
            self.max.max(0.0)
        } else {
            0.0
        };
        self.current = if self.current.is_finite() {
            self.current.clamp(0.0, self.max)
        } else {
            0.0
        };
    }
}

#[derive(Component)]
pub struct Lifetime {
    pub remaining: f32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn health_rejects_invalid_amounts_and_clamps_effective_changes() {
        let mut health = Health::new(100.0);
        for amount in [f32::NAN, f32::INFINITY, -10.0, 0.0] {
            assert_eq!(health.damage(amount), 0.0);
            assert_eq!(health.heal(amount), 0.0);
        }
        assert_eq!(health.damage(200.0), 100.0);
        assert_eq!(health.damage(10.0), 0.0);
        assert_eq!(health.heal(150.0), 100.0);
        assert_eq!(health.heal(10.0), 0.0);
    }

    #[test]
    fn invalid_initial_health_is_empty_and_public_mutations_are_normalized() {
        for max in [f32::NAN, f32::INFINITY, -1.0] {
            let health = Health::new(max);
            assert_eq!(health.current, 0.0);
            assert_eq!(health.max, 0.0);
        }
        let mut health = Health {
            current: 200.0,
            max: 100.0,
        };
        assert_eq!(health.damage(10.0), 10.0);
        assert_eq!(health.current, 90.0);
    }
}
