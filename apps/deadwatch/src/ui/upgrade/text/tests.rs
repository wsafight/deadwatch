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
