use bevy::prelude::*;

#[derive(Component)]
pub struct RunEntity;
#[derive(Component)]
pub struct Player;
#[derive(Component, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SimId(pub u64);
#[derive(Resource, Default)]
pub struct RunIds(pub u64);
impl RunIds {
    pub fn reset(&mut self) {
        self.0 = 0;
    }
    pub fn allocate(&mut self) -> Result<SimId, &'static str> {
        self.0 = self.0.checked_add(1).ok_or("simulation ID exhausted")?;
        Ok(SimId(self.0))
    }
}

#[derive(Component)]
pub struct Projectile {
    pub damage: f32,
    pub weapon: usize,
    pub pierce: u32,
}
#[derive(Component)]
pub struct OrbitingWeapon {
    pub weapon: usize,
    pub slot: u32,
    pub count: u32,
    pub angle: f32,
    pub angular_speed: f32,
    pub orbit_radius: f32,
    pub damage: f32,
    pub hit_cooldown: f32,
}
#[derive(Component, Default)]
pub struct OrbitalHitCooldown {
    pub weapons: Vec<(usize, f32)>,
}
#[derive(Component)]
pub struct ExperienceGem {
    pub value: u64,
}
#[derive(Component)]
pub struct HealingPickup {
    pub amount: f32,
}
#[derive(Component)]
pub struct GoldPickup {
    pub value: u64,
}
#[derive(Component, Default)]
pub struct PickupAge(pub f32);
#[derive(Resource, Default)]
pub struct OverflowExperience(pub u64);
#[derive(Resource, Default)]
pub struct OverflowGold(pub u64);
#[derive(Component, Default)]
pub struct InactiveEnemy;
#[derive(Component, Default)]
pub struct InactiveProjectile;
#[derive(Component, Default)]
pub struct InactiveExperienceGem;
#[derive(Component, Default)]
pub struct InactiveHealingPickup;
#[derive(Component, Default)]
pub struct InactiveGoldPickup;
#[derive(Component, Default)]
pub struct Invulnerability {
    pub remaining: f32,
}
pub fn tick_invulnerability(time: Res<Time<Fixed>>, mut entities: Query<&mut Invulnerability>) {
    let delta = time.delta_secs();
    if !delta.is_finite() || delta < 0.0 {
        return;
    }
    for mut invulnerability in &mut entities {
        invulnerability.remaining = (invulnerability.remaining - delta).max(0.0);
    }
}

/// Simulation-produced feedback; consumers choose visual/audio representation.
#[derive(Message)]
pub struct HitFeedback {
    pub position: Vec2,
    pub amount: f32,
    pub critical: bool,
    pub player: bool,
}

/// Emitted only after an actual volley has been accepted by the projectile budget.
#[derive(Message)]
pub struct WeaponFired {
    pub position: Vec2,
    pub direction: Vec2,
}

/// A durable event position survives recycling the defeated actor in the same tick.
#[derive(Message)]
pub struct ActorDefeated {
    pub position: Vec2,
    pub importance: u8,
}
