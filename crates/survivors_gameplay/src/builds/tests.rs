use super::*;
use crate::content::{ContentId, ModifierDefinition};
use survivors_core::RunRng;
fn id(value: &str) -> ContentId {
    value.parse().unwrap()
}
fn catalog() -> BuildCatalog {
    BuildCatalog {
        version: 1,
        attributes: vec![AttributeDefinition {
            id: id("damage"),
            base: 0.0,
            min: 0.0,
            max: 10.0,
        }],
        upgrades: vec![UpgradeDefinition {
            id: id("power"),
            name: "Power".into(),
            description: "+6".into(),
            max_rank: 10,
            effects: vec![ModifierDefinition {
                attribute: id("damage"),
                flat: 6.0,
                percent: 0.0,
                multiplier: 1.0,
            }],
            healing: 0.0,
        }],
    }
}
#[test]
fn capped_attributes_remove_ineffective_upgrades() {
    let mut state = BuildState::new(catalog(), &[]).unwrap();
    state.upgrade("power").unwrap();
    assert_eq!(state.value("damage"), Some(6.0));
    state.upgrade("power").unwrap();
    assert_eq!(state.value("damage"), Some(10.0));
    assert!(!state.available("power"));
    assert_eq!(state.rank("power"), 2);
}
#[test]
fn offers_are_unique_and_old_requests_are_rejected() {
    let choice = UpgradeChoice::Passive(id("power"));
    let mut offer = UpgradeOffer::default();
    let mut rng = RunRng::new(9);
    offer
        .roll([choice.clone(), choice.clone()], 3, &mut rng)
        .unwrap();
    assert_eq!(offer.options().len(), 1);
    let request = ChooseUpgrade {
        revision: offer.revision(),
        choice,
    };
    assert!(offer.accepts(&request));
    offer.clear().unwrap();
    assert!(!offer.accepts(&request));
}
#[test]
fn item_modifiers_are_an_independent_layer() {
    let mut state = BuildState::new(catalog(), &[]).unwrap();
    state.upgrade("power").unwrap();
    assert_eq!(state.value("damage"), Some(6.0));
    state
        .apply_item_modifiers(&[ModifierDefinition {
            attribute: id("damage"),
            flat: 4.0,
            percent: 0.0,
            multiplier: 1.0,
        }])
        .unwrap();
    assert_eq!(state.value("damage"), Some(10.0));
    state.apply_item_modifiers(&[]).unwrap();
    assert_eq!(state.value("damage"), Some(6.0));
}

#[test]
fn initial_modifiers_do_not_change_the_source_catalog() {
    let catalog = catalog();
    let modifier = ModifierDefinition {
        attribute: id("damage"),
        flat: 2.0,
        percent: 0.0,
        multiplier: 1.0,
    };
    let modified = BuildState::new(catalog.clone(), &[modifier]).unwrap();
    let plain = BuildState::new(catalog, &[]).unwrap();
    assert_eq!(modified.value("damage"), Some(2.0));
    assert_eq!(plain.value("damage"), Some(0.0));
}
#[test]
fn duplicate_candidate_streams_are_bounded_before_deduplication() {
    let mut offer = UpgradeOffer::default();
    let mut rng = RunRng::new(3);
    let choice = UpgradeChoice::Passive(id("power"));
    assert!(offer.roll(std::iter::repeat(choice), 3, &mut rng).is_err());
    assert!(offer.options().is_empty());
    assert_eq!(offer.revision(), 0);
}

#[test]
fn guaranteed_choices_remain_unique_and_invalid_requests_are_atomic() {
    let required = UpgradeChoice::Passive(id("lightning"));
    let other = UpgradeChoice::Weapon(id("pistol"));
    let mut offer = UpgradeOffer::default();
    let mut rng = RunRng::new(12);
    offer
        .roll_with_guaranteed(
            [other.clone(), required.clone(), required.clone()],
            Some(required.clone()),
            3,
            &mut rng,
        )
        .unwrap();
    assert_eq!(offer.options(), &[required.clone(), other.clone()]);
    let revision = offer.revision();
    let seed = rng.state();
    assert!(
        offer
            .roll_with_guaranteed([other], Some(required), 3, &mut rng)
            .is_err()
    );
    assert_eq!(offer.revision(), revision);
    assert_eq!(offer.options().len(), 2);
    assert_eq!(rng.state(), seed);
}
