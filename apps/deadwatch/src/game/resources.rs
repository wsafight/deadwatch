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
}
