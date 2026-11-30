use super::*;
use bevy::{input::InputPlugin, state::app::StatesPlugin, time::TimeUpdateStrategy};
use std::time::Duration;

fn app() -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        StatesPlugin,
        InputPlugin,
        AssetPlugin::default(),
        survivors_core::SurvivorsCorePlugin::default(),
    ))
    .init_state::<GameState>()
    .add_plugins(GamePlugin)
    .insert_resource(profile::Profile::memory(profile::ProfileData::default()))
    .init_resource::<crate::diagnostics::Benchmark>()
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
        1.0 / 60.0,
    )));
    app
}
#[test]
fn startup_and_pause_keep_an_idle_player_alive() {
    let mut app = app();
    for _ in 0..10 {
        app.update();
    }
    let initial = app
        .world_mut()
        .query_filtered::<&Health, With<Player>>()
        .single(app.world())
        .unwrap()
        .current;
    assert_eq!(initial, GameplayConfig::default().player.health);
    app.world_mut()
        .resource_mut::<NextState<GameState>>()
        .set(GameState::Paused);
    app.update();
    let elapsed = app.world().resource::<RunStats>().elapsed;
    for _ in 0..10 {
        app.update();
    }
    assert_eq!(app.world().resource::<RunStats>().elapsed, elapsed);
    app.world_mut()
        .resource_mut::<NextState<GameState>>()
        .set(GameState::Playing);
    app.update();
    assert!(app.world().resource::<RunStats>().elapsed > elapsed);
}

#[test]
fn skill_benchmark_starts_with_maximum_ranks_without_touching_profile() {
    let mut app = app();
    app.insert_resource(crate::diagnostics::Benchmark::parse("skills-low").unwrap());
    for _ in 0..10 {
        app.update();
    }
    let build = app.world().resource::<PlayerBuild>();
    let maxed = build
        .skills
        .skills
        .iter()
        .filter(|skill| {
            skill.role == survivors_gameplay::skills::SkillRole::Active
                && build.rank(skill.id.as_str()) == skill.levels.len() as u32
        })
        .count();
    assert!(maxed >= 4);
    let book = app
        .world_mut()
        .query_filtered::<&survivors_gameplay::skills::SkillBook, With<Player>>()
        .single(app.world())
        .unwrap();
    assert_eq!(book.slots().len(), 4);
    assert_eq!(app.world().resource::<profile::Profile>().saves(), 0);
}
#[test]
fn boss_absence_alone_is_not_a_victory() {
    let mut app = App::new();
    app.init_resource::<NextState<GameState>>()
        .insert_resource(objective::RunObjective {
            boss_spawned: true,
            ..default()
        })
        .add_systems(Update, objective::detect_victory);
    app.world_mut().spawn((Player, Health::new(100.0)));
    app.update();
    assert!(matches!(
        app.world().resource::<NextState<GameState>>(),
        NextState::Unchanged
    ));
    app.world_mut()
        .resource_mut::<objective::RunObjective>()
        .boss_defeated = true;
    app.update();
    assert!(matches!(
        app.world().resource::<NextState<GameState>>(),
        NextState::Pending(GameState::Victory)
    ));
}

