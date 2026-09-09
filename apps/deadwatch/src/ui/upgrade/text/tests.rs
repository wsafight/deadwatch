use super::*;
use survivors_gameplay::skills::*;

#[test]
fn composed_upgrade_text_uses_payload_not_visual_preset() {
    let mut build = PlayerBuild::default();
    let catalog = WeaponCatalog::default();
    let arsenal = Arsenal::new(&catalog);
    build.skills.skills[0].levels[0].effect = SkillEffect::Composed {
        targeting: SkillTargeting::Single { range: 200.0 },
        payload: SkillPayload::physical(12.0),
        visual: SkillKind::Meteor,
    };
    let choice = UpgradeKind::Passive("lightning".parse().unwrap());
    let text = effect(&choice, &build, &catalog, &arsenal, Language::English);
    assert!(text.contains("PHYSICAL 12") && text.contains("TARGETS 1"));
    assert!(!text.contains("BURN"));
    build.skills.skills[0].levels[0].effect = SkillEffect::Composed {
        targeting: SkillTargeting::Chain {
            range: 200.0,
            jump_range: 50.0,
            targets: 3,
            falloff: 0.5,
        },
        payload: SkillPayload {
            damage: 12.0,
            damage_kind: SkillDamage::Pure,
            status: Some(SkillStatus::Chilled),
            duration: 3.0,
            lifesteal: 0.0,
        },
        visual: SkillKind::Lightning,
    };
    let text = effect(&choice, &build, &catalog, &arsenal, Language::English);
    assert!(text.contains("PURE 12") && text.contains("40% SLOW 3.0s"));
}

#[test]
fn chinese_titles_use_readable_names() {
    let build = PlayerBuild::default();
    let catalog = WeaponCatalog::default();
    let scattergun = UpgradeKind::Weapon("scattergun".parse().unwrap());
    let blades = UpgradeKind::Weapon("blades".parse().unwrap());
    let sword = UpgradeKind::Weapon("sword".parse().unwrap());
    let axe = UpgradeKind::Weapon("axe".parse().unwrap());
    let lightning = UpgradeKind::Passive("lightning".parse().unwrap());
    assert_eq!(
        title(&scattergun, &build, &catalog, Language::Chinese),
        "霰弹枪"
    );
    assert_eq!(title(&blades, &build, &catalog, Language::Chinese), "环刃");
    assert_eq!(title(&sword, &build, &catalog, Language::Chinese), "短刀");
    assert_eq!(title(&axe, &build, &catalog, Language::Chinese), "战斧");
    assert_eq!(
        title(&lightning, &build, &catalog, Language::Chinese),
        "闪电"
    );
    assert_eq!(
        title(&scattergun, &build, &catalog, Language::English),
        "SCATTERGUN"
    );
}

#[test]
fn chinese_weapon_evolution_localizes_passive() {
    let build = PlayerBuild::default();
    let catalog = WeaponCatalog::default();
    let arsenal = Arsenal::new(&catalog);
    let scattergun = UpgradeKind::Weapon("scattergun".parse().unwrap());
    let blades = UpgradeKind::Weapon("blades".parse().unwrap());
    let scatter = effect(&scattergun, &build, &catalog, &arsenal, Language::Chinese);
    let blade = effect(&blades, &build, &catalog, &arsenal, Language::Chinese);
    assert!(scatter.contains("多重射击"), "{scatter}");
    assert!(!scatter.contains("multishot"), "{scatter}");
    assert!(blade.contains("磁吸"), "{blade}");
    assert!(!blade.contains("magnet"), "{blade}");
}
