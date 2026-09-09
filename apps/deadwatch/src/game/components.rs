use bevy::prelude::*;
pub use survivors_core::{Collider, Facing, Health, Lifetime, Velocity, WorldPosition};

pub use survivors_gameplay::{
    ExperienceGem, GoldPickup, HealingPickup, InactiveEnemy, InactiveExperienceGem,
    InactiveGoldPickup, InactiveHealingPickup, InactiveProjectile, Invulnerability,
    OrbitalHitCooldown, OrbitingWeapon, OverflowExperience, OverflowGold, PickupAge, Player,
    Projectile, RunEntity, tick_invulnerability,
};

#[derive(Component, Clone, Copy)]
pub struct Enemy {
    pub speed: f32,
    pub contact_damage: f32,
    pub experience: u32,
    pub kind: EnemyKind,
}

#[derive(Component)]
pub struct Elite;

#[derive(Clone, Copy)]
pub enum EnemyKind {
    Walker,
    Brute,
    Hunter,
}
