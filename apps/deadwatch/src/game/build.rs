use super::{Arsenal, WeaponCatalog, framework::FrameworkConfig};
use bevy::prelude::*;
use survivors_gameplay::{
    builds::{BuildState, UpgradeChoice},
    content::ModifierDefinition,
};

pub use survivors_gameplay::builds::{
    UpgradeChoice as UpgradeKind, UpgradeOffer as UpgradeChoices,
};

#[derive(Resource, Debug, Deref, DerefMut)]
pub struct PlayerBuild {
    #[deref]
    pub state: BuildState,
    pub skills: survivors_gameplay::skills::SkillCatalog,
}
impl Default for PlayerBuild {
    fn default() -> Self {
        Self::new(&FrameworkConfig::default(), &[]).expect("valid default build")
    }
}
impl PlayerBuild {
    pub fn new(config: &FrameworkConfig, effects: &[ModifierDefinition]) -> Result<Self, String> {
        config.skills.validate()?;
        BuildState::new(config.builds.clone(), effects).map(|state| Self {
            state,
            skills: config.skills.clone(),
        })
    }
    pub fn stat(&self, id: &str) -> f32 {
        self.value(id).unwrap_or_else(|| {
            warn!("missing validated game attribute `{id}`, defaulting to 0.0");
            0.0
        })
    }
}

mod offers;
pub use offers::{RunKit, roll_choices};

#[derive(Resource, Default)]
pub struct PendingLevelUps(pub u32);

#[cfg(test)]
mod tests {
    use super::super::RunRng;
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
        let framework = FrameworkConfig::default();
        roll_choices(
            &mut choices,
            &build,
            &arsenal,
            &catalog,
            &mut RunRng::new(4),
            &framework,
            &RunKit::default(),
            &survivors_gameplay::builds::AugmentState::default(),
            &[],
        );
        assert_eq!(choices.options().len(), 3);
        assert!(
            !choices
                .options()
                .contains(&UpgradeChoice::Passive("multishot".parse().unwrap()))
        );
    }

    #[test]
    fn early_offers_include_an_offensive_skill_and_all_skill_ranks_are_reachable() {
        let mut build = PlayerBuild::default();
        let catalog = WeaponCatalog::default();
        let arsenal = Arsenal::new(&catalog);
        let mut choices = UpgradeChoices::default();
        let framework = FrameworkConfig::default();
        let kit = RunKit {
            loadout: Some("survivor".parse().unwrap()),
            ..Default::default()
        };
        let augments = survivors_gameplay::builds::AugmentState::default();
        for seed in 0..64 {
            roll_choices(
                &mut choices,
                &build,
                &arsenal,
                &catalog,
                &mut RunRng::new(seed),
                &framework,
                &kit,
                &augments,
                &[],
            );
            assert!(
                matches!(&choices.options()[0], UpgradeKind::Passive(id) if ["lightning", "storm", "meteor"].contains(&id.as_str()))
            );
        }
        for id in ["lightning", "storm", "meteor"] {
            for _ in 0..5 {
                build.upgrade(id).unwrap();
            }
            assert_eq!(build.rank(id), 5);
            assert!(!build.available(id));
        }
    }

    #[test]
    fn reroll_avoids_the_previous_three_when_the_pool_is_large() {
        let build = PlayerBuild::default();
        let catalog = WeaponCatalog::default();
        let arsenal = Arsenal::new(&catalog);
        let framework = FrameworkConfig::default();
        let kit = RunKit {
            loadout: Some("survivor".parse().unwrap()),
            mastery: 20,
            ..Default::default()
        };
        let mut first = UpgradeChoices::default();
        roll_choices(
            &mut first,
            &build,
            &arsenal,
            &catalog,
            &mut RunRng::new(2),
            &framework,
            &kit,
            &survivors_gameplay::builds::AugmentState::default(),
            &[],
        );
        let previous = first.options().to_vec();
        let mut second = UpgradeChoices::default();
        roll_choices(
            &mut second,
            &build,
            &arsenal,
            &catalog,
            &mut RunRng::new(3),
            &framework,
            &kit,
            &survivors_gameplay::builds::AugmentState::default(),
            &previous,
        );
        assert_eq!(second.options().len(), 3);
        assert!(second.options().iter().all(|choice| !previous.contains(choice)));
    }
}
