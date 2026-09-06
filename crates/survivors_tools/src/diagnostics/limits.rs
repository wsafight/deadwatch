use serde::Deserialize;
use survivors_core::{BudgetVerdict, LatencyBudget, Percentiles};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PerformanceLimits {
    pub minimum_samples: usize,
    pub minimum_windows: usize,
    pub minimum_enemies: usize,
    #[serde(default)]
    pub minimum_activity: super::workload::ActivityFloor,
    pub frame_p95_ms: f64,
    pub frame_p99_ms: f64,
    pub simulation_p95_ms: f64,
    pub simulation_p99_ms: f64,
}
impl PerformanceLimits {
    pub fn validate(&self) -> Result<(), String> {
        if self.minimum_samples > 600 || self.minimum_windows == 0 || self.minimum_windows > 3600 {
            return Err("Performance limits exceed the report's sample/window capacity".into());
        }
        self.frame_budget()?;
        self.simulation_budget()?;
        Ok(())
    }
    fn frame_budget(&self) -> Result<LatencyBudget, String> {
        LatencyBudget::new(self.minimum_samples, self.frame_p95_ms, self.frame_p99_ms)
            .map_err(str::to_owned)
    }
    fn simulation_budget(&self) -> Result<LatencyBudget, String> {
        LatencyBudget::new(
            self.minimum_samples,
            self.simulation_p95_ms,
            self.simulation_p99_ms,
        )
        .map_err(str::to_owned)
    }
}
#[derive(Default)]
pub(super) struct Gate {
    pub limits: Option<PerformanceLimits>,
    evaluated: usize,
    exceeded: usize,
}
impl Gate {
    pub fn reset(&mut self) {
        self.evaluated = 0;
        self.exceeded = 0;
    }
    pub fn observe(
        &mut self,
        frames: Percentiles,
        simulation: Percentiles,
        counters: super::CaptureCounters,
    ) {
        let Some(limits) = &self.limits else {
            return;
        };
        if counters.enemies < limits.minimum_enemies || !limits.minimum_activity.satisfied(counters)
        {
            return;
        }
        let frame = limits
            .frame_budget()
            .expect("validated limits")
            .evaluate(frames);
        let sim = limits
            .simulation_budget()
            .expect("validated limits")
            .evaluate(simulation);
        if [frame, sim].contains(&BudgetVerdict::InsufficientSamples) {
            return;
        }
        self.evaluated += 1;
        self.exceeded += usize::from([frame, sim].contains(&BudgetVerdict::Exceeded));
    }
    pub fn finish(&self) -> Result<(), String> {
        let Some(limits) = &self.limits else {
            return Ok(());
        };
        if self.evaluated < limits.minimum_windows {
            return Err(format!(
                "Performance gate: insufficient qualified windows ({}/{})",
                self.evaluated, limits.minimum_windows
            ));
        }
        if self.exceeded > 0 {
            return Err(format!(
                "Performance gate: {}/{} windows exceeded budgets",
                self.exceeded, self.evaluated
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inadequate_workload_and_immature_samples_cannot_pass() {
        let mut gate = Gate {
            limits: Some(PerformanceLimits {
                minimum_samples: 100,
                minimum_windows: 2,
                minimum_enemies: 300,
                minimum_activity: Default::default(),
                frame_p95_ms: 16.0,
                frame_p99_ms: 20.0,
                simulation_p95_ms: 8.0,
                simulation_p99_ms: 10.0,
            }),
            ..Default::default()
        };
        let frame = Percentiles {
            count: 120,
            p95: 10.0,
            p99: 12.0,
            ..Default::default()
        };
        let sim = Percentiles {
            p95: 4.0,
            p99: 5.0,
            ..frame
        };
        let counts = |enemies| super::super::CaptureCounters {
            enemies,
            ..Default::default()
        };
        gate.observe(frame, sim, counts(200));
        gate.observe(Percentiles::default(), sim, counts(300));
        assert!(gate.finish().is_err());
        gate.observe(frame, sim, counts(300));
        gate.observe(frame, sim, counts(300));
        assert!(gate.finish().is_ok());
        gate.reset();
        gate.limits.as_mut().unwrap().minimum_activity.particles = 10;
        gate.observe(frame, sim, counts(300));
        gate.observe(frame, sim, counts(300));
        assert!(gate.finish().is_err());
        let loaded = super::super::CaptureCounters {
            particles: 10,
            ..counts(300)
        };
        gate.observe(frame, sim, loaded);
        gate.observe(frame, sim, loaded);
        assert!(gate.finish().is_ok());
        gate.limits.as_mut().unwrap().minimum_activity.particles = 0;
        gate.observe(Percentiles { p99: 25.0, ..frame }, sim, counts(300));
        assert!(gate.finish().is_err());
        gate.reset();
        assert!(gate.finish().is_err());
    }
}
