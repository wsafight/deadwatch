/// Validated cumulative experience thresholds. Level one always starts at zero XP.
#[derive(Debug, Clone)]
pub struct LevelCurve {
    maximum_level: u32,
    kind: CurveKind,
}

#[derive(Debug, Clone)]
enum CurveKind {
    Linear {
        first: u64,
        second: u64,
        growth: u64,
    },
    Table(Vec<u64>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LevelCurveError {
    ZeroCostOrLevel,
    Overflow,
}

impl std::fmt::Display for LevelCurveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::ZeroCostOrLevel => "level limits and advancement costs must be positive",
            Self::Overflow => "experience thresholds or level count exceed their integer range",
        })
    }
}

impl std::error::Error for LevelCurveError {}

impl LevelCurve {
    /// First advancement costs `first`, the next costs `second`, then adds `growth` per level.
    pub fn linear(
        first: u64,
        second: u64,
        growth: u64,
        maximum_level: u32,
    ) -> Result<Self, LevelCurveError> {
        if first == 0 || second == 0 || maximum_level == 0 {
            return Err(LevelCurveError::ZeroCostOrLevel);
        }
        let curve = Self {
            maximum_level,
            kind: CurveKind::Linear {
                first,
                second,
                growth,
            },
        };
        if curve.threshold_wide(maximum_level) > u64::MAX as u128 {
            return Err(LevelCurveError::Overflow);
        }
        Ok(curve)
    }

    /// Each positive cost unlocks one more level. An empty table is capped at level one.
    pub fn from_costs(costs: impl IntoIterator<Item = u64>) -> Result<Self, LevelCurveError> {
        let mut thresholds = vec![0_u64];
        for cost in costs {
            if cost == 0 {
                return Err(LevelCurveError::ZeroCostOrLevel);
            }
            let total = thresholds
                .last()
                .unwrap()
                .checked_add(cost)
                .ok_or(LevelCurveError::Overflow)?;
            thresholds.push(total);
        }
        let maximum_level =
            u32::try_from(thresholds.len()).map_err(|_| LevelCurveError::Overflow)?;
        Ok(Self {
            maximum_level,
            kind: CurveKind::Table(thresholds),
        })
    }

    pub fn maximum_level(&self) -> u32 {
        self.maximum_level
    }

    pub fn total_for_level(&self, level: u32) -> Option<u64> {
        (1..=self.maximum_level)
            .contains(&level)
            .then(|| self.threshold_wide(level) as u64)
    }

    fn threshold_wide(&self, level: u32) -> u128 {
        if level == 1 {
            return 0;
        }
        match &self.kind {
            CurveKind::Linear {
                first,
                second,
                growth,
            } => {
                let count = u128::from(level - 2);
                u128::from(*first)
                    + count * u128::from(*second)
                    + count * count.saturating_sub(1) / 2 * u128::from(*growth)
            }
            CurveKind::Table(thresholds) => u128::from(thresholds[level as usize - 1]),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Experience {
    curve: LevelCurve,
    total: u64,
    level: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExperienceGain {
    pub levels: u32,
    pub accepted: u64,
    pub discarded: u64,
}

impl Experience {
    pub fn new(curve: LevelCurve) -> Self {
        Self {
            curve,
            total: 0,
            level: 1,
        }
    }

    pub fn reset(&mut self) {
        self.total = 0;
        self.level = 1;
    }

    /// Uses integer binary search, not one iteration per level gained. XP beyond the cap is discarded.
    pub fn grant(&mut self, amount: u64) -> ExperienceGain {
        let cap = self.curve.threshold_wide(self.curve.maximum_level) as u64;
        let accepted = amount.min(cap - self.total);
        self.total += accepted;
        let mut gain = ExperienceGain {
            levels: 0,
            accepted,
            discarded: amount - accepted,
        };
        // Most pickups do not cross a level boundary; keep that path constant-time.
        if accepted == 0 || u128::from(self.total) < self.curve.threshold_wide(self.level + 1) {
            return gain;
        }
        let previous = self.level;
        let (mut low, mut high) = (self.level, self.curve.maximum_level);
        while low < high {
            let middle = low + (high - low).div_ceil(2);
            if self.curve.threshold_wide(middle) <= u128::from(self.total) {
                low = middle;
            } else {
                high = middle - 1;
            }
        }
        self.level = low;
        gain.levels = low - previous;
        gain
    }

    pub fn level(&self) -> u32 {
        self.level
    }
    pub fn total(&self) -> u64 {
        self.total
    }
    pub fn is_maxed(&self) -> bool {
        self.level == self.curve.maximum_level
    }

    /// XP accumulated within the current level; zero at the cap.
    pub fn current(&self) -> u64 {
        self.total - self.curve.threshold_wide(self.level) as u64
    }

    /// Full advancement cost of the current level, or None at the cap.
    pub fn required(&self) -> Option<u64> {
        (!self.is_maxed()).then(|| {
            (self.curve.threshold_wide(self.level + 1) - self.curve.threshold_wide(self.level))
                as u64
        })
    }

    pub fn fraction(&self) -> f32 {
        self.required()
            .map_or(1.0, |cost| (self.current() as f64 / cost as f64) as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_the_hosts_first_levels() {
        let mut xp = Experience::new(LevelCurve::linear(30, 48, 12, 1000).unwrap());
        assert_eq!(xp.grant(100).levels, 2);
        assert_eq!(xp.level(), 3);
        assert_eq!(xp.current(), 22);
        assert_eq!(xp.required(), Some(60));
        xp.reset();
        assert_eq!(xp.total(), 0);
        assert_eq!(xp.required(), Some(30));
        assert_eq!(xp.grant(1).levels, 0);
        assert_eq!(xp.current(), 1);
    }

    #[test]
    fn large_awards_and_caps_do_not_overflow() {
        let mut xp = Experience::new(LevelCurve::linear(1, 1, 0, u32::MAX).unwrap());
        let gain = xp.grant(u64::MAX);
        assert_eq!(gain.levels, u32::MAX - 1);
        assert_eq!(gain.accepted, u64::from(u32::MAX - 1));
        assert!(xp.is_maxed());
        assert_eq!(xp.required(), None);
        assert_eq!(xp.grant(u64::MAX).accepted, 0);
    }

    #[test]
    fn validates_tables_and_linear_overflow() {
        assert!(LevelCurve::from_costs([0]).is_err());
        assert!(LevelCurve::from_costs([u64::MAX, 1]).is_err());
        assert!(LevelCurve::linear(1, 1, u64::MAX, u32::MAX).is_err());
        let mut xp = Experience::new(LevelCurve::from_costs([10, 20, 40]).unwrap());
        assert_eq!(xp.grant(30).levels, 2);
        assert_eq!(xp.current(), 0);
        assert_eq!(xp.required(), Some(40));
        assert_eq!(xp.grant(100).discarded, 60);
    }
}
