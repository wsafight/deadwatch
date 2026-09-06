use serde::{Deserialize, Serialize};
use std::{fmt::Write, path::Path};
use survivors_core::Percentiles;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaptureEnvironment {
    pub machine: String,
    pub os: String,
    pub architecture: String,
    pub gpu: String,
    pub backend: String,
    pub resolution: [u32; 2],
    pub profile: String,
    pub features: Vec<String>,
    pub workload: String,
    pub content_revision: String,
    pub fixed_hz: f64,
}
impl Default for CaptureEnvironment {
    fn default() -> Self {
        Self {
            machine: String::new(),
            os: std::env::consts::OS.into(),
            architecture: std::env::consts::ARCH.into(),
            gpu: String::new(),
            backend: String::new(),
            resolution: [0, 0],
            profile: String::new(),
            features: Vec::new(),
            workload: String::new(),
            content_revision: String::new(),
            fixed_hz: 0.0,
        }
    }
}
impl CaptureEnvironment {
    pub fn validate(&self) -> Result<(), String> {
        if [
            &self.machine,
            &self.os,
            &self.architecture,
            &self.gpu,
            &self.backend,
            &self.profile,
            &self.workload,
            &self.content_revision,
        ]
        .iter()
        .any(|s| s.trim().is_empty())
            || self.resolution.contains(&0)
            || !self.fixed_hz.is_finite()
            || self.fixed_hz <= 0.0
        {
            return Err("comparison requires machine, GPU/backend, resolution, profile, workload, content and fixed clock metadata".into());
        }
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LatencySummary {
    pub samples: usize,
    pub mean: f64,
    pub p50: f64,
    pub p95: f64,
    pub p99: f64,
    pub maximum: f64,
}
impl From<Percentiles> for LatencySummary {
    fn from(p: Percentiles) -> Self {
        Self {
            samples: p.count,
            mean: p.mean,
            p50: p.p50,
            p95: p.p95,
            p99: p.p99,
            maximum: p.maximum,
        }
    }
}
impl LatencySummary {
    pub fn validate(self) -> Result<(), String> {
        if self.samples > 600
            || [self.mean, self.p50, self.p95, self.p99, self.maximum]
                .iter()
                .any(|v| !v.is_finite() || *v < 0.0)
            || self.p50 > self.p95
            || self.p95 > self.p99
            || self.p99 > self.maximum
            || self.mean > self.maximum + self.maximum.max(1.0) * 1e-12
        {
            return Err("invalid latency summary".into());
        }
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaptureCounters {
    pub enemies: usize,
    pub projectiles: usize,
    pub crowd_candidates: usize,
    pub crowd_overlaps: usize,
    pub pool_reused: u64,
    pub pool_allocated: u64,
    pub pool_prewarmed: u64,
    pub pool_rejected: u64,
    pub live_rigs: usize,
    pub ready_models: usize,
    #[serde(default)]
    pub learned_skills: usize,
    #[serde(default)]
    pub particles: usize,
    #[serde(default)]
    pub particle_peak: usize,
    #[serde(default)]
    pub dropped_particle_bursts: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaptureRow {
    pub seconds: f64,
    pub frames: LatencySummary,
    pub simulation: LatencySummary,
    pub stages: [LatencySummary; 6],
    pub counters: CaptureCounters,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaptureFile {
    pub version: u32,
    pub build: String,
    pub environment: CaptureEnvironment,
    pub error: Option<String>,
    pub rows: Vec<CaptureRow>,
}
impl CaptureFile {
    pub fn load(path: &Path) -> Result<Self, String> {
        use std::io::Read;
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .map_err(|e| e.to_string())?
            .take(16 * 1024 * 1024 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        if bytes.len() > 16 * 1024 * 1024 {
            return Err("capture exceeds 16 MiB".into());
        }
        let capture: Self = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        capture.validate()?;
        Ok(capture)
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.version != 1 || self.build.trim().is_empty() || self.rows.len() > 3600 {
            return Err("invalid capture version/build/row count".into());
        }
        if let Some(error) = &self.error {
            return Err(format!("capture is not eligible: {error}"));
        }
        let mut previous = 0.0;
        for row in &self.rows {
            if !row.seconds.is_finite() || row.seconds <= previous {
                return Err("capture timestamps must increase".into());
            }
            previous = row.seconds;
            row.frames.validate()?;
            row.simulation.validate()?;
            for stage in row.stages {
                stage.validate()?;
            }
        }
        Ok(())
    }
    pub(super) fn save_json(&self, csv_path: &Path) -> Result<(), String> {
        let mut path = csv_path.as_os_str().to_owned();
        path.push(".capture.json");
        let bytes = serde_json::to_vec(self).map_err(|e| e.to_string())?;
        survivors_core::atomic_write(Path::new(&path), &bytes).map_err(|e| e.to_string())
    }
    pub(super) fn csv(&self) -> String {
        let mut csv = String::from(
            "seconds,frame_mean_ms,frame_p50_ms,frame_p95_ms,frame_p99_ms,simulation_p95_ms,enemies,projectiles,build,prepare_p95_ms,move_p95_ms,index_p95_ms,attack_p95_ms,resolve_p95_ms,cleanup_p95_ms,crowd_candidates,crowd_overlaps,frame_samples,simulation_samples,simulation_p99_ms,pool_reused,pool_allocated,pool_prewarmed,pool_rejected,live_rigs,ready_models,learned_skills,particles,particle_peak,dropped_particle_bursts\n",
        );
        let build = self.build.replace('"', "\"\"");
        for row in &self.rows {
            let (frame, simulation, counters) = (row.frames, row.simulation, row.counters);
            write!(
                csv,
                "{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{},{},\"{}\"",
                row.seconds,
                frame.mean,
                frame.p50,
                frame.p95,
                frame.p99,
                simulation.p95,
                counters.enemies,
                counters.projectiles,
                build
            )
            .unwrap();
            for stage in row.stages {
                write!(csv, ",{:.3}", stage.p95).unwrap();
            }
            writeln!(
                csv,
                ",{},{},{},{},{:.3},{},{},{},{},{},{},{},{},{},{}",
                counters.crowd_candidates,
                counters.crowd_overlaps,
                frame.samples,
                simulation.samples,
                simulation.p99,
                counters.pool_reused,
                counters.pool_allocated,
                counters.pool_prewarmed,
                counters.pool_rejected,
                counters.live_rigs,
                counters.ready_models,
                counters.learned_skills,
                counters.particles,
                counters.particle_peak,
                counters.dropped_particle_bursts
            )
            .unwrap();
        }
        csv
    }
}
