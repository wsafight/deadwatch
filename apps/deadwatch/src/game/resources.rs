use bevy::prelude::*;

use survivors_core::Experience;

use super::ProgressionConfig;

#[derive(Resource, Debug)]
pub struct RunStats {
    pub seed: u64,
    pub elapsed: f32,
    pub kills: u32,
    pub damage_dealt: f32,
    pub damage_taken: f32,
    pub healing_received: f32,
    pub progression: Experience,
}

impl Default for RunStats {
    fn default() -> Self {
        Self {
            seed: 0,
            elapsed: 0.0,
            kills: 0,
            damage_dealt: 0.0,
            damage_taken: 0.0,
            healing_received: 0.0,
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

#[derive(Resource)]
pub struct SpawnClock {
    pub cooldown: f32,
}

impl Default for SpawnClock {
    fn default() -> Self {
        Self { cooldown: 0.35 }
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
