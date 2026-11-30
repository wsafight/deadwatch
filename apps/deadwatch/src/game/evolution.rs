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
    .unwrap_or_else(|_| {
        // Unequipped weapons (level 0) or non-finite modifier stats must not crash a live run;
        // fall back to the raw level stats without player scaling.
        weapon
            .levels
            .get(level.saturating_sub(1) as usize)
            .or_else(|| weapon.levels.first())
            .cloned()
            .expect("validated weapon catalog has at least one level")
    })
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

    #[test]
    fn effective_level_scales_damage_with_power() {
        let catalog = WeaponCatalog::default();
        let (_, weapon) = catalog.find("pistol").unwrap();
        let base_build = PlayerBuild::default();
        let mut powered = PlayerBuild::default();
        powered.upgrade("power").unwrap();
        powered.upgrade("power").unwrap();
        let base = effective_level(weapon, 1, &base_build);
        let strong = effective_level(weapon, 1, &powered);
        assert!(
            strong.damage >= base.damage,
            "power ranks must never reduce weapon damage"
        );
    }

    #[test]
    fn effective_level_never_drops_cooldown_below_the_floor() {
        let catalog = WeaponCatalog::default();
        let build = PlayerBuild::default();
        for weapon in catalog.weapons.iter() {
            for level in 1..=weapon.levels.len() as u32 {
                let effective = effective_level(weapon, level, &build);
                assert!(
                    effective.cooldown >= 0.08 - 0.0001,
                    "{} level {} cooldown {} below floor",
                    weapon.id.as_str(),
                    level,
                    effective.cooldown
                );
                assert!(effective.damage.is_finite() && effective.damage >= 0.0);
            }
        }
    }

    #[test]
    fn elemental_synergy_needs_nova_and_blades_at_level_two() {
        let catalog = WeaponCatalog::default();
        let mut arsenal = Arsenal::new(&catalog);
        assert!(!elemental_synergy(&arsenal, &catalog));
        for id in ["nova", "blades"] {
            while arsenal
                .0
                .equip_or_upgrade(id.parse().unwrap(), 8)
                .is_ok()
            {}
        }
        assert!(elemental_synergy(&arsenal, &catalog));
    }

    #[test]
    fn effective_level_never_panics_at_level_zero() {
        let catalog = WeaponCatalog::default();
        let build = PlayerBuild::default();
        for weapon in catalog.weapons.iter() {
            let level = effective_level(weapon, 0, &build);
            assert!(level.damage.is_finite());
        }
    }
}
