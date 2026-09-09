use super::*;
use std::time::Duration;

#[derive(Resource, Default)]
struct Index(Vec<Entity>, std::sync::atomic::AtomicUsize);
impl SkillSpatialIndex for Index {
    fn candidates(&self, _: Vec2, _: f32) -> impl Iterator<Item = Entity> {
        self.1.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.0.iter().copied()
    }
}
#[derive(Resource)]
struct Running(bool);

fn fixture() -> (App, Entity, Entity) {
    let mut app = App::new();
    app.init_resource::<Time<Fixed>>()
        .init_resource::<Index>()
        .insert_resource(Running(true))
        .add_plugins(SkillPlugin::<Index>::default())
        .configure_sets(FixedUpdate, SkillSet::Cast.run_if(|r: Res<Running>| r.0));
    let catalog = SkillCatalog {
        skills: vec![SkillDefinition {
            id: "frost".parse().unwrap(),
            name: "Frost".into(),
            levels: vec![SkillLevel {
                cooldown: 2.0,
                effect: SkillEffect::Frost {
                    damage: 5.0,
                    radius: 100.0,
                    duration: 1.0,
                },
            }],
            role: Default::default(),
            trigger: Default::default(),
        }],
    };
    let mut book = SkillBook::default();
    book.synchronize(&catalog, |_| 1, 1.0, 1.0).unwrap();
    let caster = app
        .world_mut()
        .spawn((
            book,
            WorldPosition::default(),
            Health::new(100.0),
            SimId(1),
            Allegiance {
                team: 1,
                hostile_to: 2,
            },
        ))
        .id();
    let target = app
        .world_mut()
        .spawn((
            WorldPosition(Vec2::X),
            Health::new(100.0),
            SimId(2),
            Allegiance {
                team: 2,
                hostile_to: 1,
            },
        ))
        .id();
    app.world_mut().resource_mut::<Index>().0.push(target);
    (app, caster, target)
}
fn step(app: &mut App, delta: f32) -> Vec<SkillCastHit> {
    app.world_mut()
        .resource_mut::<Time<Fixed>>()
        .advance_by(Duration::from_secs_f32(delta));
    app.world_mut().run_schedule(FixedUpdate);
    app.world_mut()
        .resource_mut::<Messages<SkillCastHit>>()
        .drain()
        .collect()
}
#[test]
fn on_hit_skills_fire_once_when_pending() {
    let mut catalog = SkillCatalog {
        skills: vec![SkillDefinition {
            id: "thorns".parse().unwrap(),
            name: "Thorns".into(),
            levels: vec![SkillLevel {
                cooldown: 2.0,
                effect: SkillEffect::Frost {
                    damage: 5.0,
                    radius: 100.0,
                    duration: 1.0,
                },
            }],
            role: Default::default(),
            trigger: SkillTrigger::OnHit,
        }],
    };
    let _ = catalog.validate();
    let mut app = App::new();
    app.init_resource::<Time<Fixed>>()
        .init_resource::<Index>()
        .insert_resource(Running(true))
        .add_plugins(SkillPlugin::<Index>::default())
        .configure_sets(FixedUpdate, SkillSet::Cast.run_if(|r: Res<Running>| r.0));
    let mut book = SkillBook::default();
    book.synchronize(&catalog, |_| 1, 1.0, 1.0).unwrap();
    let caster = app
        .world_mut()
        .spawn((
            book,
            WorldPosition::default(),
            Health::new(100.0),
            SimId(1),
            Allegiance {
                team: 1,
                hostile_to: 2,
            },
        ))
        .id();
    let target = app
        .world_mut()
        .spawn((
            WorldPosition(Vec2::X),
            Health::new(100.0),
            SimId(2),
            Allegiance {
                team: 2,
                hostile_to: 1,
            },
        ))
        .id();
    app.world_mut().resource_mut::<Index>().0.push(target);
    assert!(step(&mut app, 0.1).is_empty());
    app.world_mut()
        .resource_mut::<OnHitPending>()
        .notify(caster);
    let hits = step(&mut app, 0.1);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].actor, caster);
}

