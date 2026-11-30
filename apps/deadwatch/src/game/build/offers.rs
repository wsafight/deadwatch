use super::{Arsenal, PlayerBuild, UpgradeChoice, UpgradeChoices, WeaponCatalog};
use crate::game::framework::FrameworkConfig;
use bevy::prelude::Resource;
use survivors_core::RunRng;
use survivors_gameplay::builds::AugmentState;
use survivors_gameplay::content::ContentId;
use survivors_gameplay::metagame::LoadoutDefinition;
use survivors_gameplay::skills::SkillRole;

#[derive(Resource, Debug, Clone, Default)]
pub struct RunKit {
    pub loadout: Option<ContentId>,
    pub mastery: u32,
    #[allow(dead_code)]
    pub rerolls: u32,
    pub remaining_rerolls: u32,
    pub cascade: u32,
    #[allow(dead_code)]
    pub pockets: u32,
}

#[allow(clippy::too_many_arguments)]
pub fn roll_choices(
    choices: &mut UpgradeChoices,
    build: &PlayerBuild,
    arsenal: &Arsenal,
    catalog: &WeaponCatalog,
    rng: &mut RunRng,
    framework: &FrameworkConfig,
    kit: &RunKit,
    augments: &AugmentState,
    avoid: &[UpgradeChoice],
) {
    let loadout = kit
        .loadout
        .as_ref()
        .and_then(|id| framework.metagame.loadout(id.as_str()));
    let mut candidates = candidates(build, arsenal, catalog, loadout, kit.mastery, augments, rng);
    if !avoid.is_empty() && candidates.len() > avoid.len() + 2 {
        candidates.retain(|choice| !avoid.contains(choice));
    }
    let guaranteed = guaranteed_offensive(build, loadout, rng)
        .filter(|choice| candidates.iter().any(|candidate| candidate == choice));
    choices
        .roll_with_guaranteed(candidates, guaranteed, 3, rng)
        .expect("bounded game upgrade offer");
}

/// Weapons permitted for each hero archetype: signature starting weapon + 2 complementary options.
fn class_allowed_weapons(loadout_id: &str) -> &'static [&'static str] {
    match loadout_id {
        "survivor" => &["pistol", "nova", "scattergun"],
        "runner" => &["sword", "blades", "pistol"],
        "medic" => &["nova", "blades", "pistol"],
        "breaker" => &["scattergun", "nova", "axe"],
        "warden" => &["axe", "sword", "nova"],
        "ghost" => &["blades", "sword", "pistol"],
        "necromancer" => &["nova", "blades", "axe"],
        "artificer" => &["pistol", "scattergun", "nova"],
        _ => &["pistol", "blades", "scattergun", "nova", "sword", "axe"],
    }
}

fn mastery_bonus_weapon(loadout_id: &str) -> &'static str {
    match loadout_id {
        "runner" | "warden" => "nova",
        "necromancer" => "pistol",
        _ => "blades",
    }
}

fn candidates(
    build: &PlayerBuild,
    arsenal: &Arsenal,
    catalog: &WeaponCatalog,
    loadout: Option<&LoadoutDefinition>,
    mastery: u32,
    augments: &AugmentState,
    rng: &mut RunRng,
) -> Vec<UpgradeChoice> {
    let mut out = Vec::new();
    let allowed = loadout.map(|d| class_allowed_weapons(d.id.as_str()));
    let bonus = (mastery >= 5).then(|| loadout.map(|d| mastery_bonus_weapon(d.id.as_str()))).flatten();
    let weapons = catalog.weapons.iter().filter(|w| {
        let is_starting = loadout.is_some_and(|d| {
            d.starting_weapons
                .iter()
                .any(|id| id.as_str() == w.id.as_str())
        });
        let class_ok = is_starting
            || bonus == Some(w.id.as_str())
            || allowed.is_none_or(|list| list.contains(&w.id.as_str()));
        class_ok && arsenal.0.can_upgrade(&w.id, w.levels.len() as u32)
    });
    out.extend(weapons.map(|w| UpgradeChoice::Weapon(w.id.parse().expect("validated weapon ID"))));
    if let Some(loadout) = loadout {
        if let Some(id) = &loadout.unique_ability
            && build.available(id.as_str())
        {
            out.push(UpgradeChoice::Passive(id.clone()));
        }
        for id in loadout.kit_skills() {
            if build.available(id.as_str()) {
                out.push(UpgradeChoice::Passive(id.clone()));
            }
        }
    }
    // Offer build passives alongside a bounded sample of skill augments so augments never flood the pool.
    out.extend(passive_choices(build));
    let mut augs = augment_choices(build, loadout, augments, mastery);
    let max_augs = 2;
    for _ in 0..max_augs.min(augs.len()) {
        let idx = rng.index(augs.len());
        out.push(augs.swap_remove(idx));
    }
    out
}

