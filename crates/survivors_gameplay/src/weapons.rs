use crate::*;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;
use survivors_core::{
    Collider, Facing, Lifetime, PoolBatch, PoolStats, PreviousPosition, Velocity, WorldPosition,
    release_pooled,
};
#[cfg(test)]
mod tests;

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub enum WeaponBehavior {
    Projectile(ProjectileDefinition),
    Orbital(OrbitalDefinition),
}
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectileDefinition {
    pub pattern: ShotPattern,
    pub radius: f32,
    pub speed: f32,
    pub lifetime: f32,
    pub range: f32,
    pub spread: f32,
}
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize, Eq)]
#[serde(deny_unknown_fields)]
pub enum ShotPattern {
    Aimed,
    Radial,
}
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OrbitalDefinition {
    pub radius: f32,
    pub orbit_radius: f32,
    pub angular_speed: f32,
}
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WeaponLevel {
    pub damage: f32,
    pub cooldown: f32,
    pub count: u32,
}

pub struct ProjectileVolley<'a> {
    pub definition: &'a ProjectileDefinition,
    pub origin: Vec2,
    pub base_angle: f32,
    pub weapon: usize,
    pub count: u32,
    pub damage: f32,
    pub pierce: u32,
}
#[derive(Resource, Default)]
pub struct ProjectilePoolStats(pub PoolStats);

/// Host-neutral collision result. Hosts map this to their own damage/status policy.
#[derive(Message, Debug, Clone, Copy)]
pub struct WeaponImpact {
    pub target: Entity,
    pub amount: f32,
    pub weapon: usize,
    pub orbital: bool,
}
/// Reuse one pool iterator and one active budget across all volleys in a simulation step.
/// A volley is all-or-nothing. Targeting, effective stats and cooldown policy belong to the host.
pub fn spawn_volley(
    commands: &mut Commands,
    pooled: &mut impl ExactSizeIterator<Item = Entity>,
    budget: &mut usize,
    volley: ProjectileVolley<'_>,
) -> bool {
    let mut stats = PoolStats::default();
    let mut batch = PoolBatch::new(pooled, *budget, *budget, &mut stats);
    let spawned = spawn_volley_budgeted(commands, &mut batch, volley);
    *budget = batch.remaining();
    spawned
}
pub fn spawn_volley_budgeted(
    commands: &mut Commands,
    batch: &mut PoolBatch<'_, impl ExactSizeIterator<Item = Entity>>,
    volley: ProjectileVolley<'_>,
) -> bool {
    let p = volley.definition;
    if volley.count == 0
        || !volley.origin.is_finite()
        || !volley.base_angle.is_finite()
        || !p.spread.is_finite()
        || [p.radius, p.speed, p.lifetime, volley.damage]
            .iter()
            .any(|v| !v.is_finite() || *v <= 0.0)
    {
        return false;
    }
    if !batch.can_spawn(volley.count as usize) {
        batch.reject(volley.count as usize);
        return false;
    }
    for shot in 0..volley.count {
        let angle = match p.pattern {
            ShotPattern::Aimed => (f64::from(volley.base_angle)
                + (f64::from(shot) - f64::from(volley.count - 1) * 0.5) * f64::from(p.spread))
            .rem_euclid(std::f64::consts::TAU) as f32,
            ShotPattern::Radial => TAU * shot as f32 / volley.count as f32,
        };
        let direction = Vec2::from_angle(angle);
        batch
            .spawn::<InactiveProjectile, _>(
                commands,
                (
                    Projectile {
                        damage: volley.damage,
                        weapon: volley.weapon,
                        pierce: volley.pierce,
                    },
                    RunEntity,
                    Velocity(direction * p.speed),
                    Collider { radius: p.radius },
                    Lifetime {
                        remaining: p.lifetime,
                    },
                    WorldPosition(volley.origin),
                    Facing(direction),
                ),
            )
            .expect("volley capacity was reserved");
    }
    true
}
pub fn release_projectile(commands: &mut Commands, entity: Entity) {
    #[cfg(feature = "attacks")]
    commands.entity(entity).remove::<(
        crate::attacks::AttackSource,
        crate::attacks::TargetFilter,
        crate::attacks::HitLedger,
    )>();
    release_pooled::<
        InactiveProjectile,
        (
            Projectile,
            SimId,
            PreviousPosition,
            Velocity,
            Collider,
            Lifetime,
            Facing,
            WorldPosition,
            RunEntity,
        ),
    >(commands, entity);
}
pub fn tick_lifetimes(
    mut commands: Commands,
    time: Res<Time<Fixed>>,
    mut entities: Query<(Entity, &mut Lifetime), With<Projectile>>,
) {
    for (entity, mut lifetime) in &mut entities {
        lifetime.remaining -= time.delta_secs();
        if lifetime.remaining <= 0.0 {
            release_projectile(&mut commands, entity);
        }
    }
}
pub fn move_orbiting_weapons(
    time: Res<Time<Fixed>>,
    players: Query<&WorldPosition, (With<Player>, Without<OrbitingWeapon>)>,
    mut orbitals: Query<(&mut OrbitingWeapon, &mut WorldPosition, &mut Facing), Without<Player>>,
) {
    let Ok(player) = players.single() else {
        return;
    };
    for (mut orbital, mut position, mut facing) in &mut orbitals {
        if orbital.count == 0 {
            continue;
        }
        orbital.angle = (orbital.angle + time.delta_secs() * orbital.angular_speed).rem_euclid(TAU);
        let angle = orbital.angle + orbital.slot as f32 * TAU / orbital.count as f32;
        facing.0 = Vec2::from_angle(angle);
        position.0 = player.0 + facing.0 * orbital.orbit_radius;
    }
}
pub fn tick_orbital_hit_cooldowns(
    time: Res<Time<Fixed>>,
    mut enemies: Query<&mut OrbitalHitCooldown>,
) {
    for mut cooldown in &mut enemies {
        for (_, remaining) in &mut cooldown.weapons {
            *remaining = (*remaining - time.delta_secs()).max(0.0);
        }
    }
}
