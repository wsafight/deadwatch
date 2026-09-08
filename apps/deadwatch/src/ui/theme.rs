use bevy::prelude::*;

pub(super) fn radius() -> BorderRadius {
    BorderRadius::all(px(10))
}

pub(super) fn radius_lg() -> BorderRadius {
    BorderRadius::all(px(16))
}

pub(super) fn apply_font(
    server: Res<AssetServer>,
    mut fonts: Query<&mut TextFont, Added<TextFont>>,
) {
    let font = server.load("fonts/NotoSansSC-Deadwatch.otf");
    for mut text_font in &mut fonts {
        text_font.font = bevy::text::FontSource::Handle(font.clone());
    }
}

pub(super) fn ink() -> Color {
    Color::srgb(0.96, 0.97, 0.95)
}

pub(super) fn muted() -> Color {
    Color::srgb(0.66, 0.74, 0.72)
}

pub(super) fn faint() -> Color {
    Color::srgb(0.46, 0.54, 0.53)
}

pub(super) fn accent() -> Color {
    Color::srgb(0.34, 0.88, 0.68)
}

pub(super) fn accent_strong() -> Color {
    Color::srgb(0.10, 0.58, 0.42)
}

pub(super) fn accent_soft() -> Color {
    Color::srgb(0.08, 0.20, 0.17)
}

pub(super) fn on_accent() -> Color {
    Color::srgb(0.03, 0.08, 0.07)
}

pub(super) fn warm() -> Color {
    Color::srgb(1.0, 0.72, 0.42)
}

pub(super) fn hp() -> Color {
    Color::srgb(0.93, 0.34, 0.36)
}

pub(super) fn xp() -> Color {
    Color::srgb(0.42, 0.80, 0.98)
}

pub(super) fn track() -> Color {
    Color::srgb(0.07, 0.10, 0.10)
}

pub(super) fn surface() -> Color {
    Color::srgba(0.045, 0.062, 0.062, 0.94)
}

pub(super) fn surface_raised() -> Color {
    Color::srgba(0.07, 0.095, 0.092, 0.98)
}

pub(super) fn surface_hover() -> Color {
    Color::srgb(0.12, 0.19, 0.17)
}

pub(super) fn border() -> Color {
    Color::srgba(0.78, 0.86, 0.82, 0.18)
}

pub(super) fn border_active() -> Color {
    Color::srgb(0.48, 0.92, 0.74)
}

pub(super) fn scrim(alpha: f32) -> Color {
    Color::srgba(0.015, 0.02, 0.02, alpha)
}
