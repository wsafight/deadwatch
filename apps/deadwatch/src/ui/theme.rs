use bevy::prelude::*;

pub(super) fn radius() -> BorderRadius {
    BorderRadius::all(px(5))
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
    Color::srgb(0.94, 0.96, 0.95)
}

pub(super) fn muted() -> Color {
    Color::srgb(0.60, 0.68, 0.68)
}

pub(super) fn faint() -> Color {
    Color::srgb(0.43, 0.50, 0.50)
}

pub(super) fn accent() -> Color {
    Color::srgb(0.23, 0.82, 0.60)
}

pub(super) fn accent_strong() -> Color {
    Color::srgb(0.12, 0.63, 0.44)
}

pub(super) fn accent_soft() -> Color {
    Color::srgb(0.10, 0.23, 0.19)
}

pub(super) fn warm() -> Color {
    Color::srgb(1.0, 0.65, 0.35)
}

pub(super) fn surface() -> Color {
    Color::srgba(0.035, 0.047, 0.048, 0.94)
}

pub(super) fn surface_raised() -> Color {
    Color::srgba(0.065, 0.082, 0.080, 0.98)
}

pub(super) fn surface_hover() -> Color {
    Color::srgb(0.10, 0.16, 0.15)
}

pub(super) fn border() -> Color {
    Color::srgba(0.68, 0.76, 0.74, 0.24)
}

pub(super) fn border_active() -> Color {
    Color::srgb(0.45, 0.86, 0.70)
}

pub(super) fn scrim(alpha: f32) -> Color {
    Color::srgba(0.012, 0.016, 0.017, alpha)
}
