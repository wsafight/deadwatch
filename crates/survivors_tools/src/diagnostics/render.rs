use super::{PerformanceReport, sample_frame, save_on_exit};
use bevy::{
    diagnostic::DiagnosticsStore,
    platform::{collections::HashMap, time::Instant},
    prelude::*,
};
use serde::Serialize;

const MAX_OBSERVATIONS: usize = 100_000;

pub(super) fn register(app: &mut App) {
    if app.world().resource::<PerformanceReport>().output.is_none() {
        return;
    }
    app.add_plugins(bevy::render::diagnostic::RenderDiagnosticsPlugin)
        .init_resource::<RenderSamples>()
        .add_systems(
            Last,
            (sample, save)
                .chain()
                .after(sample_frame)
                .before(save_on_exit),
        );
}

#[derive(Serialize)]
struct RenderSample {
    seconds: f64,
    path: String,
    milliseconds: f64,
}
#[derive(Resource, Serialize)]
struct RenderSamples {
    build: String,
    #[serde(skip)]
    generation: u64,
    truncated: bool,
    observations: Vec<RenderSample>,
    #[serde(skip)]
    seen: HashMap<String, Instant>,
    #[serde(skip)]
    last_sample: f64,
    #[serde(skip)]
    run_started: Instant,
}
impl Default for RenderSamples {
    fn default() -> Self {
        Self {
            build: String::new(),
            generation: u64::MAX,
            truncated: false,
            observations: Vec::new(),
            seen: HashMap::default(),
            last_sample: 0.0,
            run_started: Instant::now(),
        }
    }
}
fn reset(report: &PerformanceReport, samples: &mut RenderSamples) {
    samples.observations.clear();
    samples.seen.clear();
    samples.truncated = false;
    samples.last_sample = 0.0;
    samples.run_started = Instant::now();
    samples.build.clone_from(&report.build);
    samples.generation = report.generation;
}
fn sample(
    report: Res<PerformanceReport>,
    diagnostics: Res<DiagnosticsStore>,
    mut samples: ResMut<RenderSamples>,
) {
    if samples.generation != report.generation {
        reset(&report, &mut samples);
    }
    if report.last_sample <= samples.last_sample {
        return;
    }
    samples.last_sample = report.last_sample;
    for diagnostic in diagnostics.iter() {
        let path = diagnostic.path().as_str();
        if !path.starts_with("render/")
            || !(path.ends_with("/elapsed_cpu") || path.ends_with("/elapsed_gpu"))
        {
            continue;
        }
        let Some(measurement) = diagnostic.measurement() else {
            continue;
        };
        if !measurement.value.is_finite()
            || measurement.value < 0.0
            || measurement.time < samples.run_started
            || samples
                .seen
                .get(path)
                .is_some_and(|last| *last >= measurement.time)
        {
            continue;
        }
        if samples.observations.len() >= MAX_OBSERVATIONS {
            samples.truncated = true;
            break;
        }
        samples.seen.insert(path.to_owned(), measurement.time);
        samples.observations.push(RenderSample {
            seconds: report.last_sample,
            path: path.to_owned(),
            milliseconds: measurement.value,
        });
    }
}
fn save(
    mut exit: MessageReader<AppExit>,
    samples: Res<RenderSamples>,
    mut report: ResMut<PerformanceReport>,
) {
    if exit.read().next().is_none() {
        return;
    }
    let Some(output) = &report.output else {
        return;
    };
    let mut path = output.as_os_str().to_owned();
    path.push(".render.json");
    let result = serde_json::to_vec(&*samples)
        .map_err(|e| e.to_string())
        .and_then(|bytes| {
            survivors_core::atomic_write(std::path::Path::new(&path), &bytes)
                .map_err(|e| e.to_string())
        });
    if let Err(error) = result {
        error!("Render report: {error}");
        report.error = Some(error);
    }
}