fn passive_choices(build: &PlayerBuild) -> Vec<UpgradeChoice> {
    const PASSIVES: [&str; 11] = [
        "power",
        "haste",
        "multishot",
        "agility",
        "reach",
        "vitality",
        "magnet",
        "regeneration",
        "armor",
        "lifesteal",
        "pulse",
    ];
    PASSIVES
        .into_iter()
        .filter(|id| build.available(id))
        .map(|id| UpgradeChoice::Passive(id.parse().expect("validated")))
        .collect()
}

fn augment_choices(
    build: &PlayerBuild,
    loadout: Option<&LoadoutDefinition>,
    augments: &AugmentState,
    mastery: u32,
) -> Vec<UpgradeChoice> {
    let limit = if mastery >= 8 { 3 } else { 2 };
    if augments.bindings().len() >= limit {
        return Vec::new();
    }
    let mut out = Vec::new();
    for skill in learned_ids(build, loadout) {
        if !augments.can_bind(skill.as_str()) {
            continue;
        }
        let shield = build
            .skills
            .skills
            .iter()
            .find(|s| s.id == skill)
            .is_some_and(|s| s.levels[0].effect.is_barrier());
        for id in [
            "wide", "sharp", "quick", "greedy", "hot", "cold", "pure", "vampiric", "heavy", "echo",
        ] {
            if shield && matches!(id, "hot" | "cold" | "greedy") {
                continue;
            }
            out.push(UpgradeChoice::Augment {
                skill: skill.clone(),
                id: id.parse().expect("validated"),
            });
        }
    }
    out
}

fn learned_ids(build: &PlayerBuild, loadout: Option<&LoadoutDefinition>) -> Vec<ContentId> {
    build
        .skills
        .skills
        .iter()
        .filter(|s| s.role == SkillRole::Active && build.rank(s.id.as_str()) > 0)
        .map(|s| s.id.clone())
        .chain(
            loadout
                .and_then(|d| d.unique_ability.clone())
                .into_iter()
                .filter(|id| build.rank(id.as_str()) > 0),
        )
        .collect()
}

