use super::*;

fn app() -> (App, Entity, Entity) {
    app_with(|_| {})
}
fn app_with(configure_build: impl FnOnce(&mut PlayerBuild)) -> (App, Entity, Entity) {
    let mut app = App::new();
    let mut build = PlayerBuild::default();
    for id in ["lightning", "frost", "meteor", "ward"] {
        build.upgrade(id).unwrap();
    }
    configure_build(&mut build);
    app.insert_resource(build)
        .init_resource::<Time<Fixed>>()
        .init_resource::<GameplayConfig>()
        .init_resource::<framework::FrameworkConfig>()
        .init_resource::<survivors_gameplay::builds::AugmentState>()
        .init_resource::<EnemySpatialIndex>()
        .init_resource::<RunRng>()
        .init_resource::<WeaponCatalog>()
        .init_resource::<Arsenal>()
        .init_resource::<RunStats>()
        .init_resource::<survivors_gameplay::skills::OnHitPending>()
        .init_resource::<survivors_gameplay::skills::Overdrive>()
        .add_message::<DamageMessage>()
        .add_message::<DamageApplied>()
        .add_message::<battle::HitFeedback>()
        .add_message::<SkillFeedback>()
        .add_message::<SkillCastHit>()
        .add_message::<survivors_gameplay::abilities::AbilityHealing>()
        .add_systems(
            FixedUpdate,
            (
                configure,
                systems::rebuild_enemy_spatial_index,
                tick_skills::<EnemySpatialIndex>,
                apply_skill_hits,
                battle::resolve_damage,
            )
                .chain(),
        );
    app.world_mut()
        .resource_mut::<Time<Fixed>>()
        .advance_by(std::time::Duration::from_secs_f32(0.1));
    let player = app
        .world_mut()
        .spawn((
            Player,
            Health::new(100.0),
            WorldPosition::default(),
            battle::FRIEND,
            battle::Combatant::default(),
            identity::SimId(1),
        ))
        .id();
    let enemy = app
        .world_mut()
        .spawn((
            Enemy {
                speed: 0.0,
                contact_damage: 0.0,
                experience: 0,
                kind: EnemyKind::Walker,
            },
            Health::new(10000.0),
            WorldPosition(Vec2::new(100.0, 0.0)),
            Collider { radius: 17.0 },
            battle::HOSTILE,
            battle::Combatant::default(),
            identity::SimId(2),
        ))
        .id();
    app.world_mut().run_schedule(FixedUpdate);
    (app, player, enemy)
}

#[test]
fn lightning_evolves_when_maxed_with_haste() {
    let (app, player, _) = app_with(|build| {
        build.skills.skills.retain(|s| s.id.as_str() == "lightning");
        while build.available("lightning") {
            build.upgrade("lightning").unwrap();
        }
        build.upgrade("haste").unwrap();
        build.upgrade("haste").unwrap();
    });
    let slot = &app.world().get::<SkillBook>(player).unwrap().slots()[0];
    assert_eq!(slot.name, "THUNDERLINE");
    assert_eq!(
        slot.evolution.as_ref().map(|id| id.as_str()),
        Some("thunderline")
    );
    let SkillEffect::Lightning {
        damage, targets, ..
    } = slot.level.effect
    else {
        panic!("expected evolved lightning");
    };
    assert_eq!(damage, 62.0);
    assert_eq!(targets, 8);
}

#[test]
fn sharp_augment_changes_learned_skill_damage_and_cooldown() {
    let (mut app, player, _) = app_with(|build| {
        build.skills.skills.retain(|s| s.id.as_str() == "lightning");
    });
    app.world_mut()
        .resource_mut::<survivors_gameplay::builds::AugmentState>()
        .bind("lightning".parse().unwrap(), "sharp".parse().unwrap())
        .unwrap();
    app.world_mut().run_schedule(FixedUpdate);
    let slot = &app.world().get::<SkillBook>(player).unwrap().slots()[0];
    assert_eq!(slot.augment.as_ref().map(|id| id.as_str()), Some("sharp"));
    let SkillEffect::Lightning { damage, .. } = slot.level.effect else {
        panic!("expected lightning");
    };
    assert!((damage - 28.8).abs() < 0.0001);
    assert!((slot.level.cooldown - 3.08).abs() < 0.0001);
}

#[test]
fn composed_physical_attack_with_meteor_visual_does_not_gain_fire_or_burn() {
    let (mut app, player, enemy) = app_with(|build| {
        build.skills.skills.retain(|s| s.id.as_str() == "lightning");
        for level in &mut build.skills.skills[0].levels {
            level.effect = SkillEffect::Composed {
                targeting: SkillTargeting::Single { range: 200.0 },
                payload: SkillPayload::physical(10.0),
                visual: SkillKind::Meteor,
            };
        }
    });
    let before = app.world().get::<Health>(enemy).unwrap().current;
    app.world_mut()
        .get_mut::<battle::Combatant>(enemy)
        .unwrap()
        .defense
        .fire_resistance = 1.0;
    app.world_mut()
        .resource_mut::<Time<Fixed>>()
        .advance_by(std::time::Duration::from_secs_f32(20.0));
    app.world_mut().run_schedule(FixedUpdate);
    assert!(app.world().get::<Health>(enemy).unwrap().current < before);
    assert!(
        app.world()
            .get::<battle::Combatant>(enemy)
            .unwrap()
            .effects
            .get(battle::Status::Burning)
            .is_none()
    );
    assert_eq!(app.world().get::<Health>(player).unwrap().current, 100.0);
}

