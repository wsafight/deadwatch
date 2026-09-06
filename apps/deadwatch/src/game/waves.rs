use bevy::prelude::*;
use survivors_core::{WaveCadence, WaveSchedule, WaveSnapshot, WaveTimeline};

use super::{GameplayConfig, WaveConfig};
pub use survivors_core::WavePhase;

#[derive(Resource, Debug)]
pub struct WaveDirector {
    timeline: WaveTimeline,
    elite_cadence: WaveCadence,
    elite_pending: bool,
}

impl FromWorld for WaveDirector {
    fn from_world(world: &mut World) -> Self {
        Self::new(&world.resource::<GameplayConfig>().waves)
    }
}

impl WaveDirector {
    fn new(config: &WaveConfig) -> Self {
        let schedule = WaveSchedule::new(
            f64::from(config.duration),
            f64::from(config.intermission_duration),
            Some(config.count),
        )
        .expect("validated wave durations");
        let elite_cadence = WaveCadence::new(config.elite_first_wave, config.elite_every_waves)
            .expect("validated elite cadence");
        Self {
            timeline: WaveTimeline::new(schedule),
            elite_pending: elite_cadence.contains(1),
            elite_cadence,
        }
    }

    pub fn reset(&mut self, config: &WaveConfig) {
        *self = Self::new(config);
    }
    pub fn snapshot(&self) -> WaveSnapshot {
        self.timeline.snapshot()
    }

    pub fn advance(&mut self, delta: f64) {
        let before = self.snapshot().wave;
        self.timeline.advance(delta);
        if self.snapshot().wave != before {
            self.elite_pending = self.elite_wave();
        }
    }

    pub fn elite_wave(&self) -> bool {
        self.snapshot().phase != WavePhase::Complete
            && self.elite_cadence.contains(self.snapshot().wave)
    }

    pub fn spawning_enabled(&self) -> bool {
        self.snapshot().phase == WavePhase::Active
    }
    pub fn take_pending_elite(&mut self) -> bool {
        std::mem::take(&mut self.elite_pending)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elite_is_pending_once_per_qualifying_wave_and_reset() {
        let config = GameplayConfig::default();
        let mut director = WaveDirector::new(&config.waves);
        assert!(!director.take_pending_elite());
        director.advance(70.0);
        assert_eq!(director.snapshot().wave, 3);
        assert!(director.take_pending_elite());
        assert!(!director.take_pending_elite());
        director.advance(1.0);
        assert!(!director.take_pending_elite());
        director.reset(&config.waves);
        assert_eq!(director.snapshot().wave, 1);
        assert!(!director.take_pending_elite());
    }
}
