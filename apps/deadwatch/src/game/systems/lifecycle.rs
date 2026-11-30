use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::app_state::GameState;

use super::super::{
    Arsenal, Collider, Facing, GameplayConfig, Health, Invulnerability, PendingLevelUps, Player,
    PlayerBuild, RunEntity, RunRng, RunStats, SpawnDirector, UpgradeChoices, Velocity,
    WaveDirector, WeaponCatalog, WorldPosition,
};

use survivors_gameplay::session::{SessionCommand, SessionRequest};
pub use survivors_gameplay::weapons::tick_lifetimes;

#[derive(SystemParam)]
pub(crate) struct RunStart<'w> {
    overflow: ResMut<'w, super::super::OverflowExperience>,
    overflow_gold: ResMut<'w, super::super::OverflowGold>,
    kit: ResMut<'w, super::super::RunKit>,
    inventory: ResMut<'w, survivors_gameplay::metagame::ItemInventory>,
    overdrive: ResMut<'w, survivors_gameplay::skills::Overdrive>,
    augments: ResMut<'w, survivors_gameplay::builds::AugmentState>,
    chests: ResMut<'w, super::super::chests::ChestState>,
}

#[derive(SystemParam)]
pub(crate) struct RunMessages<'w> {
    damage: ResMut<'w, Messages<super::super::DamageMessage>>,
    applied: ResMut<'w, Messages<super::super::DamageApplied>>,
    feedback: ResMut<'w, Messages<super::super::battle::HitFeedback>>,
    experience: ResMut<'w, Messages<survivors_gameplay::pickups::ExperienceCollected>>,
    healing: ResMut<'w, Messages<survivors_gameplay::pickups::HealingCollected>>,
    gold: ResMut<'w, Messages<survivors_gameplay::pickups::GoldCollected>>,
    pulses: ResMut<'w, Messages<survivors_gameplay::abilities::AbilityPulse>>,
    ability_healing: ResMut<'w, Messages<survivors_gameplay::abilities::AbilityHealing>>,
    fired: ResMut<'w, Messages<survivors_gameplay::WeaponFired>>,
    defeated: ResMut<'w, Messages<survivors_gameplay::ActorDefeated>>,
    skill_feedback: ResMut<'w, Messages<survivors_gameplay::skills::SkillFeedback>>,
    skill_hits: ResMut<'w, Messages<survivors_gameplay::skills::SkillCastHit>>,
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn ensure_run_exists(
    mut commands: Commands,
    config: Res<GameplayConfig>,
    framework: Res<super::super::framework::FrameworkConfig>,
    mut stats: ResMut<RunStats>,
    mut spawn_director: ResMut<SpawnDirector>,
    mut wave_director: ResMut<WaveDirector>,
    catalog: Res<WeaponCatalog>,
    mut arsenal: ResMut<Arsenal>,
    mut build: ResMut<PlayerBuild>,
    mut pending_level_ups: ResMut<PendingLevelUps>,
    mut upgrade_choices: ResMut<UpgradeChoices>,
    mut run_rng: ResMut<RunRng>,
    players: Query<Entity, With<Player>>,
    mut extras: RunStart,
    mut messages: RunMessages,
    profile: (
        Res<super::super::profile::Profile>,
        Res<super::super::replay::ReplaySession>,
        Res<crate::diagnostics::Benchmark>,
    ),
) {
    if !players.is_empty() {
        return;
    }
    let benchmark_profile = super::super::profile::ProfileData::for_catalog(&framework.metagame);
    let maximum_skills = profile.2.0.is_some_and(|workload| workload.maximum_skills);
    let profile = if profile.2.0.is_some() {
        &benchmark_profile
    } else {
        profile
            .1
            .replay
            .as_ref()
            .map_or(profile.0.data(), |r| &r.0.metadata.profile)
    };

    run_rng.reset(config.run_seed);
    extras.overflow.0 = 0;
    extras.overflow_gold.0 = 0;
    messages.damage.clear();
    messages.applied.clear();
    messages.feedback.clear();
    messages.experience.clear();
    messages.healing.clear();
    messages.gold.clear();
    messages.pulses.clear();
    messages.ability_healing.clear();
    messages.fired.clear();
    messages.defeated.clear();
    messages.skill_feedback.clear();
    messages.skill_hits.clear();
    stats.reset(run_rng.seed(), &config.progression);
    spawn_director
        .reset(config.spawning.pacing())
        .expect("validated spawn pacing");
    wave_director.reset(
        config.waves.schedule().expect("validated wave schedule"),
        config
            .waves
            .elite_cadence()
            .expect("validated elite cadence"),
    );
    let snapshot = profile
        .progress
        .snapshot(&framework.metagame)
        .unwrap_or_else(|error| {
            warn!("Profile not applied to this run: {error}");
            benchmark_profile
                .progress
                .snapshot(&framework.metagame)
                .expect("valid default loadout")
        });
    let starting_weapons = framework
        .metagame
        .loadout(snapshot.selected.as_str())
        .map(|loadout| loadout.starting_weapons.as_slice())
        .unwrap_or(&[]);
    *arsenal = Arsenal::with_weapons(&catalog, starting_weapons);
    *build = PlayerBuild::new(&framework, &snapshot.effects).expect("validated run modifiers");
    *extras.kit = super::super::RunKit {
        loadout: Some(snapshot.selected.clone()),
        mastery: snapshot.mastery,
        rerolls: snapshot.rerolls,
        remaining_rerolls: snapshot.rerolls,
        cascade: snapshot.cascade,
        pockets: snapshot.pockets,
    };
    *extras.inventory = survivors_gameplay::metagame::ItemInventory::with_slots(
        (8 + snapshot.pockets as usize).min(12),
    );
    for id in &snapshot.starting_items {
        let unique = framework
            .items
            .get(id.as_str())
            .is_some_and(|item| item.unique);
        let _ = extras.inventory.add(id.clone(), unique);
    }
    let _ = build.apply_item_modifiers(&extras.inventory.modifiers(&framework.items));
    *extras.augments = survivors_gameplay::builds::AugmentState::default();
    *extras.chests = super::super::chests::ChestState::new(&framework.chests);
    *extras.overdrive = survivors_gameplay::skills::Overdrive::from_catalog(
        &framework.skills,
        framework
            .metagame
            .loadout(snapshot.selected.as_str())
            .and_then(|d| d.overdrive.as_ref()),
    );
    if snapshot.mastery >= 10 {
        extras.overdrive.energy = 0.25;
    }
    if let Some(loadout) = framework.metagame.loadout(snapshot.selected.as_str()) {
        let ranks = if snapshot.mastery >= 3 { 2 } else { 1 };
        for skill in loadout.opening_skills() {
            while build.rank(skill.as_str()) < ranks {
                if build.upgrade(skill.as_str()).is_err() {
                    break;
                }
            }
        }
        // Grant Rank 1 of the hero's innate signature talent from the very start of the run.
        if let Some(unique_id) = &loadout.unique_ability
            && build.rank(unique_id.as_str()) == 0
        {
            let _ = build.upgrade(unique_id.as_str());
        }
    }
    if maximum_skills {
        let mut filled = 0;
        for skill in &framework.skills.skills {
            if skill.role != survivors_gameplay::skills::SkillRole::Active {
                continue;
            }
            for _ in build.rank(skill.id.as_str())..skill.levels.len() as u32 {
                build
                    .upgrade(skill.id.as_str())
                    .expect("validated skill upgrades");
            }
            filled += 1;
            if filled == 4 {
                break;
            }
        }
    }
    *pending_level_ups = PendingLevelUps::default();
    upgrade_choices.clear().expect("upgrade revision available");

    let dodge_max = super::super::unique::max_dodge_charges(&config, &build);
    commands.spawn((
        Player,
        RunEntity,
        Health::new(config.player.health + build.stat("health")),
        super::super::unique::UniqueState {
            dodge_charges: dodge_max,
            dodge_max,
            ..Default::default()
        },
        Invulnerability::default(),
        Velocity::default(),
        Facing::default(),
        Collider {
            radius: config.player.radius,
        },
        WorldPosition::default(),
    ));
}

