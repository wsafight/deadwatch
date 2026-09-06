#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WavePhase {
    Active,
    Intermission,
    Complete,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WaveSnapshot {
    pub wave: u32,
    pub phase: WavePhase,
    pub remaining: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaveError {
    InvalidDuration,
    InvalidCount,
    InvalidCadence,
}

impl std::fmt::Display for WaveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::InvalidDuration => "wave durations must be finite with a positive active interval and a nonnegative break",
            Self::InvalidCount => "wave count must be positive",
            Self::InvalidCadence => "first wave and cadence must be positive",
        })
    }
}
impl std::error::Error for WaveError {}

#[derive(Debug, Clone, Copy)]
pub struct WaveSchedule {
    active: f64,
    intermission: f64,
    count: u32,
}

impl WaveSchedule {
    /// None runs until the u32 wave counter's ceiling. A finite schedule ends after its last active phase.
    pub fn new(active: f64, intermission: f64, count: Option<u32>) -> Result<Self, WaveError> {
        let count = count.unwrap_or(u32::MAX);
        if count == 0 {
            return Err(WaveError::InvalidCount);
        }
        let schedule = Self {
            active,
            intermission,
            count,
        };
        if !active.is_finite()
            || active <= 0.0
            || !intermission.is_finite()
            || intermission < 0.0
            || !(active + intermission).is_finite()
            || !schedule.duration().is_finite()
        {
            return Err(WaveError::InvalidDuration);
        }
        Ok(schedule)
    }

    fn duration(&self) -> f64 {
        f64::from(self.count - 1) * (self.active + self.intermission) + self.active
    }

    fn at(&self, elapsed: f64) -> WaveSnapshot {
        if elapsed >= self.duration() {
            return WaveSnapshot {
                wave: self.count,
                phase: WavePhase::Complete,
                remaining: 0.0,
            };
        }
        let cycle = self.active + self.intermission;
        let index = (elapsed / cycle).floor().min(f64::from(self.count - 1)) as u32;
        let phase_elapsed = (elapsed - f64::from(index) * cycle).max(0.0);
        let (phase, remaining) = if phase_elapsed < self.active {
            (WavePhase::Active, self.active - phase_elapsed)
        } else {
            (WavePhase::Intermission, cycle - phase_elapsed)
        };
        WaveSnapshot {
            wave: index + 1,
            phase,
            remaining: remaining.max(0.0),
        }
    }
}

#[derive(Debug, Clone)]
pub struct WaveTimeline {
    schedule: WaveSchedule,
    elapsed: f64,
    snapshot: WaveSnapshot,
}

impl WaveTimeline {
    pub fn new(schedule: WaveSchedule) -> Self {
        Self {
            schedule,
            elapsed: 0.0,
            snapshot: schedule.at(0.0),
        }
    }

    pub fn reset(&mut self) {
        self.elapsed = 0.0;
        self.snapshot = self.schedule.at(0.0);
    }

    pub fn snapshot(&self) -> WaveSnapshot {
        self.snapshot
    }
    pub fn elapsed(&self) -> f64 {
        self.elapsed
    }

    /// O(1) even when a frame skips many waves. Invalid deltas are ignored; skipped phases are not replayed.
    pub fn advance(&mut self, delta: f64) -> bool {
        if !delta.is_finite() || delta <= 0.0 {
            return false;
        }
        let before = self.snapshot;
        self.elapsed = (self.elapsed + delta).min(self.schedule.duration());
        self.snapshot = self.schedule.at(self.elapsed);
        self.snapshot.wave != before.wave || self.snapshot.phase != before.phase
    }
}

/// A host-neutral periodic rule, e.g. every third wave starting at wave three.
#[derive(Debug, Clone, Copy)]
pub struct WaveCadence {
    first: u32,
    every: u32,
}

impl WaveCadence {
    pub fn new(first: u32, every: u32) -> Result<Self, WaveError> {
        if first == 0 || every == 0 {
            return Err(WaveError::InvalidCadence);
        }
        Ok(Self { first, every })
    }

    pub fn contains(&self, wave: u32) -> bool {
        wave >= self.first && (wave - self.first).is_multiple_of(self.every)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boundaries_and_last_wave_have_no_extra_break() {
        let mut timeline = WaveTimeline::new(WaveSchedule::new(30.0, 5.0, Some(2)).unwrap());
        timeline.advance(30.0);
        assert_eq!(timeline.snapshot().phase, WavePhase::Intermission);
        assert_eq!(timeline.snapshot().remaining, 5.0);
        timeline.advance(5.0);
        assert_eq!(timeline.snapshot().wave, 2);
        assert_eq!(timeline.snapshot().phase, WavePhase::Active);
        timeline.advance(30.0);
        assert_eq!(timeline.snapshot().phase, WavePhase::Complete);
        assert!(!timeline.advance(1000.0));
        timeline.reset();
        assert_eq!(timeline.snapshot().wave, 1);
    }

    #[test]
    fn skipped_waves_zero_break_and_invalid_deltas_are_bounded() {
        let mut timeline = WaveTimeline::new(WaveSchedule::new(10.0, 0.0, None).unwrap());
        timeline.advance(1000.0);
        assert_eq!(timeline.snapshot().wave, 101);
        for delta in [f64::NAN, f64::INFINITY, -1.0] {
            assert!(!timeline.advance(delta));
        }
        timeline.advance(f64::MAX);
        assert_eq!(timeline.snapshot().wave, u32::MAX);
        assert_eq!(timeline.snapshot().phase, WavePhase::Complete);
        assert!(WaveSchedule::new(0.0, 1.0, None).is_err());
        assert!(WaveSchedule::new(1.0, -1.0, None).is_err());
        assert!(WaveCadence::new(1, 0).is_err());
        let cadence = WaveCadence::new(3, 3).unwrap();
        assert!(!cadence.contains(0));
        assert!(!cadence.contains(2));
        assert!(cadence.contains(3));
        assert!(cadence.contains(6));
    }
}
