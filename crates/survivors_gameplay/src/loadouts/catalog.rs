use super::Evolution;
use crate::{
    content::ContentId,
    weapons::{WeaponBehavior, WeaponLevel},
};
use bevy::prelude::Resource;
use serde::{Deserialize, Serialize};

#[derive(Resource, Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WeaponCatalog {
    pub slots: usize,
    pub max_projectiles: usize,
    pub initial: Vec<String>,
    pub weapons: Vec<WeaponDefinition>,
}
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WeaponDefinition {
    pub id: String,
    pub name: String,
    pub behavior: WeaponBehavior,
    pub levels: Vec<WeaponLevel>,
    #[serde(default)]
    pub evolution: Option<Evolution>,
}
impl WeaponCatalog {
    pub fn find(&self, id: &str) -> Option<(usize, &WeaponDefinition)> {
        self.weapons
            .iter()
            .enumerate()
            .find(|(_, weapon)| weapon.id == id)
    }
    pub fn validate(&self) -> Result<(), String> {
        if !(1..=64).contains(&self.slots)
            || !(1..=4096).contains(&self.max_projectiles)
            || self.initial.len() > self.slots
            || self.initial.is_empty()
            || self.weapons.len() > 1024
        {
            return Err("invalid loadout slots, catalog size or projectile budget".into());
        }
        let mut ids = std::collections::BTreeSet::new();
        for weapon in &self.weapons {
            if let Some(evolution) = &weapon.evolution {
                evolution.validate()?;
            }
            ContentId::new(weapon.id.clone())?;
            if !ids.insert(&weapon.id)
                || weapon.name.trim().is_empty()
                || weapon.name.len() > 256
                || weapon.levels.is_empty()
                || weapon.levels.len() > 100
            {
                return Err(format!("invalid or duplicate weapon: {}", weapon.id));
            }
            for level in &weapon.levels {
                if !positive(level.damage)
                    || !positive(level.cooldown)
                    || !(1..=16).contains(&level.count)
                    || (matches!(weapon.behavior, WeaponBehavior::Projectile(_))
                        && level.count as usize > self.max_projectiles)
                {
                    return Err(format!("invalid level for {}", weapon.id));
                }
            }
            let valid = match &weapon.behavior {
                WeaponBehavior::Projectile(d) => {
                    [d.radius, d.speed, d.lifetime, d.range]
                        .into_iter()
                        .all(positive)
                        && d.spread.is_finite()
                        && (0.0..=std::f32::consts::TAU).contains(&d.spread)
                }
                WeaponBehavior::Orbital(d) => {
                    positive(d.radius) && positive(d.orbit_radius) && d.angular_speed.is_finite()
                }
            };
            if !valid {
                return Err(format!("invalid behavior for {}", weapon.id));
            }
        }
        let mut initial = std::collections::BTreeSet::new();
        for id in &self.initial {
            if !ids.contains(id) || !initial.insert(id) {
                return Err(format!("unknown or duplicate initial weapon: {id}"));
            }
        }
        Ok(())
    }
    /// Copy only per-run-compatible values. Hosts validate the resulting merged catalog.
    pub fn apply_live_values(&mut self, next: &Self) {
        self.max_projectiles = next.max_projectiles;
        for current in &mut self.weapons {
            let Some((_, updated)) = next.find(&current.id) else {
                continue;
            };
            match (&mut current.behavior, &updated.behavior) {
                (WeaponBehavior::Projectile(current), WeaponBehavior::Projectile(updated)) => {
                    current.speed = updated.speed;
                    current.lifetime = updated.lifetime;
                    current.range = updated.range;
                    current.spread = updated.spread;
                }
                (WeaponBehavior::Orbital(current), WeaponBehavior::Orbital(updated)) => {
                    current.angular_speed = updated.angular_speed;
                    current.orbit_radius = updated.orbit_radius;
                }
                _ => continue,
            }
            current.name.clone_from(&updated.name);
            if current.levels.len() == updated.levels.len() {
                current.levels.clone_from(&updated.levels);
            }
        }
    }
}
fn positive(value: f32) -> bool {
    value.is_finite() && value > 0.0 && value <= 1_000_000.0
}
