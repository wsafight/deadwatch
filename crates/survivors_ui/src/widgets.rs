//! Reusable interactive UI styling helpers, progress bar utilities, and circular focus navigation.

use crate::theme;
use bevy::prelude::*;

/// Styles a selectable button/card with consistent pressed, active, hovered, and idle states.
pub fn style_selectable_card(
    bg: &mut BackgroundColor,
    border: &mut BorderColor,
    interaction: Interaction,
    active: bool,
    highlight_border: Color,
) {
    *bg = BackgroundColor(if interaction == Interaction::Pressed {
        theme::accent_strong()
    } else if active {
        theme::accent_soft()
    } else if interaction == Interaction::Hovered {
        theme::surface_hover()
    } else {
        theme::surface()
    });
    *border = BorderColor::all(if active || interaction == Interaction::Hovered {
        highlight_border
    } else {
        theme::border()
    });
}

/// Styles a primary crimson/amber call-to-action button (e.g., Start Run / Deploy).
pub fn style_primary_cta(
    bg: &mut BackgroundColor,
    border: &mut BorderColor,
    interaction: Interaction,
) {
    *bg = BackgroundColor(match interaction {
        Interaction::Pressed => Color::srgb(0.76, 0.20, 0.16),
        Interaction::Hovered => Color::srgb(0.62, 0.17, 0.14),
        Interaction::None => Color::srgb(0.48, 0.13, 0.11),
    });
    *border = BorderColor::all(Color::srgba(1.0, 0.78, 0.42, 0.90));
}

/// Sets a horizontal progress bar node's width to `ratio` clamped in `0.0..=1.0`.
pub fn set_bar_ratio(node: &mut Node, ratio: f32) {
    let clamped = if ratio.is_finite() {
        ratio.clamp(0.0, 1.0)
    } else {
        0.0
    };
    node.width = percent(clamped * 100.0);
}

/// Circularly advances a keyboard/gamepad focus index across `len` items.
pub fn step_focus(current: usize, len: usize, next: bool, prev: bool) -> usize {
    if len == 0 {
        return 0;
    }
    let idx = current % len;
    if next {
        (idx + 1) % len
    } else if prev {
        (idx + len - 1) % len
    } else {
        idx
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_focus_wraps_cleanly_in_both_directions() {
        assert_eq!(step_focus(0, 0, true, false), 0);
        assert_eq!(step_focus(0, 4, false, true), 3);
        assert_eq!(step_focus(3, 4, true, false), 0);
        assert_eq!(step_focus(1, 4, true, false), 2);
    }
}
