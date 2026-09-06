use crate::Percentiles;

#[derive(Debug, Clone, Copy)]
pub struct LatencyBudget {
    minimum_samples: usize,
    p95_ms: f64,
    p99_ms: f64,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BudgetVerdict {
    InsufficientSamples,
    Passed,
    Exceeded,
}
impl LatencyBudget {
    pub fn new(minimum_samples: usize, p95_ms: f64, p99_ms: f64) -> Result<Self, &'static str> {
        if minimum_samples == 0
            || !p95_ms.is_finite()
            || !p99_ms.is_finite()
            || p95_ms <= 0.0
            || p99_ms < p95_ms
        {
            return Err("invalid latency budget");
        }
        Ok(Self {
            minimum_samples,
            p95_ms,
            p99_ms,
        })
    }
    /// A host may derive a relative gate from measurements on matching hardware and workload.
    pub fn from_baseline(
        baseline: Percentiles,
        minimum_samples: usize,
        maximum_increase: f64,
    ) -> Result<Self, &'static str> {
        if baseline.count < minimum_samples
            || !maximum_increase.is_finite()
            || maximum_increase < 0.0
        {
            return Err("invalid or insufficient performance baseline");
        }
        Self::new(
            minimum_samples,
            baseline.p95 * (1.0 + maximum_increase),
            baseline.p99 * (1.0 + maximum_increase),
        )
    }
    pub fn evaluate(self, observed: Percentiles) -> BudgetVerdict {
        if observed.count < self.minimum_samples {
            BudgetVerdict::InsufficientSamples
        } else if !observed.p95.is_finite()
            || !observed.p99.is_finite()
            || observed.p95 < 0.0
            || observed.p99 < observed.p95
            || observed.p95 > self.p95_ms
            || observed.p99 > self.p99_ms
        {
            BudgetVerdict::Exceeded
        } else {
            BudgetVerdict::Passed
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gates_require_samples_and_reject_regressions() {
        let baseline = Percentiles {
            count: 120,
            p95: 10.0,
            p99: 12.0,
            ..Default::default()
        };
        let budget = LatencyBudget::from_baseline(baseline, 100, 0.1).unwrap();
        assert_eq!(budget.evaluate(baseline), BudgetVerdict::Passed);
        assert_eq!(
            budget.evaluate(Percentiles::default()),
            BudgetVerdict::InsufficientSamples
        );
        assert_eq!(
            budget.evaluate(Percentiles {
                p99: 14.0,
                ..baseline
            }),
            BudgetVerdict::Exceeded
        );
        assert!(LatencyBudget::new(0, 10.0, 20.0).is_err());
        assert!(LatencyBudget::from_baseline(baseline, 200, 0.1).is_err());
    }
}
