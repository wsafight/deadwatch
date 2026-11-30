//! Reusable trauma-based camera shake for `WorldCamera` views.

use crate::{PresentationClock, PresentationSet, WorldCamera};
use bevy::prelude::*;

pub const DEFAULT_MAX_SHAKE_OFFSET: f32 = 16.0;
pub const DEFAULT_TRAUMA_DECAY: f32 = 2.6;

/// Trauma-based camera shake resource. Host adapters feed events via [`CameraShake::add_trauma`].
#[derive(Resource, Debug, Clone)]
pub struct CameraShake {
    trauma: f32,
    phase: f32,
    previous_offset: Vec3,
    pub max_offset: f32,
    pub decay: f32,
}

impl Default for CameraShake {
    fn default() -> Self {
        Self {
            trauma: 0.0,
            phase: 0.0,
            previous_offset: Vec3::ZERO,
            max_offset: DEFAULT_MAX_SHAKE_OFFSET,
            decay: DEFAULT_TRAUMA_DECAY,
        }
    }
}

impl CameraShake {
    pub fn trauma(&self) -> f32 {
        self.trauma
    }

    pub fn add_trauma(&mut self, amount: f32) {
        if amount.is_finite() && amount > 0.0 {
            self.trauma = (self.trauma + amount).clamp(0.0, 1.0);
        }
    }

    pub fn reset(&mut self) {
        self.trauma = 0.0;
    }

    pub fn step_offset(&mut self, dt: f32) -> Vec3 {
        if !dt.is_finite() || dt <= 0.0 {
            return Vec3::ZERO;
        }
        self.trauma = (self.trauma - self.decay * dt).max(0.0);
        if self.trauma <= 0.001 {
            self.trauma = 0.0;
            return Vec3::ZERO;
        }
        self.phase += dt * 42.0;
        let magnitude = self.trauma * self.trauma * self.max_offset;
        let x = (self.phase * 1.13).sin() * 0.65 + (self.phase * 2.41).cos() * 0.35;
        let z = (self.phase * 1.37).cos() * 0.65 + (self.phase * 2.19).sin() * 0.35;
        Vec3::new(x * magnitude, 0.0, z * magnitude)
    }
}

/// Installs [`CameraShake`] and schedules pre/post camera offset application around [`PresentationSet::Camera`].
pub struct CameraShakePlugin;

impl Plugin for CameraShakePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CameraShake>().add_systems(
            PostUpdate,
            (
                remove_previous_shake.before(PresentationSet::Camera),
                apply_camera_shake.after(PresentationSet::Camera),
            ),
        );
    }
}

pub fn remove_previous_shake(
    mut shake: ResMut<CameraShake>,
    mut cameras: Query<&mut Transform, With<WorldCamera>>,
) {
    if shake.previous_offset == Vec3::ZERO {
        return;
    }
    for mut transform in &mut cameras {
        transform.translation -= shake.previous_offset;
    }
    shake.previous_offset = Vec3::ZERO;
}

pub fn apply_camera_shake(
    time: Res<Time>,
    clock: Res<PresentationClock>,
    mut shake: ResMut<CameraShake>,
    mut cameras: Query<&mut Transform, With<WorldCamera>>,
) {
    if !clock.running {
        shake.reset();
        return;
    }
    let offset = shake.step_offset(time.delta_secs());
    if offset == Vec3::ZERO {
        return;
    }
    for mut transform in &mut cameras {
        transform.translation += offset;
    }
    shake.previous_offset = offset;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trauma_clamps_and_decays_to_zero() {
        let mut shake = CameraShake::default();
        shake.add_trauma(2.5);
        assert_eq!(shake.trauma(), 1.0);
        let offset = shake.step_offset(0.016);
        assert!(offset.length() > 0.0 && offset.length() <= DEFAULT_MAX_SHAKE_OFFSET * 1.5);
        for _ in 0..40 {
            shake.step_offset(0.05);
        }
        assert_eq!(shake.trauma(), 0.0);
        assert_eq!(shake.step_offset(0.016), Vec3::ZERO);
    }
}
