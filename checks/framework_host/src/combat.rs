use bevy::prelude::*;
use survivors_core::{
    Allegiance, DamagePacket, Defense, EffectSpec, Health, StackPolicy, SurvivorsCorePlugin,
    WorldPosition,
};
use survivors_gameplay::{SimId, combat::*, skills::*};

#[derive(Resource, Default)]
struct Targets(Vec<Entity>);
impl SkillSpatialIndex for Targets {
    fn candidates(&self, _: Vec2, _: f32) -> impl Iterator<Item = Entity> {
        self.0.iter().copied()
    }
}

/// Independent no-render host: own IDs, catalog, spatial provider and damage policy.
pub(super) fn verify() -> Result<(), String> {
    let mut book = SkillBook::default();
    let catalog: SkillCatalog =
        ron::from_str(include_str!("../skills.ron")).map_err(|e| e.to_string())?;
    book.synchronize(&catalog, |_| 1, 1.0, 1.0)?;
    let mut app = App::new();
    app.add_plugins((
        SurvivorsCorePlugin::default(),
        SkillPlugin::<Targets>::default(),
    ))
    .init_resource::<Targets>();
    let caster = app
        .world_mut()
        .spawn((
            book,
            Health::new(100.0),
            WorldPosition::default(),
            SimId(1),
            Allegiance {
                team: 1,
                hostile_to: 2,
            },
        ))
        .id();
    let victim = app
        .world_mut()
        .spawn((
            Health::new(100.0),
            WorldPosition(Vec2::X),
            SimId(2),
            Allegiance {
                team: 2,
                hostile_to: 1,
            },
            Combatant::<u8> {
                defense: Defense {
                    armor: 100.0,
                    fire_resistance: 0.5,
                },
                ..default()
            },
        ))
        .id();
    let secondary = app
        .world_mut()
        .spawn((
            Health::new(100.0),
            WorldPosition(Vec2::new(40.0, 0.0)),
            SimId(3),
            Allegiance {
                team: 2,
                hostile_to: 1,
            },
            Combatant::<u8> {
                defense: Defense {
                    armor: 100.0,
                    fire_resistance: 0.5,
                },
                ..default()
            },
        ))
        .id();
    app.world_mut()
        .resource_mut::<Targets>()
        .0
        .extend([secondary, victim]);
    app.world_mut()
        .resource_mut::<Time<Fixed>>()
        .advance_by(std::time::Duration::from_secs_f32(0.1));
    app.world_mut().run_schedule(FixedUpdate);
    let hits: Vec<_> = app
        .world_mut()
        .resource_mut::<Messages<SkillCastHit>>()
        .drain()
        .collect();
    assert_eq!(hits.len(), 4);
    assert_eq!(
        hits.iter().map(|hit| hit.skill).collect::<Vec<_>>(),
        [0, 0, 1, 2]
    );
    let world = app.world_mut();
    let mut query = world.query::<(&mut Health, &mut Combatant<u8>, &Allegiance)>();
    for hit in hits {
        assert_eq!(hit.actor, caster);
        let (mut health, mut actor, allegiance) = query
            .get_mut(world, hit.hit.target)
            .map_err(|e| e.to_string())?;
        let result = resolve_hit(
            HitTarget {
                entity: hit.hit.target,
                allegiance: *allegiance,
                health: &mut health,
                combatant: &mut actor,
                barrier: None,
            },
            HitSource {
                owner: Some(hit.actor),
                allegiance: hit.allegiance,
                tag: &catalog.skills[hit.skill].id,
            },
            CombatImpact {
                damage: DamagePacket {
                    amount: hit.hit.damage,
                    kind: hit.hit.damage_kind.into(),
                    critical_chance: 0.0,
                    critical_multiplier: 1.0,
                },
                effect: hit.hit.status.map(|status| EffectSpec {
                    kind: match status {
                        SkillStatus::Burning => 10,
                        SkillStatus::Chilled => 20,
                        SkillStatus::Shocked => 30,
                        SkillStatus::Marked => 40,
                        SkillStatus::Fragile => 50,
                    },
                    duration: hit.hit.duration,
                    period: None,
                    maximum_stacks: 1,
                    policy: StackPolicy::Refresh,
                }),
                impulse: Vec2::ZERO,
                maximum_impulse: 0.0,
            },
            0.5,
        )?
        .ok_or("host hit unexpectedly rejected")?;
        assert_eq!(result.source.tag, &catalog.skills[hit.skill].id);
    }
    assert_eq!(world.get::<Health>(victim).unwrap().current, 81.0);
    assert_eq!(world.get::<Health>(secondary).unwrap().current, 97.0);
    let effects = &world.get::<Combatant<u8>>(victim).unwrap().effects;
    assert!(effects.get(10).is_some() && effects.get(20).is_some());
    Ok(())
}
