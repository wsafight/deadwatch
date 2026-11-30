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

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum EnemyKind {
    Walker,
    Brute,
    Hunter,
    Ranged,
    Exploder,
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum EliteAffix {
    Armored,
    Swift,
    Volatile,
    Commander,
}

#[derive(Component, Default)]
pub struct EnemyAction {
    pub timer: f32,
    pub phase: u8,
}

/// Marks an exploder whose fuse is burning (phase 1), so the detonation
/// system only scans enemies actually counting down instead of every enemy.
#[derive(Component)]
pub struct Detonating;


#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum EnemyBoltKind {
    #[default]
    ArcaneSpear,
    BossCursedOrb,
    BossSpiralOrb,
}

#[derive(Component)]
pub struct EnemyBolt {
    pub damage: f32,
    pub kind: EnemyBoltKind,
}

#[derive(Component)]
pub struct CorpseBlock {
    pub remaining: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AltarKind {
    Healing,
    Overdrive,
    Greed,
}

#[derive(Component, Clone, Copy)]
pub struct WorldAltar {
    pub kind: AltarKind,
    pub value: f32,
}
