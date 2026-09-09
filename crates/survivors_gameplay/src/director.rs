//! Reusable wave events and bounded spawn pacing. Hosts still choose what and where to spawn.
use bevy::prelude::*;
use survivors_core::{WaveCadence, WavePhase, WaveSchedule, WaveSnapshot, WaveTimeline};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpawnPacing {
    pub active_limit: usize,
    pub initial_delay: f32,
    pub interval_start: f32,
    pub interval_decay_per_second: f32,
    pub minimum_interval: f32,
    pub batch_growth_seconds: f32,
    pub maximum_batch: usize,
}
impl SpawnPacing {
    pub fn validate(self) -> Result<(), &'static str> {
        if self.active_limit == 0
            || self.maximum_batch == 0
            || ![
                self.initial_delay,
                self.interval_start,
                self.interval_decay_per_second,
                self.minimum_interval,
                self.batch_growth_seconds,
            ]
            .into_iter()
            .all(f32::is_finite)
            || self.initial_delay < 0.0
            || self.interval_start <= 0.0
            || self.interval_decay_per_second < 0.0
            || self.minimum_interval <= 0.0
            || self.minimum_interval > self.interval_start
            || self.batch_growth_seconds <= 0.0
        {
            return Err("invalid spawn pacing");
        }
        Ok(())
    }
    pub fn interval(self, elapsed: f32) -> f32 {
        if !elapsed.is_finite() || elapsed < 0.0 {
            return self.interval_start;
        }
        (self.interval_start - elapsed * self.interval_decay_per_second)
            .clamp(self.minimum_interval, self.interval_start)
    }
    pub fn batch(self, elapsed: f32) -> usize {
        if !elapsed.is_finite() || elapsed < 0.0 {
            return 1;
        }
        ((elapsed / self.batch_growth_seconds) as usize)
            .saturating_add(1)
            .min(self.maximum_batch)
    }
}

#[derive(Resource, Debug)]
pub struct SpawnDirector {
    cooldown: f32,
}
impl SpawnDirector {
    pub fn new(settings: SpawnPacing) -> Result<Self, &'static str> {
        settings.validate()?;
        Ok(Self {
            cooldown: settings.initial_delay,
        })
    }
    pub fn reset(&mut self, settings: SpawnPacing) -> Result<(), &'static str> {
        settings.validate()?;
        self.cooldown = settings.initial_delay;
        Ok(())
    }
    pub fn poll(
        &mut self,
        settings: SpawnPacing,
        delta: f32,
        elapsed: f32,
        active: usize,
        enabled: bool,
    ) -> usize {
        if settings.validate().is_err() || !delta.is_finite() || delta < 0.0 {
            return 0;
        }
        if !enabled {
            self.cooldown = self.cooldown.max(settings.minimum_interval);
            return 0;
        }
        self.cooldown = (self.cooldown - delta).max(0.0);
        if self.cooldown > 0.0 || active >= settings.active_limit {
            return 0;
        }
        self.cooldown = settings.interval(elapsed);
        settings
            .batch(elapsed)
            .min(settings.active_limit.saturating_sub(active))
    }
}

#[derive(Resource, Debug)]
pub struct WaveDirector {
    timeline: WaveTimeline,
    elite_cadence: WaveCadence,
    elite_pending: bool,
}
impl WaveDirector {
    pub fn new(schedule: WaveSchedule, elite_cadence: WaveCadence) -> Self {
        Self {
            timeline: WaveTimeline::new(schedule),
            elite_pending: elite_cadence.contains(1),
            elite_cadence,
        }
    }
    pub fn reset(&mut self, schedule: WaveSchedule, elite_cadence: WaveCadence) {
        *self = Self::new(schedule, elite_cadence);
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

    fn pacing() -> SpawnPacing {
        SpawnPacing {
            active_limit: 10,
            initial_delay: 0.5,
            interval_start: 0.4,
            interval_decay_per_second: 0.01,
            minimum_interval: 0.1,
            batch_growth_seconds: 10.0,
            maximum_batch: 4,
        }
    }

    #[test]
    fn spawn_pacing_respects_delay_budget_and_growth() {
        let settings = pacing();
        let mut director = SpawnDirector::new(settings).unwrap();
        assert_eq!(director.poll(settings, 0.25, 0.0, 0, true), 0);
        assert_eq!(director.poll(settings, 0.25, 0.0, 0, true), 1);
        assert_eq!(director.poll(settings, 0.4, 35.0, 8, true), 2);
        assert_eq!(director.poll(settings, 1.0, 35.0, 10, true), 0);
        assert_eq!(director.poll(settings, 1.0, 35.0, 0, false), 0);
        assert_eq!(director.poll(settings, 0.05, 35.0, 0, true), 0);
    }

    #[test]
    fn elite_is_pending_once_per_qualifying_wave_and_reset() {
        let schedule = WaveSchedule::new(30.0, 5.0, Some(10)).unwrap();
        let cadence = WaveCadence::new(3, 3).unwrap();
        let mut director = WaveDirector::new(schedule, cadence);
        assert!(!director.take_pending_elite());
        director.advance(70.0);
        assert_eq!(director.snapshot().wave, 3);
        assert!(director.take_pending_elite());
        assert!(!director.take_pending_elite());
        director.reset(schedule, cadence);
        assert_eq!(director.snapshot().wave, 1);
        assert!(!director.take_pending_elite());
    }
}
