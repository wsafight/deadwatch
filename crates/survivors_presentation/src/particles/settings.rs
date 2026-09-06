use bevy::prelude::*;
use survivors_core::{ValidationError, validate_range};

pub const HARD_LIMIT: usize = 4096;

#[derive(Resource, Clone)]
pub struct ParticleSettings {
    pub enabled: bool,
    pub max_active: usize,
    pub max_per_frame: usize,
    pub max_bursts_per_frame: usize,
    /// Host-owned view focus, in rendered world coordinates.
    pub origin: Vec3,
    pub cull_distance: f32,
}
impl Default for ParticleSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            max_active: 768,
            max_per_frame: 160,
            max_bursts_per_frame: 64,
            origin: Vec3::ZERO,
            cull_distance: 1100.0,
        }
    }
}
impl ParticleSettings {
    pub fn validate(&self) -> Result<(), ValidationError> {
        if self.max_active > HARD_LIMIT
            || self.max_per_frame > HARD_LIMIT
            || self.max_bursts_per_frame > HARD_LIMIT
            || !self.origin.is_finite()
        {
            return Err(ValidationError::new(
                "particles.budget",
                "invalid origin or budget exceeds 4096",
            ));
        }
        validate_range(
            "particles.cull_distance",
            self.cull_distance,
            0.0..=100_000.0,
        )
    }
}

/// A burst snapshots these values. Ranges use x = minimum and y = maximum.
#[derive(Clone, Copy)]
pub struct BurstStyle {
    pub count: u16,
    pub lifetime: Vec2,
    pub speed: Vec2,
    pub lift: Vec2,
    pub size: Vec2,
    /// Horizontal spread around the burst direction, in radians.
    pub spread: f32,
    /// Emit around a ring instead of one point; ring samples are evenly distributed.
    pub radius: f32,
    pub gravity: f32,
    pub drag: f32,
    pub stretch: f32,
    pub color: Color,
    pub end_color: Color,
}
impl Default for BurstStyle {
    fn default() -> Self {
        Self {
            count: 8,
            lifetime: Vec2::new(0.2, 0.45),
            speed: Vec2::new(35.0, 100.0),
            lift: Vec2::new(12.0, 55.0),
            size: Vec2::new(4.0, 8.0),
            spread: std::f32::consts::TAU,
            radius: 0.0,
            gravity: 80.0,
            drag: 2.0,
            stretch: 1.0,
            color: Color::srgb(1.0, 0.8, 0.3),
            end_color: Color::srgba(1.0, 0.25, 0.05, 0.0),
        }
    }
}
impl BurstStyle {
    pub fn validate(&self) -> Result<(), ValidationError> {
        if self.count > 256 {
            return Err(ValidationError::new("particles.count", "burst exceeds 256"));
        }
        for (field, range, min, max) in [
            ("particles.lifetime", self.lifetime, 0.01, 10.0),
            ("particles.speed", self.speed, 0.0, 5000.0),
            ("particles.lift", self.lift, -5000.0, 5000.0),
            ("particles.size", self.size, 0.1, 200.0),
        ] {
            validate_range(field, range.x, min..=max)?;
            validate_range(field, range.y, range.x..=max)?;
        }
        for (field, value, max) in [
            ("particles.spread", self.spread, std::f32::consts::TAU),
            ("particles.radius", self.radius, 5000.0),
            ("particles.gravity", self.gravity, 5000.0),
            ("particles.drag", self.drag, 100.0),
            ("particles.stretch", self.stretch, 10.0),
        ] {
            validate_range(field, value, 0.0..=max)?;
        }
        if [self.color, self.end_color].iter().any(|color| {
            color
                .to_linear()
                .to_f32_array()
                .iter()
                .any(|value| !value.is_finite() || *value < 0.0 || *value > 1.0)
        }) {
            return Err(ValidationError::new(
                "particles.color",
                "channels must be in 0..=1",
            ));
        }
        Ok(())
    }
}
