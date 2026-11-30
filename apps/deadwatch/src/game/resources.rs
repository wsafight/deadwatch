use bevy::prelude::*;

use survivors_core::Experience;

use super::ProgressionConfig;

#[derive(Resource, Debug)]
pub struct RunStats {
    pub seed: u64,
    pub elapsed: f32,
    pub kills: u32,
    pub gold: u64,
    pub damage_dealt: f32,
    pub damage_taken: f32,
    pub healing_received: f32,
    pub unique_damage: f32,
    pub unique_healing: f32,
    pub unique_mitigated: f32,
    pub overdrive_damage: f32,
    pub weapon_damage: f32,
    pub skill_damage: f32,
    pub reaction_damage: f32,
    pub absorbed: f32,
    pub last_reaction: &'static str,
    pub melt: u32,
    pub shatter: u32,
    pub overload: u32,
    pub rupture: u32,
    pub fragile: u32,
    pub death_source: String,
    pub pending_hit: String,
    pub death_wave: u32,
    pub weapon_shots: u32,
    pub weapon_hits: u32,
    pub combo: u32,
    pub combo_timer: f32,
    pub best_combo: u32,
    pub progression: Experience,
}

impl Default for RunStats {
    fn default() -> Self {
        Self {
            seed: 0,
            elapsed: 0.0,
            kills: 0,
            gold: 0,
            damage_dealt: 0.0,
            damage_taken: 0.0,
            healing_received: 0.0,
            unique_damage: 0.0,
            unique_healing: 0.0,
            unique_mitigated: 0.0,
            overdrive_damage: 0.0,
            weapon_damage: 0.0,
            skill_damage: 0.0,
            reaction_damage: 0.0,
            absorbed: 0.0,
            last_reaction: "",
            melt: 0,
            shatter: 0,
            overload: 0,
            rupture: 0,
            fragile: 0,
            death_source: String::new(),
            pending_hit: String::new(),
            death_wave: 0,
            weapon_shots: 0,
            weapon_hits: 0,
            combo: 0,
            combo_timer: 0.0,
            best_combo: 0,
            progression: Experience::new(
                ProgressionConfig::default()
                    .curve()
                    .expect("valid default curve"),
            ),
        }
    }
}

impl RunStats {
    pub fn reset(&mut self, seed: u64, progression: &ProgressionConfig) {
        *self = Self::default();
        self.seed = seed;
        self.progression =
            Experience::new(progression.curve().expect("validated experience curve"));
    }

    pub fn gain_experience(&mut self, amount: u64) -> u32 {
        self.progression.grant(amount).levels
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn experience_can_grant_multiple_levels() {
        let mut stats = RunStats::default();

        let gained = stats.gain_experience(100);

        assert_eq!(gained, 2);
        assert_eq!(stats.progression.level(), 3);
        assert_eq!(stats.progression.current(), 22);
        assert_eq!(stats.progression.required(), Some(60));
    }

    #[test]
    fn reset_clears_run_counters_but_applies_the_new_seed() {
        let mut stats = RunStats {
            kills: 42,
            gold: 999,
            damage_dealt: 1234.0,
            combo: 7,
            ..RunStats::default()
        };
        stats.gain_experience(500);

        stats.reset(1337, &ProgressionConfig::default());

        assert_eq!(stats.seed, 1337);
        assert_eq!(stats.kills, 0);
        assert_eq!(stats.gold, 0);
        assert_eq!(stats.damage_dealt, 0.0);
        assert_eq!(stats.combo, 0);
        assert_eq!(stats.progression.level(), 1);
        assert_eq!(stats.progression.current(), 0);
    }

    #[test]
    fn zero_experience_grants_no_levels() {
        let mut stats = RunStats::default();
        assert_eq!(stats.gain_experience(0), 0);
        assert_eq!(stats.progression.level(), 1);
    }

    #[test]
    fn huge_experience_grants_stay_finite() {
        let mut stats = RunStats::default();
        let gained = stats.gain_experience(u64::MAX / 2);
        assert!(stats.progression.level() > 1);
        assert!(gained > 0);
        assert!(stats.progression.current() < u64::MAX);
    }
}
