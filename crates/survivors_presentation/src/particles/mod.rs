//! Bounded CPU particles rendered as one additive billboard mesh, with a private visual RNG.
mod buffer;
pub mod presets;
mod render;
mod settings;
#[cfg(test)]
mod tests;

use crate::{PresentationClock, PresentationSet};
use bevy::prelude::*;
pub use buffer::{ParticleField, ParticleStats};
pub use settings::{BurstStyle, EffectPriority, EffectQuality, ParticleSettings};

#[derive(Message, Clone, Copy)]
pub enum ParticleRequest {
    Burst(ParticleBurst),
    Clear,
}

#[derive(Clone, Copy)]
pub struct ParticleBurst {
    pub position: Vec3,
    pub direction: Vec3,
    pub style: BurstStyle,
    pub priority: EffectPriority,
}
impl ParticleBurst {
    pub fn at(position: Vec3, style: BurstStyle) -> Self {
        Self {
            position,
            direction: Vec3::ZERO,
            style,
            priority: EffectPriority::Combat,
        }
    }

    pub fn with_priority(mut self, priority: EffectPriority) -> Self {
        self.priority = priority;
        self
    }
}

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ParticleSet {
    Emit,
    Simulate,
    Draw,
}

pub struct ParticlePlugin;
impl Plugin for ParticlePlugin {
    fn build(&self, app: &mut App) {
        crate::schedule::register(app);
        app.init_resource::<PresentationClock>()
            .init_resource::<ParticleSettings>()
            .init_resource::<ParticleField>()
            .init_resource::<ParticleStats>()
            .add_message::<ParticleRequest>()
            .configure_sets(
                PostUpdate,
                (ParticleSet::Emit, ParticleSet::Simulate, ParticleSet::Draw)
                    .chain()
                    .in_set(PresentationSet::Feedback),
            )
            .add_systems(Startup, render::setup)
            .add_systems(PostUpdate, simulate.in_set(ParticleSet::Simulate))
            .add_systems(PostUpdate, render::draw.in_set(ParticleSet::Draw));
    }
}

fn simulate(
    time: Res<Time>,
    clock: Res<PresentationClock>,
    settings: Res<ParticleSettings>,
    mut field: ResMut<ParticleField>,
    mut stats: ResMut<ParticleStats>,
    mut requests: MessageReader<ParticleRequest>,
) {
    let delta = if clock.running {
        time.delta_secs()
    } else {
        0.0
    };
    field.advance(delta);
    if !settings.enabled || settings.validate().is_err() {
        field.clear();
        requests.clear();
        stats.active = 0;
        return;
    }
    field.trim(settings.max_active);
    let mut remaining = settings.max_per_frame;
    let mut bursts = 0;
    for request in requests.read() {
        match request {
            ParticleRequest::Clear => field.clear(),
            ParticleRequest::Burst(burst) => {
                // Even rejected bursts are consumed; they never become a delayed backlog.
                let allowed = settings.scaled_count(burst.style.count, burst.priority);
                if allowed == 0 {
                    stats.dropped_bursts = stats.dropped_bursts.saturating_add(1);
                    continue;
                }
                if bursts >= settings.max_bursts_per_frame {
                    stats.dropped_bursts = stats.dropped_bursts.saturating_add(1);
                    continue;
                }
                bursts += 1;
                let spawned = field.emit(burst, &settings, remaining);
                remaining -= spawned;
                stats.spawned = stats.spawned.saturating_add(spawned as u64);
                if spawned < usize::from(allowed) {
                    stats.dropped_bursts = stats.dropped_bursts.saturating_add(1);
                }
            }
        }
    }
    stats.active = field.len();
    stats.peak = stats.peak.max(stats.active);
}
