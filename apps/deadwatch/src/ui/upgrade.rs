use bevy::prelude::*;

use crate::app_state::GameState;
use crate::game::{Arsenal, PlayerBuild, UpgradeChoices, WeaponCatalog};
use survivors_gameplay::builds::ChooseUpgrade;
mod text;

#[derive(Component)]
pub(super) struct UpgradeOverlay;

#[derive(Component)]
pub(super) struct UpgradeCard(usize);

#[derive(Component)]
pub(super) struct UpgradeCardTitle(usize);

#[derive(Component)]
pub(super) struct UpgradeCardEffect(usize);

pub(super) fn setup_upgrade_ui(mut commands: Commands) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                display: Display::None,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.015, 0.018, 0.02, 0.82)),
            GlobalZIndex(250),
            UpgradeOverlay,
        ))
        .with_children(|root| {
            root.spawn(Node {
                display: Display::Flex,
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: px(24),
                ..default()
            })
            .with_children(|content| {
                content.spawn((
                    Text::new("CHOOSE AN UPGRADE"),
                    TextFont {
                        font_size: FontSize::Px(30.0),
                        ..default()
                    },
                    TextColor(Color::srgb(0.94, 0.96, 0.95)),
                ));
                content
                    .spawn(Node {
                        display: Display::Flex,
                        flex_direction: FlexDirection::Row,
                        column_gap: px(16),
                        ..default()
                    })
                    .with_children(spawn_upgrade_cards);
            });
        });
}

fn spawn_upgrade_cards(cards: &mut ChildSpawnerCommands) {
    for index in 0..3 {
        cards
            .spawn((
                Button,
                Node {
                    width: px(210),
                    height: px(174),
                    padding: UiRect::all(px(18)),
                    display: Display::Flex,
                    flex_direction: FlexDirection::Column,
                    justify_content: JustifyContent::SpaceBetween,
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(6)),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.07, 0.085, 0.088)),
                BorderColor::all(Color::srgba(0.70, 0.80, 0.78, 0.28)),
                UpgradeCard(index),
            ))
            .with_children(|card| {
                card.spawn((
                    Text::new("POWER"),
                    TextFont {
                        font_size: FontSize::Px(18.0),
                        ..default()
                    },
                    TextColor(Color::srgb(0.23, 0.94, 0.70)),
                    UpgradeCardTitle(index),
                ));
                card.spawn((
                    Text::new("+6 projectile damage"),
                    TextFont {
                        font_size: FontSize::Px(14.0),
                        ..default()
                    },
                    TextColor(Color::srgb(0.70, 0.76, 0.75)),
                    UpgradeCardEffect(index),
                ));
            });
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn update_upgrade_ui(
    state: Res<State<GameState>>,
    choices: Res<UpgradeChoices>,
    catalog: Res<WeaponCatalog>,
    arsenal: Res<Arsenal>,
    build: Res<PlayerBuild>,
    mut overlays: Query<&mut Node, (With<UpgradeOverlay>, Without<UpgradeCard>)>,
    mut cards: Query<(&UpgradeCard, &mut Node), Without<UpgradeOverlay>>,
    mut texts: Query<(
        &mut Text,
        Option<&UpgradeCardTitle>,
        Option<&UpgradeCardEffect>,
    )>,
) {
    for mut node in &mut overlays {
        node.display = if *state.get() == GameState::LevelUp {
            Display::Flex
        } else {
            Display::None
        };
    }

    for (card, mut node) in &mut cards {
        node.display = if card.0 < choices.options().len() {
            Display::Flex
        } else {
            Display::None
        };
    }
    if *state.get() != GameState::LevelUp {
        return;
    }
    for (mut text, title, effect) in &mut texts {
        if let Some(title) = title {
            let value = choices
                .options()
                .get(title.0)
                .map_or_else(String::new, |choice| text::title(choice, &build, &catalog));
            if text.0 != value {
                text.0 = value;
            }
        } else if let Some(effect) = effect {
            let value = choices
                .options()
                .get(effect.0)
                .map_or_else(String::new, |choice| {
                    text::effect(choice, &build, &catalog, &arsenal)
                });
            if text.0 != value {
                text.0 = value;
            }
        }
    }
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(super) fn handle_upgrade_choice(
    pads: Query<&Gamepad>,
    mut selected: Local<usize>,
    replay: Res<crate::game::replay::ReplaySession>,
    keys: Res<ButtonInput<KeyCode>>,
    state: Res<State<GameState>>,
    choices: Res<UpgradeChoices>,
    mut requests: MessageWriter<ChooseUpgrade>,
    mut cards: Query<(Ref<Interaction>, &UpgradeCard, &mut BackgroundColor)>,
) {
    if *state.get() != GameState::LevelUp || replay.replay.is_some() || choices.options().is_empty()
    {
        return;
    }
    if state.is_changed() || choices.is_changed() {
        *selected = 0;
    }
    if let Some(pad) = pads.iter().next() {
        if pad.just_pressed(GamepadButton::DPadLeft) {
            *selected = (*selected + choices.options().len() - 1) % choices.options().len();
        }
        if pad.just_pressed(GamepadButton::DPadRight) {
            *selected = (*selected + 1) % choices.options().len();
        }
        if pad.just_pressed(GamepadButton::South) {
            requests.write(ChooseUpgrade {
                revision: choices.revision(),
                choice: choices.options()[*selected].clone(),
            });
        }
    }

    let keyboard_choice = if keys.just_pressed(KeyCode::Digit1) {
        Some(0)
    } else if keys.just_pressed(KeyCode::Digit2) {
        Some(1)
    } else if keys.just_pressed(KeyCode::Digit3) {
        Some(2)
    } else {
        None
    };
    if let Some(choice) = keyboard_choice.and_then(|index| choices.options().get(index)) {
        requests.write(ChooseUpgrade {
            revision: choices.revision(),
            choice: choice.clone(),
        });
    }

    for (interaction, card, mut color) in &mut cards {
        match *interaction {
            Interaction::Pressed => {
                *color = BackgroundColor(Color::srgb(0.09, 0.34, 0.27));
                if interaction.is_changed()
                    && let Some(choice) = choices.options().get(card.0)
                {
                    requests.write(ChooseUpgrade {
                        revision: choices.revision(),
                        choice: choice.clone(),
                    });
                }
            }
            Interaction::Hovered => {
                *color = BackgroundColor(Color::srgb(0.10, 0.16, 0.15));
            }
            Interaction::None => {
                *color = BackgroundColor(if !pads.is_empty() && *selected == card.0 {
                    Color::srgb(0.10, 0.22, 0.18)
                } else {
                    Color::srgb(0.07, 0.085, 0.088)
                });
            }
        }
    }
}
