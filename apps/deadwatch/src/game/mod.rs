mod abilities;
mod arsenal;
pub mod authoring;
pub mod balance;
pub mod battle;
mod build;
pub mod chests;
mod components;
mod config;
mod config_live;
pub mod config_validation;
pub(crate) mod configuration;
pub mod curse;
pub mod hero_arts;
pub mod hero_summons;
mod drops;
pub mod evolution;
pub mod framework;
pub mod hero_powers;
pub mod hero_traits;
mod identity;
pub mod input;
mod juice;
pub mod map;
mod messages;
pub mod objective;
mod overdrive;
pub mod profile;
pub mod props;
mod random;
pub mod replay;
mod resources;
mod skills;
mod spatial;
mod systems;
#[cfg(test)]
mod tests;
pub(crate) mod unique;

pub use arsenal::*;
pub use build::*;
pub use components::*;
pub use config::*;
pub use drops::*;
pub use messages::*;
pub use objective::Boss;
pub use random::*;
pub use resources::*;
pub use spatial::*;
pub use survivors_core::WavePhase;
pub use survivors_gameplay::director::{SpawnDirector, WaveDirector};
pub use systems::CrowdWork;

use bevy::prelude::*;
use survivors_core::{SimulationStage as Stage, integrate_velocity, snapshot_positions};

use crate::app_state::GameState;
use configuration::{ConfigurationPlugin, apply_pending_config};
pub(crate) use survivors_gameplay::session::simulation_running;
use survivors_gameplay::session::{SessionPlugin, SessionSet};
pub use systems::*;

pub struct GamePlugin;

