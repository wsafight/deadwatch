use super::*;
use survivors_core::{DamageKind, StackPolicy};

const FRIEND: Allegiance = Allegiance {
    team: 1,
    hostile_to: 2,
};
const ENEMY: Allegiance = Allegiance {
    team: 2,
    hostile_to: 1,
};

fn impact(amount: f32) -> CombatImpact<u8> {
    CombatImpact {
        damage: DamagePacket {
            amount,
            kind: DamageKind::Physical,
            critical_chance: 0.0,
            critical_multiplier: 2.0,
        },
        effect: Some(EffectSpec {
            kind: 1,
            duration: 2.0,
            period: Some(0.5),
            maximum_stacks: 3,
            policy: StackPolicy::Stack,
        }),
        impulse: Vec2::X * 10.0,
        maximum_impulse: 15.0,
    }
}
struct Fixture {
    entity: Entity,
    owner: Entity,
    health: Health,
    actor: Combatant<u8>,
    barrier: Barrier,
}
impl Fixture {
    fn new() -> Self {
        let mut world = World::new();
        let mut barrier = Barrier::default();
        barrier.configure(20.0);
        barrier.refill();
        Self {
            entity: world.spawn_empty().id(),
            owner: world.spawn_empty().id(),
            health: Health::new(100.0),
            actor: Combatant::default(),
            barrier,
        }
    }
    fn resolve(
        &mut self,
        impact: CombatImpact<u8>,
        allegiance: Allegiance,
        roll: f32,
    ) -> Result<Option<HitResolution<u8>>, &'static str> {
        resolve_hit(
            HitTarget {
                entity: self.entity,
                allegiance: ENEMY,
                health: &mut self.health,
                combatant: &mut self.actor,
                barrier: Some(&mut self.barrier),
            },
            HitSource {
                owner: Some(self.owner),
                allegiance,
                tag: 42,
            },
            impact,
            roll,
        )
    }
}
#[test]
fn defense_then_shield_then_health_and_status() {
    let mut f = Fixture::new();
    f.actor.defense.armor = 100.0;
    let hit = f.resolve(impact(24.0), FRIEND, 0.5).unwrap().unwrap();
    assert_eq!((hit.amount, hit.absorbed), (0.0, 12.0));
    assert_eq!((f.health.current, f.barrier.current()), (100.0, 8.0));
    assert!(f.actor.effects.get(1).is_none());
    assert_eq!(f.actor.impulse, Vec2::ZERO);
    assert!(!hit.fatal);
    let hit = f.resolve(impact(24.0), FRIEND, 0.5).unwrap().unwrap();
    assert_eq!((hit.amount, hit.absorbed), (4.0, 8.0));
    assert_eq!(f.health.current, 96.0);
    assert_eq!(f.actor.effects.get(1).unwrap().stacks(), 1);
    assert_eq!(f.actor.impulse, Vec2::X * 10.0);
}
#[test]
fn fatal_hit_reports_actual_damage_once_and_retains_source() {
    let mut f = Fixture::new();
    let hit = f.resolve(impact(1000.0), FRIEND, 0.5).unwrap().unwrap();
    assert_eq!((hit.amount, hit.absorbed), (100.0, 20.0));
    assert!(hit.fatal);
    assert_eq!(hit.source.tag, 42);
    assert_eq!(hit.source.owner, Some(f.owner));
    assert_eq!(hit.target, f.entity);
    assert!(f.resolve(impact(1000.0), FRIEND, 0.5).unwrap().is_none());
}
#[test]
fn invalid_effect_packet_and_target_do_not_partially_consume_shield() {
    let mut f = Fixture::new();
    for amount in [f32::NAN, f32::INFINITY, 0.0, -1.0] {
        assert!(f.resolve(impact(amount), FRIEND, 0.5).is_err());
    }
    let mut invalid = impact(30.0);
    invalid.effect.as_mut().unwrap().duration = f32::NAN;
    assert!(f.resolve(invalid, FRIEND, 0.5).is_err());
    for roll in [f32::NAN, -0.1, 1.0] {
        assert!(f.resolve(impact(30.0), FRIEND, roll).is_err());
    }
    assert_eq!((f.health.current, f.barrier.current()), (100.0, 20.0));
    assert!(f.actor.effects.get(1).is_none());
    f.health.current = f32::NAN;
    assert!(f.resolve(impact(30.0), FRIEND, 0.5).is_err());
    assert_eq!(f.barrier.current(), 20.0);
}
#[test]
fn allied_and_self_hits_are_rejected_before_mutation() {
    let mut f = Fixture::new();
    assert!(f.resolve(impact(1000.0), ENEMY, 0.5).unwrap().is_none());
    f.owner = f.entity;
    assert!(f.resolve(impact(1000.0), FRIEND, 0.5).unwrap().is_none());
    assert_eq!((f.health.current, f.barrier.current()), (100.0, 20.0));
}
#[test]
fn critical_and_impulse_cap_are_explicit() {
    let mut f = Fixture::new();
    let mut hit = impact(30.0);
    hit.damage.critical_chance = 1.0;
    f.actor.impulse = Vec2::X * 12.0;
    let result = f.resolve(hit, FRIEND, 0.5).unwrap().unwrap();
    assert!(result.critical);
    assert_eq!(result.amount, 40.0);
    assert_eq!(f.actor.impulse, Vec2::X * 15.0);
}