pub fn read_state_keys(
    input: Res<super::super::input::InputFrame>,
    state: Res<State<GameState>>,
    mut requests: MessageWriter<SessionRequest>,
) {
    if input.pause {
        match state.get() {
            GameState::Playing => {
                requests.write(SessionRequest(SessionCommand::Pause));
            }
            GameState::Paused => {
                requests.write(SessionRequest(SessionCommand::Resume));
            }
            GameState::Menu
            | GameState::LevelUp
            | GameState::ChestOpen
            | GameState::MapView
            | GameState::GameOver
            | GameState::Victory => {}
        }
    }

    if matches!(state.get(), GameState::GameOver | GameState::Victory) && input.restart {
        requests.write(SessionRequest(SessionCommand::Restart));
    }
}

#[allow(clippy::type_complexity)]
#[allow(clippy::too_many_arguments)]
pub fn read_player_input(
    mut input: ResMut<super::super::input::InputFrame>,
    config: Res<GameplayConfig>,
    build: Res<PlayerBuild>,
    kit: Res<super::super::RunKit>,
    arena: Res<super::super::map::Arena>,
    overdrive: Res<survivors_gameplay::skills::Overdrive>,
    mut hero_skills: MessageWriter<super::super::hero_powers::HeroSkillTriggered>,
    mut players: Query<
        (
            &mut Velocity,
            &mut Facing,
            &mut WorldPosition,
            Option<&mut super::super::unique::UniqueState>,
            Option<&mut Invulnerability>,
        ),
        With<Player>,
    >,
) {
    let direction = input.movement;
    let dodge_pressed = std::mem::take(&mut input.dodge);
    let hero = super::super::hero_powers::HeroArchetype::from_id(
        kit.loadout.as_ref().map_or("survivor", |id| id.as_str()),
    );

    for (mut velocity, mut facing, mut position, mut unique, mut invuln) in &mut players {
        let gale = unique
            .as_deref()
            .map_or(1.0, |state| super::super::unique::gale_speed(&build, state));
        let runner_passive = if hero == super::super::hero_powers::HeroArchetype::Runner {
            1.15
        } else {
            1.0
        };
        let whiteout = if overdrive.whiteout > 0.0 { 1.18 } else { 1.0 };
        velocity.0 = direction
            * config.player.speed
            * build.stat("movement")
            * gale
            * runner_passive
            * whiteout;
        if dodge_pressed
            && let Some(state) = unique.as_mut()
            && state.dodge_charges > 0
        {
            state.dodge_charges -= 1;
            let origin = position.0;
            let dash = if direction.length_squared() > 0.01 {
                direction.normalize()
            } else if facing.0.length_squared() > 0.01 {
                facing.0.normalize()
            } else {
                Vec2::Y
            };
            let destination = arena.spawn_position(
                origin + dash * (config.player.dodge_distance * hero.dodge_distance_mult()),
                config.player.radius,
            );
            position.0 = destination;
            if let Some(invuln) = invuln.as_mut() {
                invuln.remaining = invuln.remaining.max(0.24);
            }
            hero_skills.write(super::super::hero_powers::HeroSkillTriggered {
                hero,
                origin,
                destination,
            });
        }
        if direction != Vec2::ZERO {
            facing.0 = direction.normalize();
        }
    }
}

