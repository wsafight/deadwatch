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
pub(super) struct WeaponSlot(usize);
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
                left: px(14),
                bottom: px(14),
                width: px(54),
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
                            width: px(54),
                            height: px(48),
                            padding: UiRect::all(px(6)),
                            flex_direction: FlexDirection::Column,
                            justify_content: JustifyContent::SpaceBetween,
                            border: UiRect::all(px(1)),
                            border_radius: theme::radius(),
                            display: Display::None,
                            ..default()
                        },
                        BackgroundColor(theme::surface()),
                        BorderColor::all(theme::border()),
                    ))
                    .with_children(|slot| {
                        slot.spawn((
                            Text::new(""),
                            TextFont {
                                font_size: FontSize::Px(10.0),
                                ..default()
                            },
                            TextColor(theme::ink()),
                            WeaponLabel(index),
                        ));
                        slot.spawn((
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
            }
        });
}

type WeaponSlotFilter = (Without<WeaponCooldown>, Without<WeaponHud>);

#[allow(clippy::too_many_arguments)]
pub(super) fn update_weapon_hud(
    time: Res<Time>,
    catalog: Res<WeaponCatalog>,
    arsenal: Res<Arsenal>,
    build: Res<PlayerBuild>,
    profile: Res<Profile>,
    mut elapsed: Local<f32>,
    mut slots: Query<(&WeaponSlot, &mut Node), WeaponSlotFilter>,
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
