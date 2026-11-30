//! Reusable autonomous summon primitives: homing detonating minions and timed auto-turrets.

use bevy::prelude::*;

/// Autonomous minion that seeks nearby targets and detonates on contact or expiry.
#[derive(Component, Debug, Clone, Copy)]
pub struct HomingMinion {
    pub remaining: f32,
    pub speed: f32,
    pub seek_radius: f32,
    pub contact_radius: f32,
    pub blast_radius: f32,
    pub blast_damage: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MinionStep {
    Move(Vec2),
    Detonate,
}

impl HomingMinion {
    pub fn step(&mut self, origin: Vec2, nearest_target: Option<Vec2>, dt: f32) -> MinionStep {
        self.remaining -= dt;
        if self.remaining <= 0.0 {
            return MinionStep::Detonate;
        }
        let Some(target) = nearest_target else {
            return MinionStep::Move(Vec2::ZERO);
        };
        let delta = target - origin;
        if delta.length_squared() <= self.contact_radius * self.contact_radius {
            return MinionStep::Detonate;
        }
        MinionStep::Move(delta.normalize_or_zero() * self.speed * dt)
    }
}

/// Autonomous timed turret that fires periodically and supports temporary overclocking.
#[derive(Component, Debug, Clone, Copy)]
pub struct AutoTurret {
    pub remaining: f32,
    pub fire_timer: f32,
    pub fire_interval: f32,
    pub overclock: f32,
    pub range: f32,
    pub damage: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TurretStep {
    Expired,
    Waiting,
    ReadyToFire { damage: f32 },
}

impl AutoTurret {
    pub fn step(&mut self, dt: f32) -> TurretStep {
        self.remaining -= dt;
        if self.remaining <= 0.0 {
            return TurretStep::Expired;
        }
        self.overclock = (self.overclock - dt).max(0.0);
        let rate = if self.overclock > 0.0 { 2.0 } else { 1.0 };
        self.fire_timer -= dt * rate;
        if self.fire_timer > 0.0 {
            return TurretStep::Waiting;
        }
        let damage = if self.overclock > 0.0 {
            self.damage * 1.35
        } else {
            self.damage
        };
        TurretStep::ReadyToFire { damage }
    }

    pub fn consume_shot(&mut self) {
        self.fire_timer = self.fire_interval;
    }

    pub fn retry_soon(&mut self) {
        self.fire_timer = 0.12;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn homing_minion_moves_then_detonates_on_contact_or_expiry() {
        let mut m = HomingMinion {
            remaining: 2.0,
            speed: 100.0,
            seek_radius: 300.0,
            contact_radius: 20.0,
            blast_radius: 100.0,
            blast_damage: 50.0,
        };
        assert_eq!(
            m.step(Vec2::ZERO, Some(Vec2::new(100.0, 0.0)), 0.5),
            MinionStep::Move(Vec2::new(50.0, 0.0))
        );
        assert_eq!(
            m.step(Vec2::ZERO, Some(Vec2::new(10.0, 0.0)), 0.1),
            MinionStep::Detonate
        );
    }

    #[test]
    fn auto_turret_overclock_doubles_cadence_and_boosts_damage() {
        let mut t = AutoTurret {
            remaining: 5.0,
            fire_timer: 0.6,
            fire_interval: 0.6,
            overclock: 2.0,
            range: 300.0,
            damage: 20.0,
        };
        assert_eq!(t.step(0.35), TurretStep::ReadyToFire { damage: 27.0 });
        t.consume_shot();
        assert_eq!(t.step(0.1), TurretStep::Waiting);
        assert_eq!(t.step(6.0), TurretStep::Expired);
    }
}
