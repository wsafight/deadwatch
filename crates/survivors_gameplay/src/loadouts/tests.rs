use super::*;
use crate::weapons::{OrbitalDefinition, WeaponBehavior, WeaponLevel};
fn catalog() -> WeaponCatalog {
    WeaponCatalog {
        slots: 1,
        max_projectiles: 16,
        initial: vec!["ring".into()],
        weapons: vec![WeaponDefinition {
            id: "ring".into(),
            name: "Ring".into(),
            behavior: WeaponBehavior::Orbital(OrbitalDefinition {
                radius: 4.0,
                orbit_radius: 20.0,
                angular_speed: 2.0,
            }),
            levels: vec![WeaponLevel {
                damage: 5.0,
                cooldown: 1.0,
                count: 1,
            }],
            evolution: Some(Evolution {
                name: "Ring II".into(),
                passive: "power".parse().unwrap(),
                rank: 2,
                damage_multiplier: 2.0,
                cooldown_multiplier: 0.5,
                extra_count: 1,
                pierce: 0,
                orbit_radius_bonus: 0.0,
                chill_bonus: 0.0,
                burn_zone: false,
                qi_every: 0,
                cleave: false,
            }),
        }],
    }
}
#[test]
fn recipes_use_host_rank_lookup_and_reject_unknown_levels() {
    let catalog = catalog();
    let arsenal = Arsenal::new(&catalog).unwrap();
    let weapon = &catalog.weapons[0];
    let modifiers = WeaponModifiers {
        damage: 1.0,
        cooldown: 1.0,
        minimum_cooldown: 0.1,
        maximum_count: 16,
    };
    assert_eq!(arsenal.level(weapon), 1);
    assert!(evolved(weapon, 1, |_| 1).is_none());
    let stats = effective_level(weapon, 1, modifiers, |_| 2).unwrap();
    assert_eq!(stats.damage, 12.0);
    assert_eq!(stats.count, 2);
    assert!(effective_level(weapon, 0, modifiers, |_| 2).is_err());
    assert!(effective_level(weapon, 2, modifiers, |_| 2).is_err());
}
#[test]
fn bad_catalogs_cannot_construct_partial_loadouts() {
    let mut catalog = catalog();
    catalog.initial.push("missing".into());
    assert!(Arsenal::new(&catalog).is_err());
    catalog.initial.pop();
    catalog.weapons.push(catalog.weapons[0].clone());
    assert!(catalog.validate().is_err());
}