#[test]
fn plugin_casts_without_host_damage_logic_and_skips_queries_during_cooldown() {
    let (mut app, caster, target) = fixture();
    let hits = step(&mut app, 0.1);
    assert_eq!(hits.len(), 1);
    assert_eq!((hits[0].actor, hits[0].hit.target), (caster, target));
    assert_eq!(app.world().get::<Health>(target).unwrap().current, 100.0);
    assert!(app.world().get::<Barrier>(caster).is_some());
    assert!(step(&mut app, 0.1).is_empty());
    assert_eq!(
        app.world()
            .resource::<Index>()
            .1
            .load(std::sync::atomic::Ordering::Relaxed),
        1
    );
    assert_eq!(step(&mut app, 20.0).len(), 1);
}
#[test]
fn pause_and_death_freeze_cooldowns_and_do_not_cast() {
    let (mut app, caster, _) = fixture();
    step(&mut app, 0.1);
    app.world_mut().resource_mut::<Running>().0 = false;
    assert!(step(&mut app, 20.0).is_empty());
    assert_eq!(
        app.world().get::<SkillBook>(caster).unwrap().slots()[0].remaining(),
        2.0
    );
    app.world_mut().resource_mut::<Running>().0 = true;
    app.world_mut().get_mut::<Health>(caster).unwrap().current = 0.0;
    assert!(step(&mut app, 20.0).is_empty());
    assert_eq!(
        app.world().get::<SkillBook>(caster).unwrap().slots()[0].remaining(),
        2.0
    );
}
#[test]
fn missing_targets_retry_without_emitting_stale_hits() {
    let (mut app, caster, target) = fixture();
    step(&mut app, 0.1);
    app.world_mut().despawn(target);
    assert!(step(&mut app, 2.0).is_empty());
    assert_eq!(
        app.world().get::<SkillBook>(caster).unwrap().slots()[0].remaining(),
        0.1
    );
    assert!(step(&mut app, 0.05).is_empty());
}
#[test]
fn removing_book_and_reinserting_empty_book_leaves_no_stale_skills() {
    let (mut app, caster, _) = fixture();
    step(&mut app, 0.1);
    assert_eq!(
        app.world().get::<SkillBook>(caster).unwrap().slots().len(),
        1
    );
    app.world_mut().entity_mut(caster).remove::<SkillBook>();
    assert!(step(&mut app, 3.0).is_empty());
    app.world_mut()
        .entity_mut(caster)
        .insert(SkillBook::default());
    assert!(step(&mut app, 3.0).is_empty());
    assert!(
        app.world()
            .get::<SkillBook>(caster)
            .unwrap()
            .slots()
            .is_empty()
    );
}

#[test]
fn composed_cast_keeps_catalog_identity_after_unlearned_slots_are_removed() {
    let (mut app, caster, target) = fixture();
    let mut definition = SkillDefinition {
        id: "unused".parse().unwrap(),
        name: "Unused".into(),
        levels: vec![SkillLevel {
            cooldown: 2.0,
            effect: SkillEffect::Composed {
                targeting: SkillTargeting::Single { range: 50.0 },
                payload: SkillPayload {
                    damage: 20.0,
                    damage_kind: SkillDamage::Fire,
                    status: Some(SkillStatus::Chilled),
                    duration: 3.0,
                    lifesteal: 0.0,
                },
                visual: SkillKind::Lightning,
            },
        }],
        role: Default::default(),
        trigger: Default::default(),
    };
    let mut catalog = SkillCatalog {
        skills: vec![definition.clone()],
    };
    definition.id = "learned".parse().unwrap();
    catalog.skills.push(definition);
    app.world_mut()
        .get_mut::<SkillBook>(caster)
        .unwrap()
        .synchronize(&catalog, |id| u32::from(id == "learned"), 1.0, 1.0)
        .unwrap();
    let hits = step(&mut app, 0.1);
    assert_eq!(hits.len(), 1);
    assert_eq!(
        (hits[0].skill, hits[0].actor, hits[0].hit.target),
        (1, caster, target)
    );
    assert_eq!(hits[0].hit.status, Some(SkillStatus::Chilled));
    assert_eq!(hits[0].hit.damage_kind, SkillDamage::Fire);
    app.world_mut().resource_mut::<Running>().0 = false;
    assert!(step(&mut app, 20.0).is_empty());
    app.world_mut().resource_mut::<Running>().0 = true;
    assert_eq!(step(&mut app, 20.0).len(), 1);
}
