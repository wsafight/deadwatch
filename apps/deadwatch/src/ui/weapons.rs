use bevy::prelude::*;

use super::i18n::{UiText, t};
use super::names;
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
                left: px(20),
                right: px(20),
                bottom: px(20),
                height: px(74),
                column_gap: px(10),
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
                        padding: UiRect::all(px(10)),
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
                            height: px(5),
                            border_radius: BorderRadius::MAX,
                            ..default()
                        },
                        BackgroundColor(theme::track()),
                    ))
                    .with_child((
                        Node {
                            width: percent(0),
                            height: percent(100),
                            border_radius: BorderRadius::MAX,
                            ..default()
                        },
                        BackgroundColor(theme::accent()),
                        WeaponCooldown(index),
                    ));
                });
            }
        });
}

#[allow(clippy::too_many_arguments)]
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
            theme::accent()
        } else {
            theme::faint()
        };
        let value = equipped.map_or_else(
            || t(language, UiText::Empty).into(),
            |slot| {
                let (_, weapon) = catalog.find(slot.id()).expect("equipped weapon");
                let title = crate::game::evolution::evolved(weapon, slot.level(), &build)
                    .map_or_else(
                        || names::item_name(language, weapon.id.as_str(), &weapon.name),
                        |evolution| {
                            names::item_name(
                                language,
                                &evolution.name.to_ascii_lowercase().replace(' ', "_"),
                                &evolution.name,
                            )
                        },
                    );
                format!(
                    "{}\n{} {} / {}",
                    title,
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
