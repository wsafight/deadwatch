use super::capture::{CaptureFile, LatencySummary};
use serde::{Deserialize, Serialize};
use survivors_core::{BudgetVerdict, LatencyBudget, Percentiles};

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ComparisonSettings {
    pub minimum_samples: usize,
    pub minimum_windows: usize,
    pub minimum_enemies: usize,
    #[serde(default)]
    pub minimum_activity: super::workload::ActivityFloor,
    pub maximum_increase: f64,
}
impl Default for ComparisonSettings {
    fn default() -> Self {
        Self {
            minimum_samples: 120,
            minimum_windows: 5,
            minimum_enemies: 0,
            minimum_activity: Default::default(),
            maximum_increase: 0.1,
        }
    }
}
#[derive(Debug, Serialize)]
pub struct Comparison {
    pub passed: bool,
    pub baseline_build: String,
    pub candidate_build: String,
    pub baseline_windows: usize,
    pub candidate_windows: usize,
    pub frame_p95_increase: f64,
    pub frame_p99_increase: f64,
    pub simulation_p95_increase: f64,
    pub simulation_p99_increase: f64,
}
/// Compare worst qualified rolling-window percentiles, not percentiles of pooled raw samples.
pub fn compare(
    baseline: &CaptureFile,
    candidate: &CaptureFile,
    settings: &ComparisonSettings,
) -> Result<Comparison, String> {
    if settings.minimum_samples == 0
        || settings.minimum_samples > 600
        || settings.minimum_windows == 0
        || settings.minimum_windows > 3600
        || !settings.maximum_increase.is_finite()
        || settings.maximum_increase < 0.0
    {
        return Err("invalid comparison settings".into());
    }
    baseline.validate()?;
    candidate.validate()?;
    baseline.environment.validate()?;
    candidate.environment.validate()?;
    if baseline.environment != candidate.environment {
        return Err("capture hardware, workload or build settings differ".into());
    }
    let (base, baseline_windows) = qualify(baseline, settings)?;
    let (observed, candidate_windows) = qualify(candidate, settings)?;
    let mut passed = true;
    for index in 0..2 {
        let budget = LatencyBudget::from_baseline(
            base[index],
            settings.minimum_samples,
            settings.maximum_increase,
        )
        .map_err(str::to_owned)?;
        passed &= budget.evaluate(observed[index]) == BudgetVerdict::Passed;
    }
    let increase = |new: f64, old: f64| (new - old) / old;
    let differences = [
        increase(observed[0].p95, base[0].p95),
        increase(observed[0].p99, base[0].p99),
        increase(observed[1].p95, base[1].p95),
        increase(observed[1].p99, base[1].p99),
    ];
    if differences.iter().any(|v| !v.is_finite()) {
        return Err("unrepresentable comparison ratio".into());
    }
    Ok(Comparison {
        passed,
        baseline_build: baseline.build.clone(),
        candidate_build: candidate.build.clone(),
        baseline_windows,
        candidate_windows,
        frame_p95_increase: differences[0],
        frame_p99_increase: differences[1],
        simulation_p95_increase: differences[2],
        simulation_p99_increase: differences[3],
    })
}
fn qualify(
    capture: &CaptureFile,
    settings: &ComparisonSettings,
) -> Result<([Percentiles; 2], usize), String> {
    let mut windows = 0;
    let mut worst = [Percentiles::default(); 2];
    for row in &capture.rows {
        if row.counters.enemies < settings.minimum_enemies
            || !settings.minimum_activity.satisfied(row.counters)
            || row.frames.samples < settings.minimum_samples
            || row.simulation.samples < settings.minimum_samples
        {
            continue;
        }
        windows += 1;
        for (index, LatencySummary { p95, p99, .. }) in
            [row.frames, row.simulation].into_iter().enumerate()
        {
            worst[index].count = settings.minimum_samples;
            worst[index].p95 = worst[index].p95.max(p95);
            worst[index].p99 = worst[index].p99.max(p99);
        }
    }
    if windows < settings.minimum_windows {
        return Err("insufficient qualified capture windows".into());
    }
    Ok((worst, windows))
}

#[cfg(test)]
mod tests {
    use super::super::capture::{CaptureEnvironment, CaptureRow};
    use super::*;
    fn fixture() -> CaptureFile {
        CaptureFile {
            version: 1,
            build: "baseline".into(),
            error: None,
            environment: CaptureEnvironment {
                machine: "test".into(),
                gpu: "test".into(),
                backend: "test".into(),
                resolution: [100, 100],
                profile: "release".into(),
                workload: "test".into(),
                content_revision: "test".into(),
                fixed_hz: 60.0,
                ..Default::default()
            },
            rows: (1..=5)
                .map(|seconds| CaptureRow {
                    seconds: seconds as f64,
                    frames: LatencySummary {
                        samples: 120,
                        p95: 10.0,
                        p99: 12.0,
                        maximum: 12.0,
                        ..Default::default()
                    },
                    simulation: LatencySummary {
                        samples: 120,
                        p95: 1.0,
                        p99: 2.0,
                        maximum: 2.0,
                        ..Default::default()
                    },
                    stages: [LatencySummary::default(); 6],
                    counters: Default::default(),
                })
                .collect(),
        }
    }
    #[test]
    fn comparisons_require_matching_environment_and_sufficient_load() {
        let baseline = fixture();
        let mut candidate = fixture();
        let settings = ComparisonSettings::default();
        assert!(compare(&baseline, &candidate, &settings).unwrap().passed);
        assert!(
            compare(
                &baseline,
                &candidate,
                &ComparisonSettings {
                    minimum_activity: super::super::workload::ActivityFloor {
                        particles: 1,
                        ..Default::default()
                    },
                    ..settings.clone()
                }
            )
            .is_err()
        );
        candidate.rows[0].frames.p99 = 20.0;
        candidate.rows[0].frames.maximum = 20.0;
        assert!(!compare(&baseline, &candidate, &settings).unwrap().passed);
        candidate.environment.machine = "different".into();
        assert!(compare(&baseline, &candidate, &settings).is_err());
        assert!(
            compare(
                &baseline,
                &baseline,
                &ComparisonSettings {
                    minimum_enemies: 100,
                    ..settings
                }
            )
            .is_err()
        );
    }
}
