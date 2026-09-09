use super::*;

fn definition() -> ProjectileDefinition {
    ProjectileDefinition {
        pattern: ShotPattern::Aimed,
        radius: 2.0,
        speed: 100.0,
        lifetime: 1.0,
        range: 200.0,
        spread: 0.1,
    }
}
fn volley(definition: &ProjectileDefinition, count: u32) -> ProjectileVolley<'_> {
    ProjectileVolley {
        definition,
        origin: Vec2::ZERO,
        base_angle: 0.0,
        weapon: 0,
        count,
        damage: 10.0,
        pierce: 0,
    }
}

#[test]
fn rejected_volley_preserves_budget_pool_and_world() {
    let mut world = World::new();
    let pooled = world.spawn(InactiveProjectile).id();
    let mut available = [pooled].into_iter();
    let mut budget = 1;
    let mut definition = definition();
    assert!(!spawn_volley(
        &mut world.commands(),
        &mut available,
        &mut budget,
        volley(&definition, 2),
    ));
    definition.speed = f32::NAN;
    assert!(!spawn_volley(
        &mut world.commands(),
        &mut available,
        &mut budget,
        volley(&definition, 1),
    ));
    world.flush();
    assert_eq!(budget, 1);
    assert_eq!(available.next(), Some(pooled));
    assert!(world.get::<InactiveProjectile>(pooled).is_some());
    assert_eq!(world.query::<&Projectile>().iter(&world).count(), 0);
}

#[test]
fn multiple_volleys_reuse_each_pooled_entity_once_and_reset_state() {
    let mut world = World::new();
    let pooled = world.spawn(InactiveProjectile).id();
    let mut available = [pooled].into_iter();
    let mut budget = 3;
    let definition = definition();
    for count in [1, 2] {
        assert!(spawn_volley(
            &mut world.commands(),
            &mut available,
            &mut budget,
            volley(&definition, count),
        ));
    }
    world.flush();
    assert_eq!(budget, 0);
    assert_eq!(world.query::<&Projectile>().iter(&world).count(), 3);
    assert!(world.get::<InactiveProjectile>(pooled).is_none());
    assert_eq!(world.get::<Velocity>(pooled).unwrap().0, Vec2::X * 100.0);
    world.entity_mut(pooled).insert(SimId(99));
    release_projectile(&mut world.commands(), pooled);
    world.flush();
    assert!(world.get::<InactiveProjectile>(pooled).is_some());
    assert!(world.get::<Projectile>(pooled).is_none());
    assert!(world.get::<WorldPosition>(pooled).is_none());
    assert!(world.get::<SimId>(pooled).is_none());
    assert!(world.get::<RunEntity>(pooled).is_none());
}
