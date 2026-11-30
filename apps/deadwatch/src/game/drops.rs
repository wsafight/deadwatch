use bevy::prelude::*;
use survivors_core::{DropTable, RunRng, WeightedTable};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnemyDrop {
    Experience,
    Healing,
}

#[derive(Resource)]
pub struct EnemyDropTables {
    frequency: u64,
    ordinary: Option<DropTable<EnemyDrop>>,
    elite: Option<DropTable<EnemyDrop>>,
    output: Vec<EnemyDrop>,
}

impl Default for EnemyDropTables {
    fn default() -> Self {
        Self {
            frequency: 0,
            ordinary: None,
            elite: None,
            output: Vec::with_capacity(2),
        }
    }
}

fn heal_group(frequency: u64) -> WeightedTable<Option<EnemyDrop>> {
    WeightedTable::new([
        (Some(EnemyDrop::Healing), 1),
        (None, frequency.saturating_sub(1)),
    ])
    .expect("one positive weight, bounded by configured frequency")
}

impl EnemyDropTables {
    pub fn roll(&mut self, elite: bool, frequency: u64, rng: &mut RunRng) -> &[EnemyDrop] {
        if self.ordinary.is_none() || self.frequency != frequency {
            self.frequency = frequency;
            self.ordinary = Some(DropTable::new(
                vec![EnemyDrop::Experience],
                vec![heal_group(frequency)],
            ));
            // Elites still roll a heal, but not every kill — about 6× ordinary rate.
            self.elite = Some(DropTable::new(
                vec![EnemyDrop::Experience],
                vec![heal_group(frequency.max(6) / 6)],
            ));
        }
        let table = if elite {
            self.elite.as_ref().unwrap()
        } else {
            self.ordinary.as_ref().unwrap()
        };
        table.roll_into(rng, &mut self.output);
        &self.output
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_rules_and_live_frequency_changes_use_the_shared_table() {
        let mut tables = EnemyDropTables::default();
        let mut rng = RunRng::new(4);
        let elite = tables.roll(true, 18, &mut rng);
        assert_eq!(elite[0], EnemyDrop::Experience);
        assert!(elite.len() <= 2);
        for _ in 0..16 {
            let drops = tables.roll(false, 18, &mut rng);
            assert_eq!(drops[0], EnemyDrop::Experience);
            assert!(drops.len() <= 2);
        }
        assert_eq!(
            tables.roll(false, 1, &mut rng),
            [EnemyDrop::Experience, EnemyDrop::Healing]
        );
    }

    #[test]
    fn frequency_zero_and_one_never_panic_and_always_heal() {
        let mut tables = EnemyDropTables::default();
        let mut rng = RunRng::new(1);
        for frequency in [0, 1] {
            for _ in 0..8 {
                assert_eq!(
                    tables.roll(false, frequency, &mut rng),
                    [EnemyDrop::Experience, EnemyDrop::Healing]
                );
            }
        }
    }

    #[test]
    fn elites_heal_more_often_than_ordinary_enemies() {
        let mut tables = EnemyDropTables::default();
        let mut rng = RunRng::new(42);
        let count_heals = |elite: bool, tables: &mut EnemyDropTables, rng: &mut RunRng| {
            (0..600)
                .filter(|_| {
                    tables
                        .roll(elite, 18, rng)
                        .contains(&EnemyDrop::Healing)
                })
                .count()
        };
        let elite_heals = count_heals(true, &mut tables, &mut rng);
        let ordinary_heals = count_heals(false, &mut tables, &mut rng);
        assert!(
            elite_heals > ordinary_heals,
            "elite {elite_heals} should exceed ordinary {ordinary_heals}"
        );
        // Ordinary rate is 1/18 (~33 in 600); allow generous statistical slack.
        assert!(ordinary_heals < 120, "ordinary heals {ordinary_heals} far above the 1/18 rate");
    }

    #[test]
    fn live_frequency_changes_rebuild_the_tables() {
        let mut tables = EnemyDropTables::default();
        let mut rng = RunRng::new(4);
        let _ = tables.roll(false, 18, &mut rng);
        // Switching to frequency 1 must take effect immediately, not reuse the old table.
        for _ in 0..4 {
            assert_eq!(
                tables.roll(false, 1, &mut rng),
                [EnemyDrop::Experience, EnemyDrop::Healing]
            );
        }
    }
}
