pub use survivors_ui::theme::*;

use bevy::{color::Alpha, prelude::Color};

// Deadwatch-specific palette roles. The gothic-gold frame family and danger-red
// family appear across the camp hall, HUD, menus, and combat overlays; keep the
// base hues here so palette tweaks happen in one place. Alpha stays per-site.

/// Base ornate gold; the alpha variants below derive from it.
pub fn gold() -> Color {
    Color::srgb(0.86, 0.66, 0.34)
}

/// Ornate gold border for panel frames, buttons, and accents, with per-site alpha.
pub fn gold_border(alpha: f32) -> Color {
    gold().with_alpha(alpha)
}

/// Brighter warm gold used sparingly for fills and highlighted borders.
pub fn gold_bright() -> Color {
    Color::srgb(1.0, 0.78, 0.42)
}

/// Parchment-toned gold for headings and emphasized labels.
pub fn gold_text() -> Color {
    Color::srgb(0.96, 0.86, 0.68)
}

/// Danger/boss crimson.
pub fn danger() -> Color {
    Color::srgb(0.92, 0.28, 0.24)
}

/// Crimson border with per-site alpha.
pub fn danger_border(alpha: f32) -> Color {
    danger().with_alpha(alpha)
}

/// Deep desaturated crimson for filled danger surfaces (boss HP bar).
pub fn danger_fill() -> Color {
    Color::srgb(0.88, 0.16, 0.18)
}

/// Overdrive-charged warning orange.
pub fn overdrive_ready() -> Color {
    Color::srgb(1.0, 0.42, 0.14)
}

/// Dark panel base shared by menus and hall surfaces.
pub fn panel_dark() -> Color {
    Color::srgb(0.06, 0.06, 0.07)
}

/// Slightly raised card surface inside hall panels, translucent over the scene.
pub fn panel_card(alpha: f32) -> Color {
    Color::srgba(0.07, 0.065, 0.075, alpha)
}

/// Bright gold reserved for combo counters and streak callouts.
pub fn combo_gold() -> Color {
    Color::srgb(1.0, 0.84, 0.36)
}

/// Per-hero accent color keyed by loadout id; unknown ids fall back to the
/// survivor blue. Single source of truth for hero colors across HUD and VFX.
pub fn hero_color(loadout: &str) -> Color {
    match loadout {
        "runner" => Color::srgb(0.32, 0.90, 1.0),
        "medic" => Color::srgb(0.32, 0.98, 0.58),
        "breaker" => Color::srgb(1.0, 0.48, 0.16),
        "warden" => Color::srgb(1.0, 0.78, 0.28),
        "ghost" => Color::srgb(0.78, 0.40, 1.0),
        "necromancer" => Color::srgb(0.24, 1.0, 0.78),
        "artificer" => Color::srgb(1.0, 0.74, 0.24),
        _ => Color::srgb(0.42, 0.88, 1.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gold_alpha_helpers_preserve_the_base_hue() {
        let base = gold().to_srgba();
        let border = gold_border(0.42).to_srgba();
        assert_eq!(border.red, base.red);
        assert_eq!(border.green, base.green);
        assert_eq!(border.blue, base.blue);
        assert!((border.alpha - 0.42).abs() < 1e-4);
    }

    #[test]
    fn hero_colors_cover_every_roster_id_with_a_fallback() {
        for id in [
            "survivor",
            "runner",
            "medic",
            "breaker",
            "warden",
            "ghost",
            "necromancer",
            "artificer",
        ] {
            let color = hero_color(id).to_srgba();
            assert!(color.red >= 0.0 && color.alpha == 1.0);
        }
        assert_eq!(hero_color("unknown"), hero_color("survivor"));
    }
}
