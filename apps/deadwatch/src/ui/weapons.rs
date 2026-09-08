use bevy::prelude::*;

use super::i18n::{UiText, t};
use super::theme;
use crate::game::profile::Profile;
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
                        border: UiRect::all(px(1)),
                        border_radius: theme::radius(),
                        ..default()
                    },
                    BackgroundColor(theme::surface()),
                    BorderColor::all(theme::border()),
                ))
                .with_children(|slot| {
                    slot.spawn((
                        Text::new("EMPTY"),
                        TextFont {
                            font_size: FontSize::Px(13.0),
                            ..default()
                        },
                        TextColor(theme::ink()),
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
    profile: Res<Profile>,
    mut elapsed: Local<f32>,
    mut labels: Query<(&WeaponLabel, &mut Text, &mut TextColor)>,
    mut fills: Query<(&WeaponCooldown, &mut Node)>,
) {
    *elapsed += time.delta_secs();
    if *elapsed < 0.1 {
        return;
    }
    *elapsed = 0.0;
    let language = profile.data().language;
    for (label, mut text, mut color) in &mut labels {
        let equipped = arsenal.0.entries().get(label.0);
        color.0 = if equipped.is_some() {
            Color::srgb(0.72, 0.92, 0.82)
        } else {
            theme::faint()
        };
        let value = equipped.map_or_else(
            || t(language, UiText::Empty).into(),
            |slot| {
                let (_, weapon) = catalog.find(slot.id()).expect("equipped weapon");
                format!(
                    "{}\n{} {} / {}",
                    crate::game::evolution::evolved(weapon, slot.level(), &build)
                        .map_or(weapon.name.as_str(), |e| e.name.as_str()),
                    t(language, UiText::Level),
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
