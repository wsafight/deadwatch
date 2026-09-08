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
        Self::with_weapons(catalog, &[])
    }
    pub fn with_weapons(catalog: &WeaponCatalog, ids: &[String]) -> Result<Self, String> {
        catalog.validate()?;
        let mut slots = WeaponSlots::new(catalog.slots);
        let start = if ids.is_empty() {
            catalog.initial.as_slice()
        } else {
            ids
        };
        for id in start {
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
