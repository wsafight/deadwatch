//! Theme palette tokens, change-aware text updates, font injection, and responsive UI scaling.

use bevy::prelude::*;

/// Configurable UI font path applied to newly spawned [`TextFont`] components.
#[derive(Resource, Debug, Clone)]
pub struct UiFontPath(pub String);

/// Configurable reference resolution and clamp bounds for proportional [`UiScale`] updates.
#[derive(Resource, Debug, Clone, Copy)]
pub struct ResponsiveUiScale {
    pub reference_width: f32,
    pub reference_height: f32,
    pub min_scale: f32,
    pub max_scale: f32,
}

impl Default for ResponsiveUiScale {
    fn default() -> Self {
        Self {
            reference_width: 1280.0,
            reference_height: 760.0,
            min_scale: 0.65,
            max_scale: 1.15,
        }
    }
}

impl ResponsiveUiScale {
    pub fn compute(self, width: f32, height: f32) -> Option<f32> {
        if !width.is_finite()
            || !height.is_finite()
            || width <= 1.0
            || height <= 1.0
            || self.reference_width <= 0.0
            || self.reference_height <= 0.0
        {
            return None;
        }
        Some(
            (width / self.reference_width)
                .min(height / self.reference_height)
                .clamp(self.min_scale, self.max_scale),
        )
    }
}

/// Applies [`UiFontPath`] to newly spawned [`TextFont`] nodes.
pub fn apply_font(
    server: Res<AssetServer>,
    font_path: Option<Res<UiFontPath>>,
    mut fonts: Query<&mut TextFont, Added<TextFont>>,
) {
    let Some(path) = font_path else {
        return;
    };
    let font = server.load(path.0.clone());
    for mut text_font in &mut fonts {
        text_font.font = bevy::text::FontSource::Handle(font.clone());
    }
}

/// Updates [`Text`] only when its string actually changes, avoiding per-frame layout churn.
pub fn sync_text(text: &mut Mut<'_, Text>, value: impl AsRef<str>) {
    let next = value.as_ref();
    if text.as_ref().0 != next {
        text.0.clear();
        text.0.push_str(next);
    }
}

/// Scales the UI proportionally on smaller/narrower windows so panels and HUD never clip.
pub fn sync_responsive_ui_scale(
    config: Option<Res<ResponsiveUiScale>>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    mut ui_scale: ResMut<UiScale>,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    let settings = config.map_or_else(ResponsiveUiScale::default, |c| *c);
    let Some(target) = settings.compute(window.width(), window.height()) else {
        return;
    };
    if (ui_scale.0 - target).abs() > 0.01 {
        ui_scale.0 = target;
    }
}

pub fn radius() -> BorderRadius {
    BorderRadius::all(px(10))
}

pub fn radius_lg() -> BorderRadius {
    BorderRadius::all(px(16))
}

pub fn ink() -> Color {
    Color::srgb(0.96, 0.97, 0.95)
}

pub fn muted() -> Color {
    Color::srgb(0.66, 0.74, 0.72)
}

pub fn faint() -> Color {
    Color::srgb(0.46, 0.54, 0.53)
}

pub fn accent() -> Color {
    Color::srgb(0.34, 0.88, 0.68)
}

pub fn accent_strong() -> Color {
    Color::srgb(0.10, 0.58, 0.42)
}

pub fn accent_soft() -> Color {
    Color::srgb(0.08, 0.20, 0.17)
}

pub fn on_accent() -> Color {
    Color::srgb(0.03, 0.08, 0.07)
}

pub fn warm() -> Color {
    Color::srgb(1.0, 0.72, 0.42)
}

pub fn hp() -> Color {
    Color::srgb(0.93, 0.34, 0.36)
}

pub fn xp() -> Color {
    Color::srgb(0.42, 0.80, 0.98)
}

pub fn track() -> Color {
    Color::srgb(0.07, 0.10, 0.10)
}

pub fn surface() -> Color {
    Color::srgba(0.045, 0.062, 0.062, 0.94)
}

pub fn surface_raised() -> Color {
    Color::srgba(0.07, 0.095, 0.092, 0.98)
}

pub fn surface_hover() -> Color {
    Color::srgb(0.12, 0.19, 0.17)
}

pub fn border() -> Color {
    Color::srgba(0.78, 0.86, 0.82, 0.18)
}

pub fn border_active() -> Color {
    Color::srgb(0.48, 0.92, 0.74)
}

pub fn scrim(alpha: f32) -> Color {
    Color::srgba(0.015, 0.02, 0.02, alpha)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn responsive_scale_clamps_and_rejects_degenerate_windows() {
        let cfg = ResponsiveUiScale::default();
        assert_eq!(cfg.compute(0.0, 720.0), None);
        assert_eq!(cfg.compute(1280.0, 760.0), Some(1.0));
        assert_eq!(cfg.compute(640.0, 380.0), Some(0.65));
        assert_eq!(cfg.compute(2560.0, 1440.0), Some(1.15));
    }
}
