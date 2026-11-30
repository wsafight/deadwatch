//! Voice-capped one-shot audio spawning and fixed-slot cue cooldown throttling.

use bevy::{audio::Volume, prelude::*};

/// Marker component for pooled/capped one-shot audio playback entities.
#[derive(Component)]
pub struct AudioVoice;

/// Zero-allocation fixed-size cooldown table for throttling repetitive sound cues.
#[derive(Debug, Clone)]
pub struct CueThrottle<const N: usize> {
    remaining: [f32; N],
}

impl<const N: usize> Default for CueThrottle<N> {
    fn default() -> Self {
        Self {
            remaining: [0.0; N],
        }
    }
}

impl<const N: usize> CueThrottle<N> {
    pub fn tick(&mut self, dt: f32) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        for slot in &mut self.remaining {
            *slot = (*slot - dt).max(0.0);
        }
    }

    pub fn ready(&self, slot: usize) -> bool {
        self.remaining.get(slot).is_some_and(|t| *t <= 0.0)
    }

    pub fn trigger(&mut self, slot: usize, cooldown: f32) {
        if let Some(entry) = self.remaining.get_mut(slot) {
            *entry = cooldown.max(0.0);
        }
    }
}

/// Spawns a despawning one-shot [`AudioPlayer`] if `active_voices < max_voices`.
pub fn spawn_voice_capped(
    commands: &mut Commands,
    active_voices: &mut usize,
    max_voices: usize,
    handle: &Handle<AudioSource>,
    base_volume: f32,
    scale: f32,
) -> bool {
    if *active_voices >= max_voices {
        return false;
    }
    let volume = (base_volume * scale).clamp(0.0, 1.0);
    commands.spawn((
        AudioVoice,
        AudioPlayer(handle.clone()),
        PlaybackSettings::DESPAWN.with_volume(Volume::Linear(volume)),
    ));
    *active_voices += 1;
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn throttle_ticks_down_and_blocks_until_ready() {
        let mut throttle = CueThrottle::<3>::default();
        assert!(throttle.ready(0));
        throttle.trigger(0, 0.25);
        assert!(!throttle.ready(0));
        throttle.tick(0.10);
        assert!(!throttle.ready(0));
        throttle.tick(0.20);
        assert!(throttle.ready(0));
    }
}
