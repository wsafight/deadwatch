use super::{ParticleBurst, ParticleSettings};
use bevy::prelude::*;
use survivors_core::RunRng;

#[derive(Resource, Default)]
pub struct ParticleStats {
    pub active: usize,
    pub peak: usize,
    pub spawned: u64,
    pub dropped_bursts: u64,
}

pub(super) struct Particle {
    pub position: Vec3,
    pub velocity: Vec3,
    pub age: f32,
    pub lifetime: f32,
    pub size: f32,
    pub stretch: f32,
    pub colors: [Vec4; 2],
    gravity: f32,
    drag: f32,
}
impl Particle {
    pub fn fraction(&self) -> f32 {
        (self.age / self.lifetime).clamp(0.0, 1.0)
    }
}

#[derive(Resource)]
pub struct ParticleField {
    pub(super) particles: Vec<Particle>,
    rng: RunRng,
}
impl Default for ParticleField {
    fn default() -> Self {
        Self {
            particles: Vec::with_capacity(768),
            rng: RunRng::new(0x5041_5254_4943_4c45),
        }
    }
}
impl ParticleField {
    pub fn len(&self) -> usize {
        self.particles.len()
    }
    pub fn is_empty(&self) -> bool {
        self.particles.is_empty()
    }
    pub fn clear(&mut self) {
        self.particles.clear();
    }
    pub(super) fn trim(&mut self, limit: usize) {
        self.particles.truncate(limit);
    }

    pub(super) fn advance(&mut self, delta: f32) {
        if !delta.is_finite() || delta <= 0.0 {
            return;
        }
        // Lifetime follows elapsed time; integration is capped after a long suspended frame.
        let step = delta.min(0.1);
        for particle in &mut self.particles {
            particle.age += delta;
            particle.velocity.y -= particle.gravity * step;
            particle.velocity *= (-particle.drag * step).exp();
            particle.position += particle.velocity * step;
        }
        self.particles
            .retain(|particle| particle.age < particle.lifetime);
    }

    pub(super) fn emit(
        &mut self,
        burst: &ParticleBurst,
        settings: &ParticleSettings,
        budget: usize,
    ) -> usize {
        if settings.validate().is_err()
            || !settings.enabled
            || burst.style.validate().is_err()
            || !burst.position.is_finite()
            || !burst.direction.is_finite()
            || burst.position.distance_squared(settings.origin) > settings.cull_distance.powi(2)
        {
            return 0;
        }
        let count = usize::from(settings.scaled_count(burst.style.count, burst.priority))
            .min(budget)
            .min(settings.max_active.saturating_sub(self.len()));
        let style = burst.style;
        let base = burst.direction.z.atan2(burst.direction.x);
        for index in 0..count {
            let offset = if style.radius > 0.0 {
                ((index as f32 + self.rng.range_f32(0.0, 0.5)) / count as f32 - 0.5) * style.spread
            } else {
                self.rng.range_f32(-style.spread * 0.5, style.spread * 0.5)
            };
            let angle = base + offset;
            let radial = Vec3::new(angle.cos(), 0.0, angle.sin());
            self.particles.push(Particle {
                position: burst.position + radial * style.radius,
                velocity: radial * self.rng.range_f32(style.speed.x, style.speed.y)
                    + Vec3::Y * self.rng.range_f32(style.lift.x, style.lift.y),
                age: 0.0,
                lifetime: self.rng.range_f32(style.lifetime.x, style.lifetime.y),
                size: self.rng.range_f32(style.size.x, style.size.y),
                stretch: style.stretch,
                colors: [style.color, style.end_color]
                    .map(|c| Vec4::from_array(c.to_linear().to_f32_array())),
                gravity: style.gravity,
                drag: style.drag,
            });
        }
        count
    }
}
