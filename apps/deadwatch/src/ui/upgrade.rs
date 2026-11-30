use bevy::prelude::*;

use super::i18n::{UiText, t};
use super::theme;
use crate::app_state::GameState;
use crate::game::RunKit;
use crate::game::profile::Profile;
use crate::game::{Arsenal, PlayerBuild, UpgradeChoices, WeaponCatalog};
use survivors_gameplay::builds::{ChooseUpgrade, RerollUpgrade, SkipUpgrade};
mod text;

#[derive(Component)]
pub(super) struct UpgradeOverlay;

#[derive(Component)]
pub(super) struct UpgradeCard(usize);

#[derive(Component)]
pub(super) struct UpgradeCardIcon(usize);

#[derive(Component)]
pub(super) struct UpgradeCardTitle(usize);

#[derive(Component)]
pub(super) struct UpgradeCardEffect(usize);
#[derive(Component)]
pub(super) struct UpgradeHeading;
#[derive(Component)]
pub(crate) struct SkipButton;
#[derive(Component)]
pub(crate) struct RerollButton;
#[derive(Component)]
pub(crate) struct RerollLabel;
#[derive(Component)]
pub(crate) struct SkipLabel;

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
            BackgroundColor(theme::scrim(0.88)),
            GlobalZIndex(250),
            UpgradeOverlay,
        ))
        .with_children(|root| {
            root.spawn(Node {
                display: Display::Flex,
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: px(22),
                ..default()
            })
            .with_children(|content| {
                content.spawn((
                    Text::new("CHOOSE AN UPGRADE"),
                    TextFont {
                        font_size: FontSize::Px(26.0),
                        ..default()
                    },
                    TextColor(theme::ink()),
                    UpgradeHeading,
                ));
                content
                    .spawn(Node {
                        display: Display::Flex,
                        flex_direction: FlexDirection::Row,
                        column_gap: px(16),
                        ..default()
                    })
                    .with_children(spawn_upgrade_cards);
                content
                    .spawn(Node {
                        display: Display::Flex,
                        column_gap: px(12),
                        ..default()
                    })
                    .with_children(|row| {
                        row.spawn((
                            Button,
                            SkipButton,
                            Node {
                                min_width: px(112),
                                padding: UiRect::axes(px(20), px(12)),
                                border: UiRect::all(px(1)),
                                border_radius: theme::radius(),
                                flex_shrink: 0.0,
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                ..default()
                            },
                            BackgroundColor(theme::surface_raised()),
                            BorderColor::all(theme::border()),
                        ))
                        .with_child((
                            Text::new("SKIP"),
                            SkipLabel,
                            TextFont {
                                font_size: FontSize::Px(14.0),
                                ..default()
                            },
                            TextColor(theme::ink()),
                        ));
                        row.spawn((
                            Button,
                            RerollButton,
                            Node {
                                min_width: px(128),
                                padding: UiRect::axes(px(20), px(12)),
                                border: UiRect::all(px(1)),
                                border_radius: theme::radius(),
                                flex_shrink: 0.0,
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                ..default()
                            },
                            BackgroundColor(theme::surface_raised()),
                            BorderColor::all(theme::border()),
                        ))
                        .with_child((
                            Text::new("REROLL"),
                            TextFont {
                                font_size: FontSize::Px(14.0),
                                ..default()
                            },
                            TextColor(theme::ink()),
                            RerollLabel,
                        ));
                    });
            });
        });
}

