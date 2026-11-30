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
