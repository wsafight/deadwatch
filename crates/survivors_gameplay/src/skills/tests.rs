use super::*;
use crate::targeting::TargetCandidate;
use bevy::prelude::*;
use survivors_core::Allegiance;

pub(super) fn setup(count: usize) -> (CastOrigin, Vec<TargetCandidate<Entity>>) {
    let mut world = World::new();
    let actor = world.spawn_empty().id();
    let origin = CastOrigin {
        actor,
        position: Vec2::ZERO,
        allegiance: Allegiance {
            team: 1,
            hostile_to: 2,
        },
    };
    let targets = (0..count)
        .map(|i| TargetCandidate {
            id: world.spawn_empty().id(),
            stable_id: i as u64,
            position: Vec2::new(10.0 + i as f32 * 10.0, 0.0),
            health: 100.0,
            allegiance: Some(Allegiance {
                team: 2,
                hostile_to: 1,
            }),
        })
        .collect();
    (origin, targets)
}
pub(super) fn lightning() -> SkillEffect {
    SkillEffect::Lightning {
        damage: 20.0,
        range: 200.0,
        jump_range: 15.0,
        targets: 3,
        falloff: 0.5,
    }
}
fn catalog() -> SkillCatalog {
    SkillCatalog {
        skills: vec![SkillDefinition {
            id: "lightning".parse().unwrap(),
            name: "LIGHTNING".into(),
            levels: vec![
                SkillLevel {
                    cooldown: 2.0,
                    effect: lightning()
                };
                2
            ],
            role: SkillRole::Active,
            trigger: SkillTrigger::Auto,
        }],
    }
}
#[test]
fn chain_is_stable_distinct_and_falls_off() {
    let (origin, mut targets) = setup(5);
    let mut hits = Vec::new();
    let mut visuals = Vec::new();
    assert!(cast(
        &origin,
        lightning(),
        &targets,
        &mut hits,
        &mut visuals
    ));
    let first: Vec<_> = hits.iter().map(|h| (h.target, h.damage)).collect();
    assert_eq!(
        first.iter().map(|h| h.1).collect::<Vec<_>>(),
        [20.0, 10.0, 5.0]
    );
    assert_eq!(visuals.len(), 3);
    assert_eq!(visuals[1].from, targets[0].position);
    targets.reverse();
    cast(&origin, lightning(), &targets, &mut hits, &mut visuals);
    assert_eq!(
        first,
        hits.iter()
            .map(|h| (h.target, h.damage))
            .collect::<Vec<_>>()
    );
}
#[test]
fn dead_allied_missing_faction_and_out_of_range_targets_are_skipped() {
    let (origin, mut targets) = setup(4);
    targets[0].health = 0.0;
    targets[1].allegiance = Some(origin.allegiance);
    targets[2].allegiance = None;
    targets[3].position = Vec2::splat(1000.0);
    let mut hits = Vec::new();
    let mut visuals = Vec::new();
    assert!(!cast(
        &origin,
        lightning(),
        &targets,
        &mut hits,
        &mut visuals
    ));
    assert!(hits.is_empty() && visuals.is_empty());
}
#[test]
fn area_cap_chooses_nearest_targets_independent_of_input_order() {
    let (origin, mut targets) = setup(90);
    targets.reverse();
    let mut hits = Vec::new();
    let mut visuals = Vec::new();
    let frost = SkillEffect::Frost {
        damage: 10.0,
        radius: 1000.0,
        duration: 2.0,
    };
    assert!(cast(&origin, frost, &targets, &mut hits, &mut visuals));
    assert_eq!(hits.len(), 64);
    assert_eq!(
        hits.iter().map(|h| h.stable_id).collect::<Vec<_>>(),
        (0..64).collect::<Vec<_>>()
    );
    assert!(
        hits.iter()
            .all(|h| h.kind == SkillKind::Frost && h.duration == 2.0)
    );
    assert_eq!(visuals.len(), 1);
}
#[test]
fn meteor_area_is_centered_on_the_selected_enemy_not_the_caster() {
    let (origin, targets) = setup(3);
    let mut hits = Vec::new();
    let mut visuals = Vec::new();
    assert!(cast(
        &origin,
        SkillEffect::Meteor {
            damage: 30.0,
            range: 200.0,
            radius: 5.0,
            burn: 2.5
        },
        &targets,
        &mut hits,
        &mut visuals
    ));
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].duration, 2.5);
    assert_eq!(visuals[0].to, targets[0].position);
}
#[test]
fn catalog_rejects_invalid_values_duplicate_ids_and_kind_changes() {
    let mut c = catalog();
    assert!(c.validate().is_ok());
    c.skills[0].levels[0].cooldown = f32::NAN;
    assert!(c.validate().is_err());
    let mut c = catalog();
    c.skills.push(c.skills[0].clone());
    assert!(c.validate().is_err());
    let mut c = catalog();
    c.skills[0].levels[1].effect = SkillEffect::Barrier { capacity: 10.0 };
    assert!(c.validate().is_err());
    assert!(
        !SkillEffect::Lightning {
            damage: 20.0,
            range: 200.0,
            jump_range: 15.0,
            targets: 9,
            falloff: 0.5
        }
        .validate()
    );
}
#[test]
fn upgrades_preserve_cooldown_and_invalid_sync_is_atomic() {
    let mut book = SkillBook::default();
    book.synchronize(&catalog(), |_| 1, 1.0, 1.0).unwrap();
    book.slots_mut()[0].trigger(true);
    book.slots_mut()[0].tick(0.25);
    book.synchronize(&catalog(), |_| 2, 1.0, 1.0).unwrap();
    assert_eq!(book.slots()[0].remaining(), 1.75);
    assert!(book.synchronize(&catalog(), |_| 0, f32::NAN, 1.0).is_err());
    assert_eq!(book.slots()[0].rank, 2);
    book.slots_mut()[0].tick(0.0);
    assert_eq!(book.slots()[0].remaining(), 1.75);
    book.slots_mut()[0].tick(100.0);
    assert!(book.slots()[0].ready());
    book.slots_mut()[0].trigger(true);
    assert_eq!(book.slots()[0].remaining(), 2.0);
    book.synchronize(&catalog(), |_| 0, 1.0, 1.0).unwrap();
    assert!(book.slots().is_empty());
    book.synchronize(&catalog(), |_| 1, 1.0, 2.0).unwrap();
    let SkillEffect::Lightning { range, .. } = book.slots()[0].level.effect else {
        panic!("expected lightning");
    };
    assert!((range - 400.0).abs() < 0.001);
}
#[test]
fn synchronize_replaces_max_rank_skills_with_ready_evolutions() {
    let evolutions = SkillEvolutionCatalog {
        evolutions: vec![SkillEvolution {
            id: "thunderline".parse().unwrap(),
            name: "THUNDERLINE".into(),
            skill: "lightning".parse().unwrap(),
            passive: "haste".parse().unwrap(),
            rank: 2,
            level: SkillLevel {
                cooldown: 1.2,
                effect: SkillEffect::Lightning {
                    damage: 64.0,
                    range: 280.0,
                    jump_range: 30.0,
                    targets: 5,
                    falloff: 0.9,
                },
            },
        }],
    };
    let mut book = SkillBook::default();
    book.synchronize_with(
        &catalog(),
        |id| match id {
            "lightning" => 2,
            "haste" => 2,
            _ => 0,
        },
        1.0,
        1.0,
        &evolutions,
        |_| None,
    )
    .unwrap();
    assert_eq!(book.slots()[0].name, "THUNDERLINE");
    assert_eq!(
        book.slots()[0].evolution.as_ref().map(|id| id.as_str()),
        Some("thunderline")
    );
    let SkillEffect::Lightning {
        damage, targets, ..
    } = book.slots()[0].level.effect
    else {
        panic!("expected lightning");
    };
    assert_eq!(damage, 64.0);
    assert_eq!(targets, 5);
}
#[test]
fn barrier_is_bounded_absorbs_before_health_and_does_not_stack_refills() {
    let mut barrier = Barrier::default();
    barrier.configure(20.0);
    assert!(barrier.refill());
    assert!(!barrier.refill());
    assert_eq!(barrier.absorb(12.0), 0.0);
    assert_eq!(barrier.current(), 8.0);
    assert_eq!(barrier.absorb(12.0), 4.0);
    assert_eq!(barrier.current(), 0.0);
    assert_eq!(barrier.absorb(f32::NAN), 0.0);
    barrier.refill();
    barrier.configure(5.0);
    assert_eq!(barrier.current(), 5.0);
    barrier.configure(0.0);
    assert_eq!(barrier.current(), 0.0);
}