fn spawn_upgrade_cards(cards: &mut ChildSpawnerCommands) {
    for index in 0..3 {
        cards
            .spawn((
                Button,
                Node {
                    width: px(264),
                    min_height: px(268),
                    padding: UiRect::all(px(18)),
                    display: Display::Flex,
                    flex_direction: FlexDirection::Column,
                    row_gap: px(10),
                    border: UiRect::all(px(1)),
                    border_radius: theme::radius_lg(),
                    ..default()
                },
                BackgroundColor(theme::surface_raised()),
                BorderColor::all(theme::border()),
                UpgradeCard(index),
            ))
            .with_children(|card| {
                card.spawn(Node {
                    width: percent(100),
                    height: px(15),
                    align_items: AlignItems::Center,
                    column_gap: px(8),
                    ..default()
                })
                .with_children(|header| {
                    header.spawn((
                        Text::new(format!("0{}", index + 1)),
                        TextFont {
                            font_size: FontSize::Px(11.0),
                            ..default()
                        },
                        TextColor(theme::warm()),
                    ));
                    header.spawn((
                        Node {
                            width: px(30),
                            height: px(2),
                            ..default()
                        },
                        BackgroundColor(theme::warm()),
                    ));
                });
                card.spawn((
                    Node {
                        width: px(48),
                        height: px(48),
                        display: Display::None,
                        border: UiRect::all(px(1)),
                        border_radius: theme::radius(),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    BackgroundColor(theme::surface()),
                    BorderColor::all(theme::gold_bright().with_alpha(0.45)),
                    ImageNode::default(),
                    UpgradeCardIcon(index),
                ));
                card.spawn((
                    Node {
                        width: percent(100),
                        min_height: px(28),
                        ..default()
                    },
                    Text::new("POWER"),
                    TextFont {
                        font_size: FontSize::Px(19.0),
                        ..default()
                    },
                    TextColor(theme::ink()),
                    UpgradeCardTitle(index),
                ));
                card.spawn((
                    Node {
                        width: percent(100),
                        ..default()
                    },
                    Text::new("+6 projectile damage"),
                    TextFont {
                        font_size: FontSize::Px(14.0),
                        ..default()
                    },
                    TextColor(theme::muted()),
                    UpgradeCardEffect(index),
                ));
            });
    }
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(super) fn update_upgrade_ui(
    state: Res<State<GameState>>,
    server: Res<AssetServer>,
    choices: Res<UpgradeChoices>,
    catalog: Res<WeaponCatalog>,
    arsenal: Res<Arsenal>,
    build: Res<PlayerBuild>,
    kit: Res<RunKit>,
    framework: Res<crate::game::framework::FrameworkConfig>,
    profile: Res<Profile>,
    mut overlays: Query<
        &mut Node,
        (
            With<UpgradeOverlay>,
            Without<UpgradeCard>,
            Without<UpgradeCardIcon>,
        ),
    >,
    mut cards: Query<(&UpgradeCard, &mut Node), (Without<UpgradeOverlay>, Without<UpgradeCardIcon>)>,
    mut icons: Query<
        (&UpgradeCardIcon, &mut Node, &mut ImageNode),
        (Without<UpgradeOverlay>, Without<UpgradeCard>),
    >,
    mut texts: Query<(
        &mut Text,
        Option<&UpgradeCardTitle>,
        Option<&UpgradeCardEffect>,
        Option<&UpgradeHeading>,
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
    for (icon, mut node, mut image) in &mut icons {
        let weapon_icon = choices.options().get(icon.0).and_then(|choice| match choice {
            crate::game::UpgradeKind::Weapon(id) => match id.as_str() {
                "pistol" => Some("textures/icons/weapons/pistol.png"),
                "blades" => Some("textures/icons/weapons/blades.png"),
                "scattergun" => Some("textures/icons/weapons/scattergun.png"),
                "nova" => Some("textures/icons/weapons/nova.png"),
                "sword" => Some("textures/icons/weapons/sword.png"),
                "axe" => Some("textures/icons/weapons/axe.png"),
                _ => None,
            },
            _ => None,
        });
        if let Some(path) = weapon_icon {
            node.display = Display::Flex;
            image.image = server.load(path);
        } else {
            node.display = Display::None;
        }
    }
    let language = profile.data().language;
    for (mut text, title, effect, heading) in &mut texts {
        if let Some(title) = title {
            let value = choices
                .options()
                .get(title.0)
                .map_or_else(String::new, |choice| {
                    text::title(choice, &build, &catalog, language)
                });
            if text.0 != value {
                text.0 = value;
            }
        } else if let Some(effect) = effect {
            let value = choices
                .options()
                .get(effect.0)
                .map_or_else(String::new, |choice| {
                    text::effect(choice, &build, &catalog, &arsenal, &framework, language)
                });
            if text.0 != value {
                text.0 = value;
            }
        } else if heading.is_some() {
            let complete = kit
                .loadout
                .as_ref()
                .and_then(|id| framework.metagame.loadout(id.as_str()))
                .is_some_and(|loadout| loadout.kit_complete(|id| build.rank(id)));
            let _ = UiText::ChooseUpgrade;
            let next = t(
                language,
                if complete {
                    UiText::SkillsAndPassives
                } else {
                    UiText::CharacterKit
                },
            );
            theme::sync_text(&mut text, next);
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
    mut cards: Query<(
        Ref<Interaction>,
        &UpgradeCard,
        &mut BackgroundColor,
        &mut BorderColor,
    )>,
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

    for (interaction, card, mut color, mut border) in &mut cards {
        match *interaction {
            Interaction::Pressed => {
                *color = BackgroundColor(theme::accent_soft());
                *border = BorderColor::all(theme::accent());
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
                *color = BackgroundColor(theme::surface_hover());
                *border = BorderColor::all(theme::border_active());
            }
            Interaction::None => {
                *color = BackgroundColor(if !pads.is_empty() && *selected == card.0 {
                    theme::accent_soft()
                } else {
                    theme::surface_raised()
                });
                *border = BorderColor::all(if !pads.is_empty() && *selected == card.0 {
                    theme::border_active()
                } else {
                    theme::border()
                });
            }
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn handle_skip_reroll(
    state: Res<State<GameState>>,
    choices: Res<UpgradeChoices>,
    kit: Res<RunKit>,
    profile: Res<Profile>,
    build: Res<PlayerBuild>,
    stats: Res<crate::game::RunStats>,
    skips: Query<Ref<Interaction>, With<SkipButton>>,
    mut rerolls: Query<
        (Ref<Interaction>, &mut BackgroundColor),
        (With<RerollButton>, Without<SkipButton>),
    >,
    mut labels: Query<&mut Text, With<RerollLabel>>,
    mut skip_labels: Query<&mut Text, (With<SkipLabel>, Without<RerollLabel>)>,
    mut skip: MessageWriter<SkipUpgrade>,
    mut reroll: MessageWriter<RerollUpgrade>,
) {
    if *state.get() != GameState::LevelUp {
        return;
    }
    let language = profile.data().language;
    for mut text in &mut labels {
        let next = format!(
            "{} ({})",
            t(language, UiText::Reroll),
            kit.remaining_rerolls
        );
        theme::sync_text(&mut text, next);
    }
    for mut text in &mut skip_labels {
        let (gold, xp) = crate::game::skip_rewards(&build, &stats);
        let next = format!("{}  +{gold}G +{xp}XP", t(language, UiText::Skip));
        theme::sync_text(&mut text, next);
    }
    for interaction in &skips {
        if interaction.is_changed() && *interaction == Interaction::Pressed {
            skip.write(SkipUpgrade {
                revision: choices.revision(),
            });
        }
    }
    for (interaction, _) in &mut rerolls {
        if interaction.is_changed()
            && *interaction == Interaction::Pressed
            && kit.remaining_rerolls > 0
        {
            reroll.write(RerollUpgrade {
                revision: choices.revision(),
            });
        }
    }
}
