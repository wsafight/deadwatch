use crate::RunRng;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LootTableError {
    NoPositiveWeight,
    WeightOverflow,
}

impl std::fmt::Display for LootTableError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::NoPositiveWeight => "a weighted table needs at least one positive weight",
            Self::WeightOverflow => "the total drop weight exceeds u64::MAX",
        })
    }
}
impl std::error::Error for LootTableError {}

/// Compiles weights once. Sampling is O(log n), without per-roll allocation.
#[derive(Debug, Clone)]
pub struct WeightedTable<T> {
    entries: Vec<(u64, T)>,
    total: u64,
}

impl<T> WeightedTable<T> {
    /// Zero weights disable an entry; repeated values are permitted and keep their individual weights.
    pub fn new(entries: impl IntoIterator<Item = (T, u64)>) -> Result<Self, LootTableError> {
        let mut compiled = Vec::new();
        let mut total = 0_u64;
        for (value, weight) in entries {
            if weight == 0 {
                continue;
            }
            total = total
                .checked_add(weight)
                .ok_or(LootTableError::WeightOverflow)?;
            compiled.push((total, value));
        }
        if compiled.is_empty() {
            return Err(LootTableError::NoPositiveWeight);
        }
        Ok(Self {
            entries: compiled,
            total,
        })
    }

    pub fn total_weight(&self) -> u64 {
        self.total
    }

    /// Useful with an externally supplied random source: ticket must be in 0..total_weight().
    pub fn select(&self, ticket: u64) -> Option<&T> {
        if ticket >= self.total {
            return None;
        }
        let index = self.entries.partition_point(|(end, _)| *end <= ticket);
        Some(&self.entries[index].1)
    }

    pub fn sample(&self, rng: &mut RunRng) -> &T {
        if self.entries.len() == 1 {
            return &self.entries[0].1;
        }
        self.select(rng.below(self.total))
            .expect("bounded random ticket")
    }
}

/// Guaranteed drops plus independent weighted groups. Each group selects one item or explicit None.
#[derive(Debug, Clone)]
pub struct DropTable<T> {
    guaranteed: Vec<T>,
    groups: Vec<WeightedTable<Option<T>>>,
}

impl<T: Clone> DropTable<T> {
    pub fn new(guaranteed: Vec<T>, groups: Vec<WeightedTable<Option<T>>>) -> Self {
        Self { guaranteed, groups }
    }

    /// Replaces the output, retaining its capacity. Groups roll in declaration order, with replacement.
    pub fn roll_into(&self, rng: &mut RunRng, output: &mut Vec<T>) {
        output.clear();
        output.extend(self.guaranteed.iter().cloned());
        for group in &self.groups {
            if let Some(item) = group.sample(rng) {
                output.push(item.clone());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_weight_boundaries_and_zero_weight_entries() {
        let table = WeightedTable::new([("disabled", 0), ("a", 2), ("b", 3)]).unwrap();
        assert_eq!(table.total_weight(), 5);
        assert_eq!(table.select(0), Some(&"a"));
        assert_eq!(table.select(1), Some(&"a"));
        assert_eq!(table.select(2), Some(&"b"));
        assert_eq!(table.select(4), Some(&"b"));
        assert_eq!(table.select(5), None);
        assert!(WeightedTable::new([(1, 0)]).is_err());
        assert!(WeightedTable::new([(1, u64::MAX), (2, 1)]).is_err());
    }

    #[test]
    fn guaranteed_and_optional_drops_replace_the_previous_roll() {
        let table = DropTable::new(
            vec![1],
            vec![
                WeightedTable::new([(Some(2), 1)]).unwrap(),
                WeightedTable::new([(None, 1)]).unwrap(),
            ],
        );
        let mut output = vec![99];
        let mut rng = RunRng::new(42);
        table.roll_into(&mut rng, &mut output);
        assert_eq!(output, [1, 2]);
        table.roll_into(&mut rng, &mut output);
        assert_eq!(output, [1, 2]);
    }

    #[test]
    fn identical_seeds_produce_identical_weighted_rolls() {
        let table = WeightedTable::new([(1, 1), (2, 3), (3, 8)]).unwrap();
        let (mut first, mut second) = (RunRng::new(12), RunRng::new(12));
        for _ in 0..64 {
            assert_eq!(table.sample(&mut first), table.sample(&mut second));
        }
    }
}
