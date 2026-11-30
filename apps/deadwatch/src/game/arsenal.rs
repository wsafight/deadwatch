use bevy::prelude::*;
pub use equipment::WeaponDefinition;
use serde::{Deserialize, Serialize};
use survivors_gameplay::loadouts as equipment;
pub use survivors_gameplay::weapons::{ShotPattern, WeaponBehavior, WeaponLevel};

#[derive(Resource, TypePath, Debug, Clone, PartialEq, Deserialize, Serialize, Deref, DerefMut)]
#[serde(transparent)]
pub struct WeaponCatalog(pub equipment::WeaponCatalog);
impl Default for WeaponCatalog {
    fn default() -> Self {
        survivors_core::parse_config(include_bytes!("../../assets/config/weapons.ron"))
            .expect("valid bundled weapon configuration")
    }
}
impl WeaponCatalog {
    pub fn validate(&self) -> Result<(), String> {
        self.0.validate()?;
        if self.slots > 4
            || self.weapons.iter().any(|w| {
                matches!(w.behavior, WeaponBehavior::Projectile(_))
                    && w.levels
                        .iter()
                        .any(|l| (l.count + 4).min(16) as usize > self.max_projectiles)
            })
        {
            return Err(
                "game HUD supports four slots; budget must accommodate the projectile bonus".into(),
            );
        }
        Ok(())
    }
}
impl survivors_core::ConfigData for WeaponCatalog {
    fn validate(&self) -> Result<(), String> {
        self.validate()
    }
}

#[derive(Resource, Debug, Deref, DerefMut)]
pub struct Arsenal(pub equipment::Arsenal);
impl FromWorld for Arsenal {
    fn from_world(world: &mut World) -> Self {
        Self::new(world.resource::<WeaponCatalog>())
    }
}
impl Arsenal {
    pub fn new(catalog: &WeaponCatalog) -> Self {
        Self::with_weapons(catalog, &[])
    }
    pub fn with_weapons(catalog: &WeaponCatalog, ids: &[String]) -> Self {
        Self(equipment::Arsenal::with_weapons(catalog, ids).expect("validated initial loadout"))
    }
}
