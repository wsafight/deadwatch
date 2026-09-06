//! Weapon catalogs, slot ownership and recipe mechanics without host content.
mod catalog;
mod evolution;
use bevy::prelude::*;
pub use catalog::*;
pub use evolution::*;
#[cfg(test)]
mod tests;
use survivors_core::WeaponSlots;

#[derive(Resource, Debug, Deref, DerefMut)]
pub struct Arsenal(pub WeaponSlots<String>);
impl Arsenal {
    pub fn new(catalog: &WeaponCatalog) -> Result<Self, String> {
        catalog.validate()?;
        let mut slots = WeaponSlots::new(catalog.slots);
        for id in &catalog.initial {
            let (_, definition) = catalog.find(id).ok_or("unknown initial weapon")?;
            slots
                .equip_or_upgrade(id.clone(), definition.levels.len() as u32)
                .map_err(|error| format!("invalid initial loadout: {error:?}"))?;
        }
        Ok(Self(slots))
    }
    pub fn level(&self, definition: &WeaponDefinition) -> u32 {
        self.0.get(&definition.id).map_or(0, |slot| slot.level())
    }
}