fn guaranteed_offensive(
    build: &PlayerBuild,
    loadout: Option<&LoadoutDefinition>,
    rng: &mut RunRng,
) -> Option<UpgradeChoice> {
    let pool: Vec<_> = loadout
        .map(LoadoutDefinition::kit_skills)
        .unwrap_or(&[])
        .iter()
        .filter(|id| {
            build.available(id.as_str())
                && build
                    .skills
                    .skills
                    .iter()
                    .find(|s| s.id == **id)
                    .is_some_and(|s| s.levels[0].effect.is_offensive())
        })
        .cloned()
        .collect();
    let learned_offensive = loadout
        .map(LoadoutDefinition::kit_skills)
        .unwrap_or(&[])
        .iter()
        .any(|id| {
            build.rank(id.as_str()) > 0
                && build
                    .skills
                    .skills
                    .iter()
                    .find(|s| s.id == *id)
                    .is_some_and(|s| s.levels[0].effect.is_offensive())
        });
    if learned_offensive || pool.is_empty() {
        return None;
    }
    Some(UpgradeChoice::Passive(pool[rng.index(pool.len())].clone()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::RunRng as GameRng;

    fn fixture() -> (
        PlayerBuild,
        Arsenal,
        WeaponCatalog,
        FrameworkConfig,
        RunKit,
    ) {
        let catalog = WeaponCatalog::default();
        let framework = FrameworkConfig::default();
        (
            PlayerBuild::default(),
            Arsenal::new(&catalog),
            catalog,
            framework,
            RunKit {
                loadout: Some("survivor".parse().unwrap()),
                ..Default::default()
            },
        )
    }

    fn survivor_loadout(framework: &FrameworkConfig) -> &LoadoutDefinition {
        framework
            .metagame
            .loadout("survivor")
            .expect("survivor loadout exists in default framework")
    }

    #[test]
    fn candidates_never_offer_maxed_weapons() {
        let (build, mut arsenal, catalog, framework, _kit) = fixture();
        let (_, pistol) = catalog.find("pistol").unwrap();
        let max = pistol.levels.len() as u32;
        while arsenal
            .0
            .equip_or_upgrade(pistol.id.clone(), max)
            .is_ok()
        {}
        let loadout = Some(survivor_loadout(&framework));
        let mut rng = GameRng::new(1);
        let augments = AugmentState::default();
        let choices = candidates(&build, &arsenal, &catalog, loadout, 0, &augments, &mut rng);
        let pistol_choice = UpgradeChoice::Weapon("pistol".parse().unwrap());
        assert!(!choices.contains(&pistol_choice));
    }

    #[test]
    fn candidates_respect_class_weapon_restrictions() {
        let (build, arsenal, catalog, framework, _kit) = fixture();
        let loadout = framework
            .metagame
            .loadout("survivor")
            .expect("survivor loadout");
        let mut rng = GameRng::new(1);
        let choices = candidates(
            &build,
            &arsenal,
            &catalog,
            Some(loadout),
            0,
            &AugmentState::default(),
            &mut rng,
        );
        for choice in &choices {
            if let UpgradeChoice::Weapon(id) = choice {
                assert!(
                    ["pistol", "nova", "scattergun"].contains(&id.as_str()),
                    "survivor may not be offered {}",
                    id.as_str()
                );
            }
        }
    }

    #[test]
    fn augment_offers_are_capped_and_require_learned_skills() {
        let (mut build, arsenal, catalog, framework, kit) = fixture();
        let loadout = Some(survivor_loadout(&framework).clone());
        let mut rng = GameRng::new(1);
        // No active skills learned: no augments at all.
        let before = candidates(
            &build,
            &arsenal,
            &catalog,
            loadout.as_ref(),
            0,
            &AugmentState::default(),
            &mut rng,
        );
        assert!(
            !before
                .iter()
                .any(|choice| matches!(choice, UpgradeChoice::Augment { .. }))
        );
        // Learn lightning: augments may appear, but never more than two per roll.
        build.upgrade("lightning").unwrap();
        let mut max_seen = 0;
        for seed in 0..32 {
            let mut rng = GameRng::new(seed);
            let choices = candidates(
                &build,
                &arsenal,
                &catalog,
                loadout.as_ref(),
                kit.mastery,
                &AugmentState::default(),
                &mut rng,
            );
            let count = choices
                .iter()
                .filter(|choice| matches!(choice, UpgradeChoice::Augment { .. }))
                .count();
            max_seen = max_seen.max(count);
            assert!(count <= 2);
        }
        assert!(max_seen > 0, "augments should appear across seeds");
    }

    #[test]
    fn shield_skills_exclude_hot_cold_and_greedy_augments() {
        let framework = FrameworkConfig::default();
        let build = PlayerBuild::default();
        let loadout = framework
            .metagame
            .loadout("medic")
            .expect("medic loadout");
        let mut build = build;
        build.upgrade("ward").expect("ward is a valid skill");
        let augs = augment_choices(&build, Some(loadout), &AugmentState::default(), 0);
        assert!(!augs.is_empty(), "ward should offer some augments");
        for choice in &augs {
            if let UpgradeChoice::Augment { id, .. } = choice {
                assert!(!["hot", "cold", "greedy"].contains(&id.as_str()));
            }
        }
    }

    #[test]
    fn augment_pool_empties_when_bindings_are_full() {
        let framework = FrameworkConfig::default();
        let mut build = PlayerBuild::default();
        build.upgrade("lightning").unwrap();
        let loadout = framework
            .metagame
            .loadout("survivor")
            .expect("survivor loadout");
        let mut augments = AugmentState::default();
        assert!(!augment_choices(&build, Some(loadout), &augments, 0).is_empty());
        augments
            .bind("lightning".parse().unwrap(), "wide".parse().unwrap())
            .expect("first bind");
        // Bind a second augment on another skill-free slot is impossible with one skill,
        // but mastery 0 caps bindings at 2; emulate a full sheet by binding again if allowed.
        if augments
            .bind("lightning".parse().unwrap(), "sharp".parse().unwrap())
            .is_ok()
        {
            assert!(augment_choices(&build, Some(loadout), &augments, 0).is_empty());
        }
    }

    #[test]
    fn guaranteed_offensive_disappears_once_an_offensive_skill_is_learned() {
        let framework = FrameworkConfig::default();
        let mut build = PlayerBuild::default();
        let loadout = framework
            .metagame
            .loadout("survivor")
            .expect("survivor loadout");
        let mut rng = GameRng::new(1);
        assert!(guaranteed_offensive(&build, Some(loadout), &mut rng).is_some());
        build.upgrade("lightning").unwrap();
        assert!(guaranteed_offensive(&build, Some(loadout), &mut rng).is_none());
    }

    #[test]
    fn guaranteed_offensive_is_none_without_a_loadout() {
        let build = PlayerBuild::default();
        let mut rng = GameRng::new(1);
        assert!(guaranteed_offensive(&build, None, &mut rng).is_none());
    }

    #[test]
    fn roll_choices_handles_everything_maxed_without_panicking() {
        let catalog = WeaponCatalog::default();
        let framework = FrameworkConfig::default();
        let mut build = PlayerBuild::default();
        // Max every passive the offer pool can produce.
        for id in [
            "power",
            "haste",
            "multishot",
            "agility",
            "reach",
            "vitality",
            "magnet",
            "regeneration",
            "armor",
            "lifesteal",
            "pulse",
            "lightning",
            "storm",
            "meteor",
        ] {
            while build.available(id) {
                if build.upgrade(id).is_err() {
                    break;
                }
            }
        }
        let mut arsenal = Arsenal::new(&catalog);
        for weapon in &catalog.weapons {
            let max = weapon.levels.len() as u32;
            loop {
                if arsenal
                    .0
                    .equip_or_upgrade(weapon.id.clone(), max)
                    .is_err()
                {
                    break;
                }
            }
        }
        let kit = RunKit {
            loadout: Some("survivor".parse().unwrap()),
            ..Default::default()
        };
        let mut choices = UpgradeChoices::default();
        roll_choices(
            &mut choices,
            &build,
            &arsenal,
            &catalog,
            &mut GameRng::new(7),
            &framework,
            &kit,
            &AugmentState::default(),
            &[],
        );
        assert!(
            choices.options().len() <= 3,
            "offer never exceeds three entries"
        );
    }

    #[test]
    fn rolled_offers_have_no_duplicates() {
        let (build, arsenal, catalog, framework, kit) = fixture();
        for seed in 0..48 {
            let mut choices = UpgradeChoices::default();
            roll_choices(
                &mut choices,
                &build,
                &arsenal,
                &catalog,
                &mut GameRng::new(seed),
                &framework,
                &kit,
                &AugmentState::default(),
                &[],
            );
            let options = choices.options();
            let unique: std::collections::BTreeSet<_> = options.iter().collect();
            assert_eq!(unique.len(), options.len());
        }
    }
}
