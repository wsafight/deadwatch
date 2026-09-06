use bevy::prelude::*;

#[derive(Resource, Debug, Clone)]
pub struct RunRng {
    seed: u64,
    state: u64,
}

impl Default for RunRng {
    fn default() -> Self {
        Self::new(0)
    }
}

impl RunRng {
    pub fn new(seed: u64) -> Self {
        Self { seed, state: seed }
    }

    pub fn reset(&mut self, seed: u64) {
        self.seed = seed;
        self.state = seed;
    }

    pub fn seed(&self) -> u64 {
        self.seed
    }
    pub fn state(&self) -> u64 {
        self.state
    }

    pub fn range_f32(&mut self, min: f32, max: f32) -> f32 {
        assert!(
            min.is_finite() && max.is_finite() && min <= max,
            "invalid random range"
        );
        let unit = self.unit_f32();
        (f64::from(min) * (1.0 - f64::from(unit)) + f64::from(max) * f64::from(unit)) as f32
    }

    pub fn index(&mut self, length: usize) -> usize {
        assert!(length > 0, "cannot select from an empty collection");
        self.below(length as u64) as usize
    }

    pub fn one_in(&mut self, frequency: u64) -> bool {
        frequency != 0 && (frequency == 1 || self.below(frequency) == 0)
    }

    /// Uniform integer in 0..upper. Rejection removes modulo bias, including for large weights.
    pub fn below(&mut self, upper: u64) -> u64 {
        assert!(upper > 0, "random upper bound must be positive");
        let threshold = upper.wrapping_neg() % upper;
        loop {
            let value = self.next_u64();
            if value >= threshold {
                return value % upper;
            }
        }
    }

    fn unit_f32(&mut self) -> f32 {
        const DENOMINATOR: f32 = (1_u32 << 24) as f32;
        ((self.next_u64() >> 40) as u32) as f32 / DENOMINATOR
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut value = self.state;
        value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        value ^ (value >> 31)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_seeds_produce_equal_sequences() {
        let mut first = RunRng::new(42);
        let mut second = RunRng::new(42);

        for _ in 0..32 {
            assert_eq!(first.next_u64(), second.next_u64());
        }
    }

    #[test]
    fn bounded_sampling_reset_and_chance_edges() {
        let mut rng = RunRng::new(71);
        let first = rng.below(u64::MAX);
        rng.reset(71);
        assert_eq!(rng.below(u64::MAX), first);
        assert!(!rng.one_in(0));
        assert!(rng.one_in(1));
        for bound in [1, 3, 18, (1 << 63) + 1, u64::MAX] {
            for _ in 0..64 {
                assert!(rng.below(bound) < bound);
            }
        }
        assert!(rng.range_f32(-f32::MAX, f32::MAX).is_finite());
    }
}
