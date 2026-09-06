use bevy::prelude::*;

use crate::game::{Arsenal, PlayerBuild, WeaponBehavior, WeaponCatalog};

#[derive(Component)]
pub(super) struct WeaponLabel(usize);
#[derive(Component)]
pub(super) struct WeaponCooldown(usize);
#[derive(Component)]
pub(super) struct WeaponHud;

pub(super) fn setup_weapon_hud(
    mut commands: Commands,
    catalog: Res<WeaponCatalog>,
    roots: Query<Entity, With<WeaponHud>>,
    mut capacity: Local<Option<usize>>,
) {
    if *capacity == Some(catalog.slots) {
        return;
    }
    *capacity = Some(catalog.slots);
    for entity in &roots {
        commands.entity(entity).despawn();
    }
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(18),
                right: px(18),
                bottom: px(18),
                height: px(66),
                column_gap: px(8),
                ..default()
            },
            GlobalZIndex(100),
            WeaponHud,
        ))
        .with_children(|row| {
            for index in 0..catalog.slots {
                row.spawn((
                    Node {
                        flex_grow: 1.0,
                        flex_basis: px(0),
                        min_width: px(0),
                        padding: UiRect::all(px(8)),
                        flex_direction: FlexDirection::Column,
                        justify_content: JustifyContent::SpaceBetween,
                        border_radius: BorderRadius::all(px(4)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.025, 0.03, 0.033, 0.88)),
                ))
                .with_children(|slot| {
                    slot.spawn((
                        Text::new("EMPTY"),
                        TextFont {
                            font_size: FontSize::Px(13.0),
                            ..default()
                        },
                        TextColor(Color::srgb(0.8, 0.87, 0.84)),
                        WeaponLabel(index),
                    ));
                    slot.spawn((
                        Node {
                            width: percent(100),
                            height: px(4),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.15, 0.18, 0.17)),
                    ))
                    .with_child((
                        Node {
                            width: percent(0),
                            height: percent(100),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.24, 0.8, 0.6)),
                        WeaponCooldown(index),
                    ));
                });
            }
        });
}

pub(super) fn update_weapon_hud(
    time: Res<Time>,
    catalog: Res<WeaponCatalog>,
    arsenal: Res<Arsenal>,
    build: Res<PlayerBuild>,
    mut elapsed: Local<f32>,
    mut labels: Query<(&WeaponLabel, &mut Text)>,
    mut fills: Query<(&WeaponCooldown, &mut Node)>,
) {
    *elapsed += time.delta_secs();
    if *elapsed < 0.1 {
        return;
    }
    *elapsed = 0.0;
    for (label, mut text) in &mut labels {
        let value = arsenal.0.entries().get(label.0).map_or_else(
            || "EMPTY".into(),
            |slot| {
                let (_, weapon) = catalog.find(slot.id()).expect("equipped weapon");
                format!(
                    "{}\nLV {} / {}",
                    crate::game::evolution::evolved(weapon, slot.level(), &build)
                        .map_or(weapon.name.as_str(), |e| e.name.as_str()),
                    slot.level(),
                    weapon.levels.len()
                )
            },
        );
        if text.0 != value {
            text.0 = value;
        }
    }
    for (fill, mut node) in &mut fills {
        let fraction = arsenal.0.entries().get(fill.0).map_or(0.0, |slot| {
            let (_, weapon) = catalog.find(slot.id()).expect("equipped weapon");
            if matches!(weapon.behavior, WeaponBehavior::Orbital(_)) {
                return 1.0;
            }
            let level = crate::game::evolution::effective_level(weapon, slot.level(), &build);
            let interval = level.cooldown;
            (1.0 - slot.cooldown() / interval).clamp(0.0, 1.0)
        });
        let width = percent(fraction * 100.0);
        if node.width != width {
            node.width = width;
        }
    }
}