#[test]
fn menu_start_pause_return_and_second_start_are_isolated() {
    use profile::slots::ProfileSlotRequest;
    use survivors_gameplay::session::{SessionCommand, SessionRequest};
    let mut app = app();
    app.insert_state(GameState::Menu);
    for _ in 0..120 {
        app.update();
    }
    assert_eq!(app.world().resource::<RunStats>().elapsed, 0.0);
    assert_eq!(app.world().resource::<profile::Profile>().saves(), 0);
    assert!(
        app.world_mut()
            .query_filtered::<Entity, With<RunEntity>>()
            .iter(app.world())
            .next()
            .is_none()
    );
    app.world_mut().write_message(ProfileSlotRequest::Start);
    app.world_mut().write_message(ProfileSlotRequest::Start);
    app.update();
    assert_eq!(
        *app.world().resource::<State<GameState>>().get(),
        GameState::Playing
    );
    assert_eq!(app.world().resource::<profile::Profile>().saves(), 1);
    assert_eq!(
        app.world_mut()
            .query_filtered::<Entity, With<Player>>()
            .iter(app.world())
            .count(),
        1
    );
    app.world_mut()
        .write_message(SessionRequest(SessionCommand::Pause));
    app.update();
    app.world_mut()
        .write_message(SessionRequest(SessionCommand::Resume));
    app.update();
    assert_eq!(app.world().resource::<profile::Profile>().saves(), 1);
    app.world_mut()
        .write_message(SessionRequest(SessionCommand::Pause));
    app.update();
    app.world_mut()
        .write_message(SessionRequest(SessionCommand::ReturnToMenu));
    app.update();
    assert_eq!(
        *app.world().resource::<State<GameState>>().get(),
        GameState::Menu
    );
    assert!(app.world().resource::<profile::ProfileRun>().0.is_none());
    assert!(
        app.world_mut()
            .query_filtered::<Entity, With<RunEntity>>()
            .iter(app.world())
            .next()
            .is_none()
    );
    assert_eq!(
        app.world()
            .resource::<profile::Profile>()
            .data()
            .progress
            .counter("runs"),
        0
    );
    app.world_mut().write_message(ProfileSlotRequest::Start);
    app.update();
    assert_eq!(app.world().resource::<profile::Profile>().saves(), 2);
    assert_eq!(app.world().resource::<profile::ProfileRun>().0, Some(2));
}

#[test]
fn failed_run_reservation_returns_to_menu_without_spawning_actors() {
    let dir = tempfile::tempdir().unwrap();
    let parent = dir.path().join("not-a-directory");
    std::fs::write(&parent, b"keep").unwrap();
    let mut app = app();
    app.insert_state(GameState::Menu)
        .insert_resource(profile::Profile::load(
            Some(survivors_core::SaveStore::new(parent.join("profile.json"))),
            profile::ProfileData::default(),
        ));
    // Force the library transition too: the startup adapter must still reject it.
    app.update();
    app.world_mut()
        .write_message(survivors_gameplay::session::SessionRequest(
            survivors_gameplay::session::SessionCommand::Start,
        ));
    app.update();
    app.update();
    assert_eq!(
        *app.world().resource::<State<GameState>>().get(),
        GameState::Menu
    );
    assert!(
        app.world_mut()
            .query_filtered::<Entity, With<RunEntity>>()
            .iter(app.world())
            .next()
            .is_none()
    );
    assert_eq!(app.world().resource::<profile::Profile>().saves(), 0);
    assert_eq!(std::fs::read(parent).unwrap(), b"keep");
}

#[test]
fn defeated_feedback_survives_pool_release_and_is_emitted_once() {
    use survivors_gameplay::ActorDefeated;
    let mut app = App::new();
    app.init_resource::<GameplayConfig>()
        .init_resource::<RunRng>()
        .init_resource::<RunStats>()
        .init_resource::<EnemyDropTables>()
        .init_resource::<objective::RunObjective>()
        .init_resource::<OverflowExperience>()
        .init_resource::<OverflowGold>()
        .init_resource::<PlayerBuild>()
        .init_resource::<framework::FrameworkConfig>()
        .add_message::<ActorDefeated>()
        .add_message::<DamageMessage>()
        .add_message::<EnemySkillEvent>()
        .add_systems(Update, resolve_enemy_deaths);
    let position = Vec2::new(60.0, 90.0);
    let enemy = app
        .world_mut()
        .spawn((
            Enemy {
                speed: 10.0,
                contact_damage: 1.0,
                experience: 8,
                kind: EnemyKind::Walker,
            },
            WorldPosition(position),
            Health {
                current: 0.0,
                max: 10.0,
            },
            Elite,
        ))
        .id();
    app.update();
    assert!(app.world().get::<InactiveEnemy>(enemy).is_some());
    assert!(app.world().get::<WorldPosition>(enemy).is_none());
    let events: Vec<_> = app
        .world_mut()
        .resource_mut::<Messages<ActorDefeated>>()
        .drain()
        .collect();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].position, position);
    assert_eq!(events[0].importance, 1);
    app.update();
    assert!(app.world().resource::<Messages<ActorDefeated>>().is_empty());
}

