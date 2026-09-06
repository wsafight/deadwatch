use super::*;
use crate::*;
use survivors_core::{Health, WorldPosition};

#[test]
fn default_composition_respects_host_stage_gates() {
    #[derive(Resource, Default)]
    struct Running(bool);
    let mut app = App::new();
    app.add_plugins((
        survivors_core::SurvivorsCorePlugin::default(),
        PickupSystemsPlugin,
    ))
    .init_resource::<Running>()
    .configure_sets(
        FixedUpdate,
        survivors_core::SimulationStage::Resolve.run_if(|running: Res<Running>| running.0),
    );
    app.world_mut()
        .spawn((Player, WorldPosition::default(), Health::new(100.0)));
    let gem = app
        .world_mut()
        .spawn((
            ExperienceGem { value: 3 },
            PickupAge::default(),
            WorldPosition::default(),
        ))
        .id();
    app.world_mut().run_schedule(FixedUpdate);
    assert!(app.world().get::<ExperienceGem>(gem).is_some());
    app.world_mut().resource_mut::<Running>().0 = true;
    app.world_mut().run_schedule(FixedUpdate);
    assert!(app.world().get::<InactiveExperienceGem>(gem).is_some());
    assert_eq!(
        app.world()
            .resource::<Messages<ExperienceCollected>>()
            .len(),
        1
    );
}

fn app() -> App {
    let mut app = App::new();
    app.add_plugins(PickupPlugin).add_systems(
        Update,
        (collect_healing_pickups, collect_experience_pickups).chain(),
    );
    app
}

#[test]
fn invalid_settings_and_healing_do_not_consume_a_pickup() {
    let mut app = app();
    app.world_mut().spawn((
        Player,
        WorldPosition::default(),
        Health {
            current: 50.0,
            max: 100.0,
        },
    ));
    let pickup = app
        .world_mut()
        .spawn((HealingPickup { amount: f32::NAN }, WorldPosition::default()))
        .id();
    app.update();
    assert!(app.world().get::<HealingPickup>(pickup).is_some());
    app.world_mut()
        .get_mut::<HealingPickup>(pickup)
        .unwrap()
        .amount = 20.0;
    app.world_mut()
        .resource_mut::<PickupSettings>()
        .heal_collect_radius = -10.0;
    app.update();
    assert!(app.world().get::<HealingPickup>(pickup).is_some());
    assert!(
        app.world()
            .resource::<Messages<HealingCollected>>()
            .is_empty()
    );
}

#[test]
fn dead_players_collect_nothing_and_full_players_preserve_healing() {
    for current in [0.0, 100.0] {
        let mut app = app();
        let player = app
            .world_mut()
            .spawn((
                Player,
                WorldPosition::default(),
                Health {
                    current,
                    max: 100.0,
                },
            ))
            .id();
        let pickup = app
            .world_mut()
            .spawn((HealingPickup { amount: 20.0 }, WorldPosition::default()))
            .id();
        let gem = app
            .world_mut()
            .spawn((ExperienceGem { value: 7 }, WorldPosition::default()))
            .id();
        app.update();
        assert_eq!(app.world().get::<Health>(player).unwrap().current, current);
        assert!(app.world().get::<HealingPickup>(pickup).is_some());
        assert!(
            app.world()
                .resource::<Messages<HealingCollected>>()
                .is_empty()
        );
        assert_eq!(
            app.world().get::<ExperienceGem>(gem).is_some(),
            current == 0.0
        );
    }
}

#[test]
fn collection_emits_effective_healing_and_exact_experience_once() {
    let mut app = app();
    app.world_mut().spawn((
        Player,
        WorldPosition::default(),
        Health {
            current: 95.0,
            max: 100.0,
        },
    ));
    let pickup = app
        .world_mut()
        .spawn((HealingPickup { amount: 20.0 }, WorldPosition::default()))
        .id();
    app.world_mut()
        .spawn((ExperienceGem { value: 42 }, WorldPosition::default()));
    app.update();
    let healing: Vec<_> = app
        .world_mut()
        .resource_mut::<Messages<HealingCollected>>()
        .drain()
        .map(|event| event.amount)
        .collect();
    let experience: Vec<_> = app
        .world_mut()
        .resource_mut::<Messages<ExperienceCollected>>()
        .drain()
        .map(|event| event.value)
        .collect();
    assert_eq!(healing, [5.0]);
    assert_eq!(experience, [42]);
    assert!(app.world().get::<InactiveHealingPickup>(pickup).is_some());
    app.update();
    assert!(
        app.world()
            .resource::<Messages<HealingCollected>>()
            .is_empty()
    );
    assert!(
        app.world()
            .resource::<Messages<ExperienceCollected>>()
            .is_empty()
    );
}

#[test]
fn expired_experience_is_consolidated_without_loss() {
    let mut app = App::new();
    app.add_plugins(PickupPlugin)
        .init_resource::<Time<Fixed>>()
        .add_systems(
            Update,
            (enforce_pickup_budgets, consolidate_experience).chain(),
        );
    let survivor = app
        .world_mut()
        .spawn((ExperienceGem { value: 5 }, PickupAge::default(), SimId(2)))
        .id();
    let expired = app
        .world_mut()
        .spawn((ExperienceGem { value: 9 }, PickupAge(91.0), SimId(1)))
        .id();
    app.update();
    assert_eq!(
        app.world().get::<ExperienceGem>(survivor).unwrap().value,
        14
    );
    assert!(app.world().get::<InactiveExperienceGem>(expired).is_some());
    assert_eq!(app.world().resource::<OverflowExperience>().0, 0);
}
