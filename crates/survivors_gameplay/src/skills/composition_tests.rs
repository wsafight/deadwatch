use super::tests::{lightning, setup};
use super::*;

fn composed(targeting: SkillTargeting, payload: SkillPayload) -> SkillEffect {
    SkillEffect::Composed {
        targeting,
        payload,
        visual: SkillKind::Lightning,
    }
}
#[test]
fn each_legacy_attack_is_equivalent_to_its_explicit_composition() {
    let (origin, targets) = setup(90);
    for effect in [
        lightning(),
        SkillEffect::Frost {
            damage: 13.0,
            radius: 1000.0,
            duration: 2.0,
        },
        SkillEffect::Meteor {
            damage: 31.0,
            range: 200.0,
            radius: 60.0,
            burn: 2.5,
        },
    ] {
        let explicit = SkillEffect::Composed {
            targeting: effect.targeting().unwrap(),
            payload: effect.payload().unwrap(),
            visual: effect.kind(),
        };
        let (mut old_hits, mut old_fx, mut hits, mut fx) = (vec![], vec![], vec![], vec![]);
        assert!(cast(&origin, effect, &targets, &mut old_hits, &mut old_fx));
        assert!(cast(&origin, explicit, &targets, &mut hits, &mut fx));
        assert_eq!(hits.len(), old_hits.len());
        for (old, new) in old_hits.iter().zip(hits) {
            assert_eq!(
                (
                    old.target,
                    old.damage.to_bits(),
                    old.damage_kind,
                    old.status,
                    old.duration
                ),
                (
                    new.target,
                    new.damage.to_bits(),
                    new.damage_kind,
                    new.status,
                    new.duration
                )
            );
        }
        assert_eq!(fx.len(), old_fx.len());
        for (old, new) in old_fx.iter().zip(fx) {
            assert_eq!(
                (old.kind, old.from, old.to, old.radius),
                (new.kind, new.from, new.to, new.radius)
            );
        }
    }
}
#[test]
fn chain_damage_keeps_legacy_successive_rounding_and_status_does_not_fall_off() {
    let (origin, targets) = setup(8);
    let effect = composed(
        SkillTargeting::Chain {
            range: 200.0,
            jump_range: 20.0,
            targets: 8,
            falloff: 0.73,
        },
        SkillPayload {
            damage: 17.3,
            damage_kind: SkillDamage::Fire,
            status: Some(SkillStatus::Chilled),
            duration: 3.0,
            lifesteal: 0.0,
        },
    );
    let (mut hits, mut fx) = (vec![], vec![]);
    cast(&origin, effect, &targets, &mut hits, &mut fx);
    let mut expected = 17.3f32;
    assert_eq!(hits.len(), 8);
    for hit in &hits {
        assert_eq!(hit.damage.to_bits(), expected.to_bits());
        assert_eq!(hit.damage_kind, SkillDamage::Fire);
        assert_eq!(hit.status, Some(SkillStatus::Chilled));
        assert_eq!(hit.duration, 3.0);
        expected *= 0.73;
    }
    assert!(fx.iter().all(|f| f.kind == SkillKind::Lightning));
}
#[test]
fn visual_changes_do_not_change_damage_or_status() {
    let (origin, targets) = setup(2);
    let (mut hits, mut fx) = (vec![], vec![]);
    for visual in [SkillKind::Lightning, SkillKind::Frost, SkillKind::Meteor] {
        let effect = SkillEffect::Composed {
            targeting: SkillTargeting::Single { range: 200.0 },
            payload: SkillPayload::physical(7.0),
            visual,
        };
        assert!(cast(&origin, effect, &targets, &mut hits, &mut fx));
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].target, targets[0].id);
        assert_eq!(
            (hits[0].damage_kind, hits[0].status, hits[0].duration),
            (SkillDamage::Physical, None, 0.0)
        );
        assert_eq!(fx[0].kind, visual);
    }
}
#[test]
fn area_limits_are_stable_for_every_supported_capacity() {
    let (origin, mut targets) = setup(90);
    let mut output = SkillTargets::default();
    for limit in 1..=64 {
        for _ in 0..2 {
            targets.reverse();
            select_skill_targets(
                &origin,
                SkillTargeting::Area {
                    radius: 1000.0,
                    targets: limit,
                },
                &targets,
                &mut output,
            );
            assert_eq!(output.len(), usize::from(limit));
            assert_eq!(
                output.iter().map(|t| t.stable_id).collect::<Vec<_>>(),
                (0..u64::from(limit)).collect::<Vec<_>>()
            );
        }
    }
}
#[test]
fn duplicate_candidates_and_target_area_boundary_are_handled_once() {
    let (origin, mut targets) = setup(3);
    targets.push(targets[0]);
    let mut output = SkillTargets::default();
    select_skill_targets(
        &origin,
        SkillTargeting::TargetArea {
            range: 10.0,
            radius: 10.0,
            targets: 64,
        },
        &targets,
        &mut output,
    );
    assert_eq!(output.center(), Some(targets[0].position));
    assert_eq!(
        output.iter().map(|t| t.entity).collect::<Vec<_>>(),
        [targets[0].id, targets[1].id]
    );
    select_skill_targets(
        &origin,
        SkillTargeting::Chain {
            range: 10.0,
            jump_range: 10.0,
            targets: 8,
            falloff: 1.0,
        },
        &targets,
        &mut output,
    );
    assert_eq!(output.len(), 3);
}
#[test]
fn invalid_compositions_clear_all_reused_output_buffers() {
    let (origin, targets) = setup(2);
    let (mut hits, mut fx, mut scratch) = (vec![], vec![], SkillTargets::default());
    for invalid in [
        composed(
            SkillTargeting::Area {
                radius: 100.0,
                targets: 0,
            },
            SkillPayload::physical(1.0),
        ),
        composed(
            SkillTargeting::Area {
                radius: 100.0,
                targets: 65,
            },
            SkillPayload::physical(1.0),
        ),
        composed(
            SkillTargeting::Single { range: f32::NAN },
            SkillPayload::physical(1.0),
        ),
        composed(
            SkillTargeting::Single { range: 100.0 },
            SkillPayload::physical(f32::INFINITY),
        ),
        composed(
            SkillTargeting::Single { range: 100.0 },
            SkillPayload {
                duration: 1.0,
                ..SkillPayload::physical(1.0)
            },
        ),
        composed(
            SkillTargeting::Single { range: 100.0 },
            SkillPayload {
                status: Some(SkillStatus::Burning),
                ..SkillPayload::physical(1.0)
            },
        ),
        SkillEffect::Composed {
            targeting: SkillTargeting::Single { range: 100.0 },
            payload: SkillPayload::physical(1.0),
            visual: SkillKind::Barrier,
        },
    ] {
        assert!(cast_with_targets(
            &origin,
            lightning(),
            &targets,
            &mut scratch,
            &mut hits,
            &mut fx
        ));
        assert!(!invalid.validate());
        assert!(!cast_with_targets(
            &origin,
            invalid,
            &targets,
            &mut scratch,
            &mut hits,
            &mut fx
        ));
        assert!(hits.is_empty() && fx.is_empty() && scratch.is_empty());
        assert!(scratch.center().is_none());
    }
}
#[test]
fn payload_serialization_defaults_and_unknown_fields_are_explicit() {
    let payload: SkillPayload = serde_json::from_str(r#"{"damage":10.0}"#).unwrap();
    assert_eq!(payload, SkillPayload::physical(10.0));
    assert!(serde_json::from_str::<SkillPayload>(r#"{"damage":10.0,"typo":1}"#).is_err());
    let effect = composed(SkillTargeting::Single { range: 200.0 }, payload);
    assert_eq!(
        serde_json::from_str::<SkillEffect>(&serde_json::to_string(&effect).unwrap()).unwrap(),
        effect
    );
}
