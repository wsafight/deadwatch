use bevy::prelude::*;
use std::{path::PathBuf, time::Instant};
use survivors_core::{SampleWindow, SimulationStage};
pub mod baseline;
pub mod capture;
pub mod limits;
pub use capture::{CaptureCounters, CaptureEnvironment};
use capture::{CaptureFile, CaptureRow};
#[cfg(feature = "render-timing")]
mod render;
mod timing;

/// Host-provided policy and counters. Update before the corresponding sampling systems.
#[derive(Resource, Default)]
pub struct CaptureControl {
    pub frame_active: bool,
    pub tick_active: bool,
    pub counters: CaptureCounters,
}

pub struct DiagnosticsPlugin;
impl Plugin for DiagnosticsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PerformanceReport>()
            .init_resource::<CaptureControl>()
            .add_systems(FixedUpdate, start_tick.before(SimulationStage::Prepare))
            .add_systems(FixedUpdate, end_tick.after(SimulationStage::Cleanup))
            .add_systems(Last, (sample_frame, save_on_exit).chain());
        timing::register(app);
        #[cfg(feature = "render-timing")]
        render::register(app);
    }
}
#[derive(Resource)]
pub struct PerformanceReport {
    pub frames: SampleWindow,
    pub simulation: SampleWindow,
    pub output: Option<PathBuf>,
    pub error: Option<String>,
    pub stages: [SampleWindow; 6],
    pub build: String,
    generation: u64,
    gate: limits::Gate,
    elapsed: f64,
    last_sample: f64,
    tick_started: Option<Instant>,
    stage_started: Option<(usize, Instant)>,
    playing_last_frame: bool,
    rows: Vec<CaptureRow>,
    environment: CaptureEnvironment,
}
impl Default for PerformanceReport {
    fn default() -> Self {
        Self {
            frames: SampleWindow::new(600).unwrap(),
            simulation: SampleWindow::new(600).unwrap(),
            output: None,
            error: None,
            stages: std::array::from_fn(|_| SampleWindow::new(600).unwrap()),
            build: "unknown".into(),
            generation: 0,
            gate: limits::Gate::default(),
            elapsed: 0.0,
            last_sample: 0.0,
            tick_started: None,
            stage_started: None,
            playing_last_frame: false,
            rows: Vec::new(),
            environment: CaptureEnvironment::default(),
        }
    }
}
impl PerformanceReport {
    pub fn with_output(output: Option<PathBuf>, build: impl Into<String>) -> Self {
        Self {
            output,
            build: build.into(),
            ..default()
        }
    }
    pub fn set_limits(&mut self, limits: limits::PerformanceLimits) -> Result<(), String> {
        limits.validate()?;
        self.gate.limits = Some(limits);
        Ok(())
    }
    pub fn environment(&self) -> &CaptureEnvironment {
        &self.environment
    }
    /// Once rows exist, a changed environment invalidates the capture instead of relabeling it.
    pub fn configure_environment(&mut self, environment: CaptureEnvironment) -> Result<(), String> {
        if !self.rows.is_empty() && environment != self.environment {
            let error = "capture environment changed during measurement".to_owned();
            self.error = Some(error.clone());
            return Err(error);
        }
        self.environment = environment;
        Ok(())
    }
    fn save(&mut self) {
        let Some(path) = &self.output else {
            return;
        };
        let mut capture = CaptureFile {
            version: 1,
            build: self.build.clone(),
            environment: self.environment.clone(),
            error: self.error.clone(),
            rows: self.rows.clone(),
        };
        if let Err(error) = survivors_core::atomic_write(path, capture.csv().as_bytes()) {
            self.error = Some(error.to_string());
        }
        capture.error.clone_from(&self.error);
        if let Err(error) = capture.save_json(path) {
            self.error = Some(error);
        }
        if let Some(error) = &self.error {
            error!("Performance report: {error}");
        } else {
            info!("Performance report: {}", path.display());
        }
    }
}
impl PerformanceReport {
    /// Start a fresh capture. Do not reset when merely resuming a paused simulation.
    pub fn reset(&mut self) {
        self.frames.clear();
        self.simulation.clear();
        for stage in &mut self.stages {
            stage.clear();
        }
        self.elapsed = 0.0;
        self.last_sample = 0.0;
        self.tick_started = None;
        self.stage_started = None;
        self.playing_last_frame = false;
        self.rows.clear();
        self.error = None;
        self.gate.reset();
        self.generation = self.generation.wrapping_add(1);
    }
}
pub fn start_tick(control: Res<CaptureControl>, mut report: ResMut<PerformanceReport>) {
    report.tick_started = (control.tick_active && report.elapsed >= 5.0).then(Instant::now);
    report.stage_started = report
        .tick_started
        .filter(|_| report.output.is_some())
        .map(|start| (0, start));
}
pub fn end_tick(mut report: ResMut<PerformanceReport>) {
    if let Some(start) = report.tick_started.take() {
        let now = Instant::now();
        timing::finish_stage(&mut report, now);
        report.simulation.push((now - start).as_secs_f64() * 1000.0);
    }
}
#[allow(clippy::too_many_arguments)]
pub fn sample_frame(
    time: Res<Time<Real>>,
    control: Res<CaptureControl>,
    mut report: ResMut<PerformanceReport>,
    mut scratch: Local<Vec<f64>>,
) {
    if !control.frame_active {
        report.playing_last_frame = false;
        return;
    }
    if !report.playing_last_frame {
        report.playing_last_frame = true;
        return;
    }
    report.elapsed += time.delta_secs_f64();
    if report.elapsed < 5.0 {
        return;
    }
    report.frames.push(time.delta_secs_f64() * 1000.0);
    if report.output.is_none()
        || report.elapsed - report.last_sample < 1.0
        || report.rows.len() >= 3600
    {
        return;
    }
    report.last_sample = report.elapsed;
    let frame = report.frames.summary_with_scratch(&mut scratch);
    let simulation = report.simulation.summary_with_scratch(&mut scratch);
    let enemy_count = control.counters.enemies;
    report.gate.observe(frame, simulation, enemy_count);
    let row = CaptureRow {
        seconds: report.elapsed,
        frames: frame.into(),
        simulation: simulation.into(),
        stages: std::array::from_fn(|index| {
            report.stages[index]
                .summary_with_scratch(&mut scratch)
                .into()
        }),
        counters: control.counters,
    };
    report.rows.push(row);
}
fn save_on_exit(mut exit: MessageMutator<AppExit>, mut report: ResMut<PerformanceReport>) {
    let mut exits = exit.read().peekable();
    if exits.peek().is_none() {
        return;
    }
    if let Err(error) = report.gate.finish() {
        error!("{error}");
        report.error = Some(error);
    }
    report.save();
    if report.error.is_some() {
        for exit in exits {
            *exit = AppExit::error();
        }
    }
}
