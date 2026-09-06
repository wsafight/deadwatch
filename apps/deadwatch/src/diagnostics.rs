use crate::{
    app_state::GameState,
    game::{
        CrowdWork, Enemy, GameplayConfig, Player, Projectile, RunStats, UpgradeChoices,
        WeaponCatalog,
    },
};
use bevy::prelude::*;
use survivors_gameplay::builds::ChooseUpgrade;
pub use survivors_tools::diagnostics::PerformanceReport;
use survivors_tools::diagnostics::{self as capture, CaptureControl};
mod environment;
mod workload;
pub use workload::Benchmark;

pub struct DiagnosticsPlugin;
impl Plugin for DiagnosticsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Benchmark>()
            .add_plugins(capture::DiagnosticsPlugin)
            .add_systems(
                OnEnter(GameState::Playing),
                (
                    configure_benchmark.after(crate::game::configuration::apply_pending_config),
                    reset_report,
                )
                    .before(crate::game::replay::begin_run),
            )
            .add_systems(FixedUpdate, prepare_tick.before(capture::start_tick))
            .add_systems(FixedUpdate, finish_benchmark.after(capture::end_tick))
            .add_systems(
                Update,
                benchmark_upgrade.before(crate::game::replay::drive_upgrade),
            )
            .add_systems(Last, environment::update.before(capture::sample_frame))
            .add_systems(Last, update_counters.before(capture::sample_frame));
    }
}
fn reset_report(
    players: Query<(), With<Player>>,
    mut report: ResMut<PerformanceReport>,
    mut pools: ResMut<survivors_gameplay::weapons::ProjectilePoolStats>,
) {
    if players.is_empty() {
        report.reset();
        pools.0 = default();
    }
}
fn configure_benchmark(
    benchmark: Res<Benchmark>,
    players: Query<(), With<Player>>,
    mut config: ResMut<GameplayConfig>,
    mut weapons: ResMut<WeaponCatalog>,
) {
    let Some(workload) = benchmark.0 else {
        return;
    };
    if !players.is_empty() {
        return;
    }
    config.run_seed = workload.seed;
    config.player.health = 1_000_000.0;
    config.spawning.max_enemies = workload.enemy_budget;
    config.spawning.interval_start = 0.03;
    config.spawning.minimum_interval = 0.03;
    config.spawning.initial_delay = 0.0;
    config.spawning.batch_growth_seconds = 0.01;
    config.spawning.maximum_batch = 32;
    config.waves.duration = 120.0;
    weapons.max_projectiles = workload.projectile_budget;
}
fn benchmark_upgrade(
    benchmark: Res<Benchmark>,
    state: Res<State<GameState>>,
    choices: Res<UpgradeChoices>,
    mut requests: MessageWriter<ChooseUpgrade>,
) {
    if benchmark.0.is_some()
        && *state.get() == GameState::LevelUp
        && let Some(choice) = choices.options().first()
    {
        requests.write(ChooseUpgrade {
            revision: choices.revision(),
            choice: choice.clone(),
        });
    }
}
fn prepare_tick(
    state: Res<State<GameState>>,
    next: Res<NextState<GameState>>,
    benchmark: Res<Benchmark>,
    stats: Res<RunStats>,
    mut input: ResMut<crate::game::input::InputFrame>,
    mut control: ResMut<CaptureControl>,
) {
    if benchmark.0.is_some() {
        input.movement = Vec2::new((stats.elapsed * 0.3).sin(), (stats.elapsed * 0.3).cos()) * 0.4;
    }
    control.tick_active = crate::game::simulation_running(state, next);
}
fn finish_benchmark(
    benchmark: Res<Benchmark>,
    stats: Res<RunStats>,
    mut exit: MessageWriter<AppExit>,
) {
    if benchmark
        .0
        .is_some_and(|workload| stats.elapsed >= workload.duration_seconds)
    {
        exit.write(AppExit::Success);
    }
}
#[allow(clippy::too_many_arguments)]
fn update_counters(
    state: Res<State<GameState>>,
    enemies: Query<(), With<Enemy>>,
    projectiles: Query<(), With<Projectile>>,
    crowd: Res<CrowdWork>,
    pools: Res<survivors_gameplay::weapons::ProjectilePoolStats>,
    rigs: Query<(), With<survivors_presentation::models::ActorModel>>,
    models: Option<Res<survivors_presentation::models::ModelLoadReport>>,
    books: Query<&survivors_gameplay::skills::SkillBook>,
    particles: Res<survivors_presentation::particles::ParticleStats>,
    mut control: ResMut<CaptureControl>,
) {
    control.frame_active = *state.get() == GameState::Playing;
    control.counters = capture::CaptureCounters {
        enemies: enemies.iter().len(),
        projectiles: projectiles.iter().len(),
        crowd_candidates: crowd.0.candidates,
        crowd_overlaps: crowd.0.overlaps,
        pool_reused: pools.0.reused,
        pool_allocated: pools.0.allocated,
        pool_prewarmed: pools.0.prewarmed,
        pool_rejected: pools.0.rejected,
        live_rigs: rigs.iter().len(),
        ready_models: models.map_or(0, |models| {
            models
                .states()
                .iter()
                .filter(|state| **state == survivors_presentation::models::ModelLoadState::Ready)
                .count()
        }),
        learned_skills: books.iter().map(|book| book.slots().len()).sum(),
        particles: particles.active,
        particle_peak: particles.peak,
        dropped_particle_bursts: particles.dropped_bursts,
    };
}