#[test]
fn composed_pure_chain_applies_chill_and_bypasses_armor() {
    let (mut app, _, enemy) = app_with(|build| {
        build.skills.skills.retain(|s| s.id.as_str() == "lightning");
        for level in &mut build.skills.skills[0].levels {
            level.effect = SkillEffect::Composed {
                targeting: SkillTargeting::Chain {
                    range: 200.0,
                    jump_range: 60.0,
                    targets: 3,
                    falloff: 0.5,
                },
                payload: SkillPayload {
                    damage: 10.0,
                    damage_kind: SkillDamage::Pure,
                    status: Some(SkillStatus::Chilled),
                    duration: 3.0,
                    lifesteal: 0.0,
                },
                visual: SkillKind::Lightning,
            };
        }
    });
    {
        let mut actor = app.world_mut().get_mut::<battle::Combatant>(enemy).unwrap();
        actor.defense.armor = 100.0;
        actor.defense.fire_resistance = 1.0;
        actor.effects.clear();
    }
    app.world_mut()
        .resource_mut::<Messages<battle::HitFeedback>>()
        .clear();
    app.world_mut()
        .resource_mut::<Time<Fixed>>()
        .advance_by(std::time::Duration::from_secs_f32(20.0));
    app.world_mut().run_schedule(FixedUpdate);
    let hits: Vec<_> = app
        .world_mut()
        .resource_mut::<Messages<battle::HitFeedback>>()
        .drain()
        .collect();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].amount, if hits[0].critical { 17.5 } else { 10.0 });
    let actor = app.world().get::<battle::Combatant>(enemy).unwrap();
    assert_eq!(
        actor
            .effects
            .get(battle::Status::Chilled)
            .unwrap()
            .remaining(),
        3.0
    );
    assert!(actor.effects.get(battle::Status::Burning).is_none());
}

#[test]
fn switching_visual_presets_does_not_reorder_simulation_damage_or_random_rolls() {
    let capture = |reversed| {
        let (mut app, _, enemy) = app_with(|build| {
            build
                .skills
                .skills
                .retain(|s| ["lightning", "frost", "meteor"].contains(&s.id.as_str()));
            for (index, skill) in build.skills.skills.iter_mut().enumerate() {
                for level in &mut skill.levels {
                    level.effect = SkillEffect::Composed {
                        targeting: SkillTargeting::Single { range: 200.0 },
                        payload: SkillPayload::physical(10.0 + index as f32 * 10.0),
                        visual: [SkillKind::Lightning, SkillKind::Frost, SkillKind::Meteor]
                            [if reversed { 2 - index } else { index }],
                    };
                }
            }
        });
        let hits: Vec<_> = app
            .world_mut()
            .resource_mut::<Messages<DamageApplied>>()
            .drain()
            .map(|hit| (hit.source, hit.amount.to_bits(), hit.fatal))
            .collect();
        (
            hits,
            app.world().get::<Health>(enemy).unwrap().current.to_bits(),
        )
    };
    assert_eq!(capture(false), capture(true));
}
#[test]
fn all_four_skills_cast_and_frost_and_meteor_apply_statuses() {
    let (app, player, enemy) = app();
    assert_eq!(
        app.world().get::<SkillBook>(player).unwrap().slots().len(),
        4
    );
    assert_eq!(app.world().get::<Barrier>(player).unwrap().current(), 20.0);
    assert!(app.world().get::<Health>(enemy).unwrap().current < 10000.0);
    assert_eq!(app.world().get::<Health>(player).unwrap().current, 100.0);
    let effects = &app.world().get::<battle::Combatant>(enemy).unwrap().effects;
    assert!(effects.get(battle::Status::Chilled).is_some());
    assert!(effects.get(battle::Status::Burning).is_some());
    assert_eq!(app.world().resource::<Messages<SkillFeedback>>().len(), 4);
}
#[test]
fn shield_consumes_damage_before_health_and_dead_players_do_not_cast() {
    let (mut app, player, enemy) = app();
    app.world_mut().write_message(DamageMessage {
        target: player,
        amount: 12.0,
        source: DamageSource::EnemyContact,
    });
    app.world_mut().run_schedule(FixedUpdate);
    assert_eq!(app.world().get::<Health>(player).unwrap().current, 100.0);
    assert_eq!(app.world().get::<Barrier>(player).unwrap().current(), 8.0);
    app.world_mut().write_message(DamageMessage {
        target: player,
        amount: 12.0,
        source: DamageSource::EnemyContact,
    });
    app.world_mut().run_schedule(FixedUpdate);
    assert_eq!(app.world().get::<Health>(player).unwrap().current, 96.0);
    app.world_mut().get_mut::<Health>(player).unwrap().current = 0.0;
    let before = app.world().get::<Health>(enemy).unwrap().current;
    app.world_mut()
        .resource_mut::<Time<Fixed>>()
        .advance_by(std::time::Duration::from_secs_f32(20.0));
    app.world_mut().run_schedule(FixedUpdate);
    assert_eq!(app.world().get::<Health>(player).unwrap().current, 0.0);
    assert_eq!(app.world().get::<Barrier>(player).unwrap().current(), 0.0);
    assert_eq!(app.world().get::<Health>(enemy).unwrap().current, before);
}