pub fn advance_run_clock(time: Res<Time<Fixed>>, mut stats: ResMut<RunStats>) {
    stats.elapsed += time.delta_secs();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::hero_powers::HeroSkillTriggered;
    use crate::game::input::InputFrame;
    use crate::game::unique::UniqueState;
    use std::time::Duration;

    fn input_app(state: GameState) -> App {
        let mut app = App::new();
        app.add_plugins(bevy::state::app::StatesPlugin)
            .insert_state(state)
            .init_resource::<InputFrame>()
            .init_resource::<GameplayConfig>()
            .init_resource::<PlayerBuild>()
            .init_resource::<crate::game::RunKit>()
            .init_resource::<crate::game::map::Arena>()
            .init_resource::<survivors_gameplay::skills::Overdrive>()
            .add_message::<HeroSkillTriggered>()
            .add_message::<SessionRequest>()
            .add_systems(Update, (read_state_keys, read_player_input));
        app
    }

    fn input_player(app: &mut App) -> Entity {
        app.world_mut()
            .spawn((
                Player,
                Velocity::default(),
                Facing::default(),
                WorldPosition::default(),
                UniqueState {
                    dodge_charges: 2,
                    dodge_max: 2,
                    ..Default::default()
                },
                Invulnerability::default(),
            ))
            .id()
    }

    #[test]
    fn movement_input_scales_into_velocity_and_facing() {
        let mut app = input_app(GameState::Playing);
        let player = input_player(&mut app);
        app.world_mut().resource_mut::<InputFrame>().movement = Vec2::X;
        app.update();
        let velocity = app.world().get::<Velocity>(player).unwrap().0;
        let speed = GameplayConfig::default().player.speed;
        assert!(
            (velocity.x - speed).abs() < speed * 0.2,
            "velocity tracks input * speed: {velocity:?}"
        );
        assert!(velocity.y.abs() < 1e-4);
        assert_eq!(app.world().get::<Facing>(player).unwrap().0, Vec2::X);
        // Releasing input stops the player but keeps the last facing.
        app.world_mut().resource_mut::<InputFrame>().movement = Vec2::ZERO;
        app.update();
        assert_eq!(app.world().get::<Velocity>(player).unwrap().0, Vec2::ZERO);
        assert_eq!(app.world().get::<Facing>(player).unwrap().0, Vec2::X);
    }

    #[test]
    fn dodge_consumes_a_charge_grants_iframes_and_displaces() {
        let mut app = input_app(GameState::Playing);
        let player = input_player(&mut app);
        {
            let mut input = app.world_mut().resource_mut::<InputFrame>();
            input.movement = Vec2::X;
            input.dodge = true;
        }
        app.update();
        let unique = app.world().get::<UniqueState>(player).unwrap();
        assert_eq!(unique.dodge_charges, 1, "the dodge consumes one charge");
        assert!(
            app.world().get::<Invulnerability>(player).unwrap().remaining > 0.0,
            "dodging grants invulnerability frames"
        );
        let position = app.world().get::<WorldPosition>(player).unwrap().0;
        assert!(
            position.x > 20.0,
            "the dash displaces the player forward: {position:?}"
        );
        let events: Vec<_> = app
            .world_mut()
            .resource_mut::<Messages<HeroSkillTriggered>>()
            .drain()
            .collect();
        assert_eq!(events.len(), 1, "the hero dodge skill triggers once");
        // The input latch is consumed: standing still does not chain dashes.
        app.update();
        assert_eq!(app.world().get::<UniqueState>(player).unwrap().dodge_charges, 1);
    }

    #[test]
    fn dodge_without_charges_or_direction_is_safe() {
        let mut app = input_app(GameState::Playing);
        let player = input_player(&mut app);
        app.world_mut()
            .get_mut::<UniqueState>(player)
            .unwrap()
            .dodge_charges = 0;
        {
            let mut input = app.world_mut().resource_mut::<InputFrame>();
            input.movement = Vec2::X;
            input.dodge = true;
        }
        app.update();
        assert_eq!(
            app.world().get::<WorldPosition>(player).unwrap().0,
            Vec2::ZERO,
            "no charges: no displacement"
        );
        assert!(
            app.world()
                .resource::<Messages<HeroSkillTriggered>>()
                .is_empty()
        );
        // Stationary dodge with charges uses the facing fallback and must stay finite.
        let player2 = input_player(&mut app);
        {
            let mut input = app.world_mut().resource_mut::<InputFrame>();
            input.dodge = true;
        }
        app.update();
        let position = app.world().get::<WorldPosition>(player2).unwrap().0;
        assert!(position.is_finite());
        assert!(position.length() > 20.0, "fallback dash uses the facing/default direction");
    }

    #[test]
    fn pause_key_only_toggles_in_playing_states() {
        for (state, expected) in [
            (GameState::Playing, Some(SessionCommand::Pause)),
            (GameState::Paused, Some(SessionCommand::Resume)),
            (GameState::Menu, None),
            (GameState::GameOver, None),
        ] {
            let mut app = input_app(state);
            app.world_mut().resource_mut::<InputFrame>().pause = true;
            app.update();
            let requests: Vec<_> = app
                .world_mut()
                .resource_mut::<Messages<SessionRequest>>()
                .drain()
                .collect();
            match expected {
                Some(command) => {
                    assert_eq!(requests.len(), 1, "{state:?}");
                    assert_eq!(requests[0].0, command, "{state:?}");
                }
                None => assert!(requests.is_empty(), "{state:?} must ignore pause"),
            }
        }
    }

    #[test]
    fn run_clock_advances_with_fixed_time() {
        let mut app = App::new();
        app.init_resource::<Time<Fixed>>()
            .init_resource::<RunStats>()
            .add_systems(Update, advance_run_clock);
        app.world_mut()
            .resource_mut::<Time<Fixed>>()
            .advance_by(Duration::from_secs_f32(0.5));
        app.update();
        assert!(
            (app.world().resource::<RunStats>().elapsed - 0.5).abs() < 1e-4,
            "the run clock follows fixed time"
        );
    }
}
