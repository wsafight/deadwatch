use bevy::prelude::*;

use crate::app_state::GameState;

use super::super::{
    Arsenal, Collider, Facing, GameplayConfig, Health, Invulnerability, PendingLevelUps, Player,
    PlayerBuild, RunEntity, RunRng, RunStats, SpawnClock, UpgradeChoices, Velocity, WaveDirector,
    WeaponCatalog, WorldPosition,
};

use survivors_gameplay::session::{SessionCommand, SessionRequest};
pub use survivors_gameplay::weapons::tick_lifetimes;

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn ensure_run_exists(
    mut commands: Commands,
    config: Res<GameplayConfig>,
    framework: Res<super::super::framework::FrameworkConfig>,
    mut stats: ResMut<RunStats>,
    mut spawn_clock: ResMut<SpawnClock>,
    mut wave_director: ResMut<WaveDirector>,
    catalog: Res<WeaponCatalog>,
    mut arsenal: ResMut<Arsenal>,
    mut build: ResMut<PlayerBuild>,
    mut pending_level_ups: ResMut<PendingLevelUps>,
    mut upgrade_choices: ResMut<UpgradeChoices>,
    mut run_rng: ResMut<RunRng>,
    players: Query<Entity, With<Player>>,
    mut overflow: ResMut<super::super::OverflowExperience>,
    messages: (
        ResMut<Messages<super::super::DamageMessage>>,
        ResMut<Messages<super::super::DamageApplied>>,
        ResMut<Messages<super::super::battle::HitFeedback>>,
        ResMut<Messages<survivors_gameplay::pickups::ExperienceCollected>>,
        ResMut<Messages<survivors_gameplay::pickups::HealingCollected>>,
        ResMut<Messages<survivors_gameplay::abilities::AbilityPulse>>,
        ResMut<Messages<survivors_gameplay::abilities::AbilityHealing>>,
        ResMut<Messages<survivors_gameplay::WeaponFired>>,
        ResMut<Messages<survivors_gameplay::ActorDefeated>>,
        ResMut<Messages<survivors_gameplay::skills::SkillFeedback>>,
        ResMut<Messages<survivors_gameplay::skills::SkillCastHit>>,
    ),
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
    overflow.0 = 0;
    let (
        mut damage,
        mut applied,
        mut feedback,
        mut experience,
        mut healing,
        mut pulses,
        mut ability_healing,
        mut fired,
        mut defeated,
        mut skill_feedback,
        mut skill_hits,
    ) = messages;
    damage.clear();
    applied.clear();
    feedback.clear();
    experience.clear();
    healing.clear();
    pulses.clear();
    ability_healing.clear();
    fired.clear();
    defeated.clear();
    skill_feedback.clear();
    skill_hits.clear();
    stats.reset(run_rng.seed(), &config.progression);
    *spawn_clock = SpawnClock {
        cooldown: config.spawning.initial_delay,
    };
    wave_director.reset(&config.waves);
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
    if let Some(loadout) = framework.metagame.loadout(snapshot.selected.as_str()) {
        for skill in &loadout.starting_skills {
            if build.rank(skill.as_str()) == 0 {
                let _ = build.upgrade(skill.as_str());
            }
        }
    }
    if maximum_skills {
        for skill in &framework.skills.skills {
            for _ in build.rank(skill.id.as_str())..skill.levels.len() as u32 {
                build
                    .upgrade(skill.id.as_str())
                    .expect("validated skill upgrades");
            }
        }
    }
    *pending_level_ups = PendingLevelUps::default();
    upgrade_choices.clear().expect("upgrade revision available");

    commands.spawn((
        Player,
        RunEntity,
        Health::new(config.player.health + build.stat("health")),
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
            GameState::Menu | GameState::LevelUp | GameState::GameOver | GameState::Victory => {}
        }
    }

    if matches!(state.get(), GameState::GameOver | GameState::Victory) && input.restart {
        requests.write(SessionRequest(SessionCommand::Restart));
    }
}

pub fn read_player_input(
    input: Res<super::super::input::InputFrame>,
    config: Res<GameplayConfig>,
    build: Res<PlayerBuild>,
    mut players: Query<(&mut Velocity, &mut Facing), With<Player>>,
) {
    let direction = input.movement;

    for (mut velocity, mut facing) in &mut players {
        velocity.0 = direction * config.player.speed * build.stat("movement");
        if direction != Vec2::ZERO {
            facing.0 = direction.normalize();
        }
    }
}

pub fn advance_run_clock(time: Res<Time<Fixed>>, mut stats: ResMut<RunStats>) {
    stats.elapsed += time.delta_secs();
}

pub fn tick_invulnerability(time: Res<Time<Fixed>>, mut entities: Query<&mut Invulnerability>) {
    for mut invulnerability in &mut entities {
        invulnerability.remaining = (invulnerability.remaining - time.delta_secs()).max(0.0);
    }
}
