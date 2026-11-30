use bevy::prelude::*;

use super::i18n::{UiText, t};
use super::names;
use super::theme;
use crate::game::profile::Profile;
use crate::game::{Arsenal, PlayerBuild, WeaponBehavior, WeaponCatalog};

#[derive(Component)]
pub(super) struct WeaponLabel(usize);
#[derive(Component)]
pub(super) struct WeaponIcon(usize);
#[derive(Component)]
pub(super) struct WeaponCooldown(usize);
#[derive(Component)]
pub(super) struct WeaponSlot(usize);
#[derive(Component)]
pub(super) struct WeaponHud;

pub(super) fn setup_weapon_hud(
    mut commands: Commands,
    server: Res<AssetServer>,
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
                left: px(14),
                bottom: px(14),
                width: px(118),
                flex_direction: FlexDirection::Column,
                row_gap: px(6),
                ..default()
            },
            GlobalZIndex(100),
            WeaponHud,
        ))
        .with_children(|column| {
            for index in 0..catalog.slots {
                column
                    .spawn((
                        WeaponSlot(index),
                        Node {
                            width: px(118),
                            height: px(48),
                            padding: UiRect::all(px(6)),
                            flex_direction: FlexDirection::Row,
                            align_items: AlignItems::Center,
                            column_gap: px(8),
                            border: UiRect::all(px(1)),
                            border_radius: theme::radius(),
                            display: Display::None,
                            ..default()
                        },
                        BackgroundColor(theme::surface()),
                        BorderColor::all(Color::srgba(0.84, 0.66, 0.36, 0.38)),
                    ))
                    .with_children(|slot| {
                        slot.spawn((
                            Node {
                                width: px(34),
                                height: px(34),
                                flex_shrink: 0.0,
                                border: UiRect::all(px(1)),
                                border_radius: BorderRadius::all(px(4)),
                                overflow: Overflow::clip(),
                                ..default()
                            },
                            BorderColor::all(theme::border()),
                            BackgroundColor(Color::srgb(0.06, 0.06, 0.07)),
                        ))
                        .with_child((
                            WeaponIcon(index),
                            ImageNode::new(server.load("textures/icons/weapons/pistol.png")),
                            Node {
                                width: percent(100),
                                height: percent(100),
                                ..default()
                            },
                        ));
                        slot.spawn(Node {
                            flex_grow: 1.0,
                            height: percent(100),
                            flex_direction: FlexDirection::Column,
                            justify_content: JustifyContent::SpaceBetween,
                            ..default()
                        })
                        .with_children(|info| {
                            info.spawn((
                                Text::new(""),
                                TextFont {
                                    font_size: FontSize::Px(10.0),
                                    ..default()
                                },
                                TextColor(theme::ink()),
                                WeaponLabel(index),
                            ));
                            info.spawn((
                                Node {
                                    width: percent(100),
                                    height: px(3),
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
                    });
            }
        });
}

type WeaponSlotFilter = (Without<WeaponCooldown>, Without<WeaponHud>);

#[allow(clippy::too_many_arguments)]
pub(super) fn update_weapon_hud(
    time: Res<Time>,
    server: Res<AssetServer>,
    catalog: Res<WeaponCatalog>,
    arsenal: Res<Arsenal>,
    build: Res<PlayerBuild>,
    profile: Res<Profile>,
    mut elapsed: Local<f32>,
    mut last_icons: Local<[String; 6]>,
    mut slots: Query<(&WeaponSlot, &mut Node), WeaponSlotFilter>,
    mut icons: Query<(&WeaponIcon, &mut ImageNode)>,
    mut labels: Query<(&WeaponLabel, &mut Text, &mut TextColor)>,
    mut fills: Query<(&WeaponCooldown, &mut Node), Without<WeaponSlot>>,
) {
    *elapsed += time.delta_secs();
    if *elapsed < 0.1 {
        return;
    }
    *elapsed = 0.0;
    let language = profile.data().language;
    for (slot, mut node) in &mut slots {
        node.display = if arsenal.0.entries().get(slot.0).is_some() {
            Display::Flex
        } else {
            Display::None
        };
    }
    for (icon, mut image_node) in &mut icons {
        if let Some(slot) = arsenal.0.entries().get(icon.0)
            && let Some(cached) = last_icons.get_mut(icon.0)
            && cached.as_str() != slot.id()
        {
            *cached = slot.id().to_string();
            image_node.image = server.load(format!("textures/icons/weapons/{}.png", slot.id()));
        }
    }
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
                let Some((_, weapon)) = catalog.find(slot.id()) else {
                    return format!("{}\nLv{}", slot.id(), slot.level());
                };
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
                format!("{title}\nLv{}/{}", slot.level(), weapon.levels.len())
            },
        );
        if text.0 != value {
            text.0 = value;
        }
    }
    for (fill, mut node) in &mut fills {
        let fraction = arsenal.0.entries().get(fill.0).map_or(0.0, |slot| {
            let Some((_, weapon)) = catalog.find(slot.id()) else {
                return 0.0;
            };
            if matches!(weapon.behavior, WeaponBehavior::Orbital(_)) {
                return 1.0;
            }
            let level = crate::game::evolution::effective_level(weapon, slot.level(), &build);
            let interval = level.cooldown.max(f32::EPSILON);
            (1.0 - slot.cooldown() / interval).clamp(0.0, 1.0)
        });
        let width = percent(fraction * 100.0);
        if node.width != width {
            node.width = width;
        }
    }
}