#[test]
fn muzzle_feedback_requires_a_target_and_an_accepted_volley() {
    use survivors_gameplay::{WeaponFired, weapons::ProjectilePoolStats};
    let mut app = App::new();
    app.init_resource::<Time<Fixed>>()
        .init_resource::<WeaponCatalog>()
        .init_resource::<PlayerBuild>()
        .init_resource::<EnemySpatialIndex>()
        .init_resource::<Arsenal>()
        .init_resource::<ProjectilePoolStats>()
        .init_resource::<RunStats>()
        .add_message::<WeaponFired>()
        .add_systems(Update, automatic_fire);
    app.world_mut().spawn((Player, WorldPosition::default()));
    app.update();
    assert!(app.world().resource::<Messages<WeaponFired>>().is_empty());
    let position = Vec2::new(100.0, 0.0);
    let enemy = app
        .world_mut()
        .spawn((
            Enemy {
                speed: 10.0,
                contact_damage: 1.0,
                experience: 8,
                kind: EnemyKind::Walker,
            },
            WorldPosition(position),
            Health::new(10.0),
            battle::HOSTILE,
        ))
        .id();
    app.world_mut()
        .resource_mut::<EnemySpatialIndex>()
        .rebuild(96.0, [(enemy, position)].into_iter());
    app.world_mut()
        .resource_mut::<Time<Fixed>>()
        .advance_by(Duration::from_secs_f32(0.1));
    let budget = app.world().resource::<WeaponCatalog>().max_projectiles;
    app.world_mut()
        .resource_mut::<WeaponCatalog>()
        .max_projectiles = 0;
    app.update();
    assert!(app.world().resource::<Messages<WeaponFired>>().is_empty());
    app.world_mut()
        .resource_mut::<WeaponCatalog>()
        .max_projectiles = budget;
    app.update();
    let events: Vec<_> = app
        .world_mut()
        .resource_mut::<Messages<WeaponFired>>()
        .drain()
        .collect();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].position, Vec2::ZERO);
    assert_eq!(events[0].direction, Vec2::X);
    assert!(
        app.world_mut()
            .query::<&Projectile>()
            .iter(app.world())
            .next()
            .is_some()
    );
}

#[test]
fn skill_clocks_pause_and_new_runs_reset_skills_and_shield() {
    use survivors_gameplay::{
        session::{SessionCommand, SessionRequest},
        skills::{Barrier, SkillBook},
    };
    let mut app = app();
    for _ in 0..4 {
        app.update();
    }
    for id in ["lightning", "ward"] {
        let mut build = app.world_mut().resource_mut::<PlayerBuild>();
        if build.rank(id) == 0 {
            build.upgrade(id).unwrap();
        }
    }
    app.update();
    let player = app
        .world_mut()
        .query_filtered::<Entity, With<Player>>()
        .single(app.world())
        .unwrap();
    assert_eq!(
        app.world().get::<SkillBook>(player).unwrap().slots().len(),
        2
    );
    app.world_mut()
        .write_message(SessionRequest(SessionCommand::Pause));
    app.update();
    let cooldown = app.world().get::<SkillBook>(player).unwrap().slots()[1].remaining();
    for _ in 0..20 {
        app.update();
    }
    assert_eq!(
        app.world().get::<SkillBook>(player).unwrap().slots()[1].remaining(),
        cooldown
    );
    app.world_mut()
        .write_message(SessionRequest(SessionCommand::ReturnToMenu));
    app.update();
    assert!(app.world().get_entity(player).is_err());
    app.world_mut()
        .write_message(profile::slots::ProfileSlotRequest::Start);
    for _ in 0..3 {
        app.update();
    }
    let player = app
        .world_mut()
        .query_filtered::<Entity, With<Player>>()
        .single(app.world())
        .unwrap();
    assert_eq!(
        app.world().get::<SkillBook>(player).unwrap().slots().len(),
        1,
        "the new run keeps only the default loadout skill"
    );
    assert_eq!(app.world().resource::<PlayerBuild>().rank("lightning"), 1);
    assert_eq!(app.world().resource::<PlayerBuild>().rank("ward"), 0);
    assert_eq!(app.world().get::<Barrier>(player).unwrap().current(), 0.0);
}
