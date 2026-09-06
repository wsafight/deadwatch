use bevy::{prelude::*, text::FontSource};
use survivors_core::{ValidationError, validate_range};

#[derive(Resource, Clone)]
pub struct FeedbackSettings {
    pub max_active: usize,
    pub max_per_frame: usize,
    pub duration: f32,
    pub height: f32,
    pub rise_speed: f32,
    pub font: FontSource,
    pub font_size: f32,
    pub critical_font_size: f32,
    /// Normal, player hurt, critical.
    pub colors: [Color; 3],
    pub z_index: i32,
}
impl Default for FeedbackSettings {
    fn default() -> Self {
        Self {
            max_active: 64,
            max_per_frame: 12,
            duration: 0.65,
            height: 48.0,
            rise_speed: 45.0,
            font: FontSource::default(),
            font_size: 16.0,
            critical_font_size: 22.0,
            colors: [
                Color::WHITE,
                Color::srgb(1.0, 0.2, 0.16),
                Color::srgb(1.0, 0.85, 0.1),
            ],
            z_index: 95,
        }
    }
}
impl FeedbackSettings {
    pub fn validate(&self) -> Result<(), ValidationError> {
        for (field, value) in [
            ("feedback.duration", self.duration),
            ("feedback.font_size", self.font_size),
            ("feedback.critical_font_size", self.critical_font_size),
        ] {
            validate_range(field, value, f32::MIN_POSITIVE..=f32::MAX)?;
        }
        validate_range("feedback.height", self.height, 0.0..=f32::MAX)?;
        validate_range("feedback.rise_speed", self.rise_speed, 0.0..=f32::MAX)?;
        if self.colors.iter().any(|color| {
            color
                .to_linear()
                .to_f32_array()
                .iter()
                .any(|v| !v.is_finite())
        }) {
            return Err(ValidationError::new(
                "feedback.colors",
                "channels must be finite",
            ));
        }
        Ok(())
    }
}