impl Plugin for GamePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            ConfigurationPlugin,
            survivors_gameplay::pickups::PickupPlugin,
            survivors_gameplay::metagame::MetagamePlugin,
            survivors_gameplay::builds::BuildsPlugin,
            survivors_gameplay::abilities::AbilityPlugin,
            survivors_gameplay::skills::SkillPlugin::<EnemySpatialIndex>::default(),
            SessionPlugin,
        ));
        let (profile, selection, settings) =
            profile::slots::load(app.world().resource::<framework::FrameworkConfig>());
        let config = app.world().resource::<GameplayConfig>();
        let spawn_director =
            SpawnDirector::new(config.spawning.pacing()).expect("validated default spawn pacing");
        let wave_director = WaveDirector::new(
            config.waves.schedule().expect("validated wave schedule"),
            config
                .waves
                .elite_cadence()
                .expect("validated elite cadence"),
        );
        let profile_view = survivors_gameplay::metagame::MetaView::new(
            &profile.data().progress,
            &app.world()
                .resource::<framework::FrameworkConfig>()
                .metagame,
        );
        app.insert_resource(profile)
            .insert_resource(selection)
            .insert_resource(settings)
            .insert_resource(profile_view)
            .init_resource::<Arsenal>()
            .init_resource::<survivors_gameplay::weapons::ProjectilePoolStats>()
            .init_resource::<RunStats>()
            .init_resource::<replay::ReplaySession>()
            .init_resource::<identity::RunIds>()
            .init_resource::<map::Arena>()
            .init_resource::<OverflowExperience>()
            .init_resource::<profile::ProfileRun>()
            .add_message::<profile::PreferenceRequest>()
            .add_message::<profile::slots::ProfileSlotRequest>()
            .add_message::<survivors_gameplay::quests::ClaimQuest>()
            .init_resource::<input::InputFrame>()
            .init_resource::<input::InputEditing>()
            .init_resource::<input::InputSuppressed>()
            .init_resource::<objective::RunObjective>()
            .init_resource::<EnemyDropTables>()
            .insert_resource(spawn_director)
            .insert_resource(wave_director)
            .init_resource::<PlayerBuild>()
            .init_resource::<RunKit>()
            .init_resource::<survivors_gameplay::builds::AugmentState>()
            .init_resource::<survivors_gameplay::metagame::ItemInventory>()
            .init_resource::<survivors_gameplay::skills::Overdrive>()
            .init_resource::<chests::ChestState>()
            .init_resource::<OverflowGold>()
            .init_resource::<UpgradeChoices>()
            .init_resource::<PendingLevelUps>()
            .add_message::<chests::ChooseChest>()
            .add_message::<EnemySkillEvent>()
            .init_resource::<EnemySpatialIndex>()
            .init_resource::<CrowdWork>()
            .init_resource::<RunRng>()
            .init_resource::<props::MagnetSurge>()
            .init_resource::<props::PropSpawnTimer>()
            .init_resource::<props::WaveEventState>()
            .init_resource::<curse::RunCurse>()
            .init_resource::<curse::HordeDirector>()
            .init_resource::<hero_powers::HeroTraitClock>()
            .add_message::<hero_powers::HeroSkillTriggered>()
            .add_message::<hero_arts::ArtVfxEvent>()
            .add_message::<DamageMessage>()
            .add_message::<DamageApplied>()
            .add_message::<battle::HitFeedback>()
            .add_message::<survivors_gameplay::WeaponFired>()
            .add_message::<survivors_gameplay::weapons::WeaponImpact>()
            .add_message::<survivors_gameplay::ActorDefeated>()
            .add_systems(
                OnEnter(GameState::Playing),
                (
                    apply_pending_config,
                    objective::reset_objective,
                    props::reset_props_and_events,
                    curse::reset_horde_director,
                    profile::prepare_profile,
                    replay::begin_run.run_if(profile::ready_to_play),
                    ensure_run_exists.run_if(profile::ready_to_play),
                )
                    .chain(),
            )
            .add_systems(OnEnter(GameState::Menu), profile::slots::enter_menu)
            .add_systems(
                PreUpdate,
                profile::slots::handle
                    .after(SessionSet::Input)
                    .before(SessionSet::Control),
            )
            .add_systems(
                PreUpdate,
                (input::sample_input, read_state_keys)
                    .chain()
                    .in_set(SessionSet::Input)
                    .after(bevy::input::InputSystems),
            )
            .add_systems(
                OnEnter(GameState::GameOver),
                (profile::settle_profile, replay::save_terminal).chain(),
            )
            .add_systems(
                OnEnter(GameState::Victory),
                (
                    objective::mark_victory,
                    profile::settle_profile,
                    replay::save_terminal,
                )
                    .chain(),
            )
            .add_systems(
                Update,
                (
                    profile::handle_requests,
                    profile::handle_quests,
                    replay::drive_upgrade,
                    apply_upgrade_selection,
                    apply_skip,
                    apply_reroll,
                    chests::apply_chest_choice,
                )
                    .chain(),
            )
            .add_systems(
                PostUpdate,
                (
                    profile::refresh_view,
                    profile::slots::refresh_selected,
                    profile::slots::persist_browser_profile,
                )
                    .chain(),
            )
            .add_systems(Last, (profile::save_on_exit, replay::save_on_exit))
            .configure_sets(
                FixedUpdate,
                (
                    Stage::Prepare,
                    Stage::Move,
                    Stage::Index,
                    Stage::Attack,
                    Stage::Resolve,
                    Stage::Cleanup,
                )
                    .run_if(simulation_running),
            )
            .configure_sets(
                FixedUpdate,
                survivors_gameplay::skills::SkillSet::Cast
                    .after(abilities::pulse_hits)
                    .before(skills::apply_skill_hits)
                    .run_if(in_state(GameState::Playing)),
            )
            .add_systems(
                FixedUpdate,
                (
                    replay::before_step,
                    read_player_input,
                    unique::tick_unique,
                    advance_run_clock,
                    prewarm_projectiles,
                    update_wave_director,
                    tick_lifetimes,
                    tick_invulnerability,
                    sync_pickup_settings,
                    enforce_pickup_budgets,
                    spawn_enemies,
                    objective::spawn_boss,
                    identity::assign_ids,
                    battle::attach_combatants,
                    abilities::configure,
                    skills::configure,
                    battle::tick_effects,
                    sync_orbiting_weapons,
                    snapshot_positions,
                    map::update_navigation,
                )
                    .chain()
                    .in_set(Stage::Prepare)
                    .run_if(in_state(GameState::Playing)),
            )
            .add_systems(
                FixedUpdate,
                (
                    overdrive::charge_overdrive,
                    chests::spawn_timed_chests,
                    objective::spawn_altars,
                    props::spawn_breakable_barrels,
                    props::tick_wave_events,
                    curse::spawn_horde_formations,
                    curse::apply_curse_to_new_enemies,
                    map::tick_corpse_blocks,
                )
                    .chain()
                    .in_set(Stage::Prepare)
                    .run_if(in_state(GameState::Playing)),
            )
            .add_systems(
                FixedUpdate,
                (
                    steer_enemies,
                    objective::steer_boss,
                    attract_experience,
                    props::apply_magnet_surge,
                    spin_axe,
                    boomerang_axes,
                    move_orbiting_weapons,
                    tick_orbital_hit_cooldowns,
                    battle::apply_status_motion,
                    integrate_velocity,
                    separate_enemies,
                    map::collide_actors,
                    map::collide_corpse_blocks,
                    recycle_distant_entities,
                )
                    .chain()
                    .in_set(Stage::Move)
                    .run_if(in_state(GameState::Playing)),
            )
            .add_systems(
                FixedUpdate,
                rebuild_enemy_spatial_index
                    .in_set(Stage::Index)
                    .run_if(in_state(GameState::Playing)),
            )
            .add_systems(
                FixedUpdate,
                (
                    automatic_fire,
                    hero_powers::resolve_hero_signature_skill,
                    hero_arts::spawn_rolling_meteors_from_skills,
                    hero_arts::tick_phantom_slash,
                    hero_arts::tick_soul_waves,
                    hero_arts::tick_gravity_vortices,
                    hero_arts::tick_rolling_meteors,
                    hero_summons::tick_soul_wraiths,
                    hero_summons::tick_rune_turrets,
                    survivors_gameplay::abilities::tick_abilities,
                    abilities::pulse_hits,
                    skills::apply_skill_hits,
                    overdrive::tick_overdrive,
                    identity::assign_ids,
                )
                    .chain()
                    .in_set(Stage::Attack)
                    .run_if(in_state(GameState::Playing)),
            )
            .add_systems(
                FixedUpdate,
                (
                    resolve_projectile_hits,
                    resolve_orbital_hits,
                    props::resolve_prop_hits,
                    resolve_enemy_contact,
                    resolve_enemy_bolts,
                    resolve_exploder_bursts,
                    forward_weapon_impacts,
                    proc_weapon_evolutions,
                    battle::resolve_damage,
                    juice::apply_enemy_knockback,
                    juice::tick_combo_timer,
                    unique::proc_uniques,
                    hero_traits::tick_hero_passive_traits,
                    abilities::lifesteal,
                    record_damage_stats,
                    curse::drop_carrier_treasure,
                    resolve_enemy_deaths,
                )
                    .chain()
                    .in_set(Stage::Resolve)
                    .run_if(in_state(GameState::Playing)),
            )
            .add_systems(
                FixedUpdate,
                (
                    identity::assign_ids,
                    curse::level_up_shockwave,
                    consolidate_experience,
                    collect_healing_pickups,
                    record_healing,
                    abilities::record_healing,
                    collect_experience_pickups,
                    collect_experience,
                    detect_game_over,
                    objective::detect_victory,
                    trim_inactive_pools,
                    identity::assign_ids,
                    replay::after_step,
                )
                    .chain()
                    .after(resolve_enemy_deaths)
                    .in_set(Stage::Resolve)
                    .run_if(in_state(GameState::Playing)),
            )
            .add_systems(
                FixedUpdate,
                (
                    survivors_gameplay::pickups::collect_gold_pickups,
                    collect_gold,
                    map::collect_altars,
                    props::collect_magnet_orbs,
                    chests::open_chests,
                )
                    .chain()
                    .in_set(Stage::Resolve)
                    .run_if(in_state(GameState::Playing)),
            );
    }
}
