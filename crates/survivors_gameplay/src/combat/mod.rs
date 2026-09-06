//! Authorized hit resolution. Hosts own ordering, random samples and game-specific modifiers.
mod barrier;
#[cfg(test)]
mod tests;

pub use barrier::Barrier;
use bevy::prelude::*;
use survivors_core::{Allegiance, DamagePacket, Defense, EffectSpec, Effects, Health};

#[derive(Component)]
pub struct Combatant<K: Send + Sync + 'static> {
    pub defense: Defense,
    pub effects: Effects<K>,
    pub impulse: Vec2,
}
impl<K: Send + Sync + 'static> Default for Combatant<K> {
    fn default() -> Self {
        Self {
            defense: Defense::default(),
            effects: Effects::default(),
            impulse: Vec2::ZERO,
        }
    }
}

/// Preserve the owner/tag in delayed attacks and damage-over-time requests for attribution.
#[derive(Debug, Clone, Copy)]
pub struct HitSource<S> {
    pub owner: Option<Entity>,
    pub allegiance: Allegiance,
    pub tag: S,
}
pub struct HitTarget<'a, K: Send + Sync + 'static> {
    pub entity: Entity,
    pub allegiance: Allegiance,
    pub health: &'a mut Health,
    pub combatant: &'a mut Combatant<K>,
    pub barrier: Option<&'a mut Barrier>,
}
pub struct CombatImpact<K> {
    pub damage: DamagePacket,
    /// Applied only when health is damaged, including on the fatal hit.
    pub effect: Option<EffectSpec<K>>,
    pub impulse: Vec2,
    pub maximum_impulse: f32,
}
/// Shield-only hits are observable without masquerading as health damage or a kill.
#[derive(Debug, Clone, Copy)]
pub struct HitResolution<S> {
    pub target: Entity,
    pub source: HitSource<S>,
    pub amount: f32,
    pub absorbed: f32,
    pub critical: bool,
    pub fatal: bool,
}

/// Order: validate -> authorize -> defense/critical -> barrier -> health -> effect/impulse.
/// Rejected inputs never mutate state. Dead, friendly and self hits return `Ok(None)`.
/// Hosts emit damage/kill events only when `amount > 0`; `fatal` occurs once per life.
pub fn resolve_hit<K: Copy + PartialEq + Send + Sync + 'static, S>(
    target: HitTarget<'_, K>,
    source: HitSource<S>,
    impact: CombatImpact<K>,
    roll: f32,
) -> Result<Option<HitResolution<S>>, &'static str> {
    let packet = impact.damage;
    if ![
        packet.amount,
        packet.critical_chance,
        packet.critical_multiplier,
        target.combatant.defense.armor,
        target.combatant.defense.fire_resistance,
        target.health.current,
        target.health.max,
        impact.maximum_impulse,
    ]
    .into_iter()
    .all(f32::is_finite)
        || packet.amount <= 0.0
        || !(0.0..1.0).contains(&roll)
        || !(0.0..=f32::MAX.sqrt()).contains(&impact.maximum_impulse)
        || !impact.impulse.is_finite()
        || !target.combatant.impulse.is_finite()
        || !(target.combatant.impulse + impact.impulse)
            .length_squared()
            .is_finite()
    {
        return Err("invalid combat impact or target");
    }
    if let Some(effect) = &impact.effect {
        effect.validate()?;
    }
    if target.health.current <= 0.0
        || target.health.max <= 0.0
        || source.owner == Some(target.entity)
        || !source.allegiance.can_damage(target.allegiance)
    {
        return Ok(None);
    }
    let outcome = packet.resolve(target.combatant.defense, roll);
    let remaining = target
        .barrier
        .map_or(outcome.amount, |barrier| barrier.absorb(outcome.amount));
    let absorbed = outcome.amount - remaining;
    let amount = target.health.damage(remaining);
    if amount <= 0.0 && absorbed <= 0.0 {
        return Ok(None);
    }
    if amount > 0.0 {
        if let Some(effect) = impact.effect {
            // Validation above is identical to Effects::apply and precedes all mutations.
            target.combatant.effects.apply(effect)?;
        }
        if impact.impulse != Vec2::ZERO {
            target.combatant.impulse = (target.combatant.impulse + impact.impulse)
                .clamp_length_max(impact.maximum_impulse);
        }
    }
    Ok(Some(HitResolution {
        target: target.entity,
        source,
        amount,
        absorbed,
        critical: outcome.critical,
        fatal: amount > 0.0 && target.health.current <= 0.0,
    }))
}
