use super::{Arsenal, RunRng, WeaponCatalog, framework::FrameworkConfig};
use bevy::prelude::*;
use survivors_gameplay::{
    builds::{BuildState, UpgradeChoice},
    content::ModifierDefinition,
};

pub use survivors_gameplay::builds::{
    UpgradeChoice as UpgradeKind, UpgradeOffer as UpgradeChoices,
};

#[derive(Resource, Debug, Deref, DerefMut)]
pub struct PlayerBuild(pub BuildState);
impl Default for PlayerBuild {
    fn default() -> Self {
        Self::new(&FrameworkConfig::default(), &[]).expect("valid default build")
    }
}
impl PlayerBuild {
    pub fn new(config: &FrameworkConfig, effects: &[ModifierDefinition]) -> Result<Self, String> {
        BuildState::new(config.builds.clone(), effects).map(Self)
    }
    pub fn stat(&self, id: &str) -> f32 {
        self.value(id).expect("validated game attribute")
    }
}

pub fn roll_choices(
    choices: &mut UpgradeChoices,
    build: &PlayerBuild,
    arsenal: &Arsenal,
    catalog: &WeaponCatalog,
    rng: &mut RunRng,
) {
    let passives = build
        .catalog()
        .upgrades
        .iter()
        .filter(|u| build.available(u.id.as_str()))
        .map(|u| UpgradeChoice::Passive(u.id.clone()));
    let weapons = catalog
        .weapons
        .iter()
        .filter(|w| arsenal.0.can_upgrade(&w.id, w.levels.len() as u32))
        .map(|w| UpgradeChoice::Weapon(w.id.parse().expect("validated weapon ID")));
    choices
        .roll(passives.chain(weapons), 3, rng)
        .expect("bounded game upgrade offer");
}

#[derive(Resource, Default)]
pub struct PendingLevelUps(pub u32);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn default_build_preserves_passive_values_and_caps() {
        let mut build = PlayerBuild::default();
        build.upgrade("power").unwrap();
        build.upgrade("haste").unwrap();
        assert_eq!(build.stat("damage"), 6.0);
        assert!((build.stat("cooldown") - 0.88).abs() < 0.0001);
        for _ in 0..4 {
            build.upgrade("multishot").unwrap();
        }
        assert!(!build.available("multishot"));
    }
    #[test]
    fn choices_are_unique_and_skip_maxed_upgrades() {
        let mut build = PlayerBuild::default();
        for _ in 0..4 {
            build.upgrade("multishot").unwrap();
        }
        let catalog = WeaponCatalog::default();
        let arsenal = Arsenal::new(&catalog);
        let mut choices = UpgradeChoices::default();
        roll_choices(
            &mut choices,
            &build,
            &arsenal,
            &catalog,
            &mut RunRng::new(4),
        );
        assert_eq!(choices.options().len(), 3);
        assert!(
            !choices
                .options()
                .contains(&UpgradeChoice::Passive("multishot".parse().unwrap()))
        );
    }
}
