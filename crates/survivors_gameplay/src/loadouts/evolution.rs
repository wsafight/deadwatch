use super::WeaponDefinition;
use crate::{content::ContentId, weapons::WeaponLevel};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Evolution {
    pub name: String,
    pub passive: ContentId,
    pub rank: u32,
    pub damage_multiplier: f32,
    pub cooldown_multiplier: f32,
    pub extra_count: u32,
    #[serde(default)]
    pub pierce: u32,
    #[serde(default)]
    pub orbit_radius_bonus: f32,
    #[serde(default)]
    pub chill_bonus: f32,
    #[serde(default)]
    pub burn_zone: bool,
    #[serde(default)]
    pub qi_every: u32,
    #[serde(default)]
    pub cleave: bool,
}
impl Evolution {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.trim().is_empty()
            || self.name.len() > 256
            || !(1..=1_000_000).contains(&self.rank)
            || ![self.damage_multiplier, self.cooldown_multiplier]
                .into_iter()
                .all(|v| v.is_finite() && (0.1..=5.0).contains(&v))
            || self.extra_count > 16
        {
            return Err("invalid weapon evolution".into());
        }
        Ok(())
    }
}
pub fn evolved(
    weapon: &WeaponDefinition,
    level: u32,
    rank: impl Fn(&ContentId) -> u32,
) -> Option<&Evolution> {
    weapon
        .evolution
        .as_ref()
        .filter(|e| level as usize == weapon.levels.len() && rank(&e.passive) >= e.rank)
}
#[derive(Debug, Clone, Copy)]
pub struct WeaponModifiers {
    pub damage: f32,
    pub cooldown: f32,
    pub minimum_cooldown: f32,
    pub maximum_count: u32,
}
pub fn effective_level(
    weapon: &WeaponDefinition,
    level: u32,
    modifiers: WeaponModifiers,
    rank: impl Fn(&ContentId) -> u32,
) -> Result<WeaponLevel, String> {
    if !modifiers.damage.is_finite()
        || !modifiers.cooldown.is_finite()
        || modifiers.cooldown <= 0.0
        || !modifiers.minimum_cooldown.is_finite()
        || modifiers.minimum_cooldown <= 0.0
        || !(1..=16).contains(&modifiers.maximum_count)
    {
        return Err("invalid effective weapon modifiers".into());
    }
    let mut stats = weapon
        .levels
        .get(level.checked_sub(1).ok_or("weapon is not equipped")? as usize)
        .ok_or("unknown weapon level")?
        .clone();
    if !stats.damage.is_finite()
        || stats.damage <= 0.0
        || !stats.cooldown.is_finite()
        || stats.cooldown <= 0.0
        || !(1..=16).contains(&stats.count)
    {
        return Err("invalid base weapon level".into());
    }
    stats.damage += modifiers.damage;
    stats.cooldown = (stats.cooldown * modifiers.cooldown).max(modifiers.minimum_cooldown);
    if let Some(evolution) = evolved(weapon, level, rank) {
        evolution.validate()?;
        stats.damage *= evolution.damage_multiplier;
        stats.cooldown =
            (stats.cooldown * evolution.cooldown_multiplier).max(modifiers.minimum_cooldown);
        stats.count = stats.count.saturating_add(evolution.extra_count);
    }
    stats.count = stats.count.min(modifiers.maximum_count);
    if !stats.damage.is_finite() || stats.damage <= 0.0 || !stats.cooldown.is_finite() {
        return Err("effective weapon stats overflowed".into());
    }
    Ok(stats)
}
