use std::collections::VecDeque;

#[derive(Debug, Clone, Copy, Default)]
pub struct Percentiles {
    pub count: usize,
    pub mean: f64,
    pub p50: f64,
    pub p95: f64,
    pub p99: f64,
    pub maximum: f64,
}
/// Fixed-memory rolling observations. Percentiles are calculated on demand, not on every sample.
#[derive(Debug, Clone)]
pub struct SampleWindow {
    limit: usize,
    values: VecDeque<f64>,
}
impl SampleWindow {
    pub fn new(limit: usize) -> Result<Self, &'static str> {
        if limit == 0 || limit > 1_000_000 {
            return Err("sample capacity must be 1..=1000000");
        }
        Ok(Self {
            limit,
            values: VecDeque::new(),
        })
    }
    pub fn push(&mut self, value: f64) {
        if !value.is_finite() || value < 0.0 {
            return;
        }
        if self.values.len() == self.limit {
            self.values.pop_front();
        }
        self.values.push_back(value);
    }
    pub fn clear(&mut self) {
        self.values.clear();
    }
    pub fn summary(&self) -> Percentiles {
        self.summary_with_scratch(&mut Vec::new())
    }
    /// Reuses caller-owned sorting storage across windows and refreshes.
    pub fn summary_with_scratch(&self, values: &mut Vec<f64>) -> Percentiles {
        values.clear();
        values.extend(self.values.iter().copied());
        if values.is_empty() {
            return Percentiles::default();
        }
        values.sort_unstable_by(f64::total_cmp);
        let percentile =
            |p: f64| values[((values.len() as f64 * p).ceil() as usize).saturating_sub(1)];
        Percentiles {
            count: values.len(),
            mean: values.iter().map(|v| v / values.len() as f64).sum(),
            p50: percentile(0.5),
            p95: percentile(0.95),
            p99: percentile(0.99),
            maximum: values[values.len() - 1],
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn window_is_bounded_and_rejects_nonfinite_samples() {
        let mut samples = SampleWindow::new(2).unwrap();
        for value in [1.0, 2.0, 3.0, f64::NAN] {
            samples.push(value);
        }
        assert_eq!(samples.summary().count, 2);
        assert_eq!(samples.summary().mean, 2.5);
        assert_eq!(samples.summary().p99, 3.0);
    }
}
