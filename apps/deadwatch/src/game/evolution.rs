use super::{Arsenal, PlayerBuild, WeaponCatalog, WeaponDefinition, WeaponLevel};
pub use survivors_gameplay::loadouts::Evolution;
use survivors_gameplay::loadouts::{self, WeaponModifiers};

pub fn evolved<'a>(
    weapon: &'a WeaponDefinition,
    level: u32,
    build: &PlayerBuild,
) -> Option<&'a Evolution> {
    loadouts::evolved(weapon, level, |id| build.rank(id.as_str()))
}
pub fn effective_level(weapon: &WeaponDefinition, level: u32, build: &PlayerBuild) -> WeaponLevel {
    loadouts::effective_level(
        weapon,
        level,
        WeaponModifiers {
            damage: build.stat("damage"),
            cooldown: build.stat("cooldown"),
            minimum_cooldown: 0.08,
            maximum_count: 16,
        },
        |id| build.rank(id.as_str()),
    )
    .expect("validated effective weapon parameters")
}
#[allow(dead_code)]
pub fn elemental_synergy(arsenal: &Arsenal, catalog: &WeaponCatalog) -> bool {
    ["nova", "blades"].iter().all(|id| {
        catalog
            .find(id)
            .is_some_and(|(_, weapon)| arsenal.level(weapon) >= 2)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn evolution_requires_max_weapon_and_matching_passive() {
        let catalog = WeaponCatalog::default();
        let (_, weapon) = catalog.find("pistol").unwrap();
        let mut build = PlayerBuild::default();
        assert!(evolved(weapon, 4, &build).is_none());
        build.upgrade("power").unwrap();
        build.upgrade("power").unwrap();
        assert!(evolved(weapon, 3, &build).is_none());
        assert!(evolved(weapon, 4, &build).is_some());
    }
}
