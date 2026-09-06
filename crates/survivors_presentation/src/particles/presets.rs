use super::BurstStyle;
use bevy::prelude::*;

pub fn muzzle() -> BurstStyle {
    BurstStyle {
        count: 6,
        lifetime: Vec2::new(0.08, 0.18),
        speed: Vec2::new(90.0, 190.0),
        lift: Vec2::new(-8.0, 20.0),
        spread: 0.65,
        stretch: 2.8,
        size: Vec2::new(4.0, 7.0),
        ..default()
    }
}
pub fn impact(critical: bool) -> BurstStyle {
    BurstStyle {
        count: if critical { 16 } else { 7 },
        stretch: 2.0,
        size: if critical {
            Vec2::new(6.0, 10.0)
        } else {
            Vec2::new(3.0, 6.0)
        },
        ..default()
    }
}
pub fn hurt() -> BurstStyle {
    BurstStyle {
        count: 12,
        color: Color::srgb(1.0, 0.24, 0.18),
        end_color: Color::srgba(0.8, 0.04, 0.02, 0.0),
        ..default()
    }
}
pub fn defeat(importance: u8) -> BurstStyle {
    BurstStyle {
        count: 16 + u16::from(importance.min(2)) * 16,
        lifetime: Vec2::new(0.35, 0.75),
        speed: Vec2::new(35.0, 115.0),
        lift: Vec2::new(35.0, 110.0),
        size: Vec2::new(5.0, 10.0),
        gravity: 200.0,
        color: Color::srgb(1.0, 0.5, 0.3),
        end_color: Color::srgba(0.6, 0.12, 0.06, 0.0),
        ..default()
    }
}
pub fn pickup() -> BurstStyle {
    BurstStyle {
        count: 8,
        lifetime: Vec2::new(0.2, 0.5),
        speed: Vec2::new(8.0, 30.0),
        lift: Vec2::new(45.0, 90.0),
        gravity: 0.0,
        color: Color::srgb(0.15, 0.8, 1.0),
        end_color: Color::srgba(0.2, 0.45, 1.0, 0.0),
        ..default()
    }
}
pub fn healing() -> BurstStyle {
    BurstStyle {
        count: 12,
        radius: 14.0,
        color: Color::srgb(0.2, 1.0, 0.45),
        end_color: Color::srgba(0.1, 0.8, 0.3, 0.0),
        ..pickup()
    }
}
pub fn level_up() -> BurstStyle {
    BurstStyle {
        count: 48,
        radius: 22.0,
        lifetime: Vec2::new(0.45, 0.95),
        lift: Vec2::new(80.0, 150.0),
        speed: Vec2::new(30.0, 100.0),
        gravity: 30.0,
        size: Vec2::new(6.0, 12.0),
        color: Color::srgb(1.0, 0.92, 0.4),
        end_color: Color::srgba(0.4, 0.85, 1.0, 0.0),
        ..default()
    }
}
pub fn pulse(radius: f32) -> BurstStyle {
    BurstStyle {
        count: 40,
        radius,
        lifetime: Vec2::new(0.2, 0.4),
        speed: Vec2::new(25.0, 55.0),
        lift: Vec2::new(0.0, 15.0),
        gravity: 0.0,
        color: Color::srgb(0.35, 0.9, 1.0),
        end_color: Color::srgba(0.1, 0.5, 1.0, 0.0),
        ..default()
    }
}
