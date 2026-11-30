use super::names::{attr_name, item_description, item_name, tag_name};
use super::theme;
use crate::app_state::GameState;
use crate::game::chests::{ChestState, ChooseChest};
use crate::game::framework::FrameworkConfig;
use crate::game::profile::{Language, Profile};
use bevy::prelude::*;
use survivors_gameplay::metagame::ItemInventory;

#[derive(Component)]
pub(crate) struct ChestOverlay;
#[derive(Component)]
pub(crate) struct ChestCard(usize);
#[derive(Component)]
pub(crate) struct ChestTitle(usize);
#[derive(Component)]
pub(crate) struct ChestEffect(usize);
#[derive(Component)]
pub(crate) struct ChestSell(usize);
#[derive(Component)]
pub(crate) struct ChestSellLabel;
#[derive(Component)]
pub(crate) struct ChestReplaceHint;
#[derive(Component)]
pub(crate) struct ChestReplace(String);

pub(super) fn setup(mut commands: Commands) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                display: Display::None,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                flex_direction: FlexDirection::Column,
                row_gap: px(16),
                ..default()
            },
            BackgroundColor(theme::scrim(0.88)),
            GlobalZIndex(260),
            ChestOverlay,
        ))
        .with_children(|root| {
            root.spawn(Node {
                column_gap: px(16),
                ..default()
            })
            .with_children(|row| {
                for index in 0..4 {
                    row.spawn((
                        Button,
                        ChestCard(index),
                        Node {
                            width: px(236),
                            min_height: px(216),
                            padding: UiRect::all(px(16)),
                            border: UiRect::all(px(1)),
                            border_radius: theme::radius_lg(),
                            display: Display::None,
                            flex_direction: FlexDirection::Column,
                            row_gap: px(8),
                            ..default()
                        },
                        BackgroundColor(theme::surface_raised()),
                        BorderColor::all(theme::border()),
                    ))
                    .with_children(|card| {
                        card.spawn((
                            ChestTitle(index),
                            Text::new(""),
                            TextFont {
                                font_size: FontSize::Px(16.0),
                                ..default()
                            },
                            TextColor(theme::ink()),
                        ));
                        card.spawn((
                            ChestEffect(index),
                            Text::new(""),
                            TextFont {
                                font_size: FontSize::Px(13.0),
                                ..default()
                            },
                            TextColor(theme::muted()),
                        ));
                        card.spawn((
                            Button,
                            ChestSell(index),
                            Node {
                                padding: UiRect::axes(px(10), px(6)),
                                border: UiRect::all(px(1)),
                                border_radius: theme::radius(),
                                ..default()
                            },
                            BackgroundColor(theme::surface()),
                            BorderColor::all(theme::border()),
                        ))
                        .with_child((
                            ChestSellLabel,
                            Text::new("SELL"),
                            TextFont {
                                font_size: FontSize::Px(12.0),
                                ..default()
                            },
                            TextColor(theme::ink()),
                        ));
                    });
                }
            });
            root.spawn((
                ChestReplaceHint,
                Text::new(""),
                TextFont {
                    font_size: FontSize::Px(14.0),
                    ..default()
                },
                TextColor(theme::warm()),
            ));
            root.spawn(Node {
                column_gap: px(8),
                flex_wrap: FlexWrap::Wrap,
                ..default()
            })
            .with_children(|row| {
                for _ in 0..12 {
                    row.spawn((
                        Button,
                        ChestReplace(String::new()),
                        Node {
                            display: Display::None,
                            padding: UiRect::axes(px(10), px(6)),
                            border: UiRect::all(px(1)),
                            border_radius: theme::radius(),
                            ..default()
                        },
                        BackgroundColor(theme::surface_raised()),
                        BorderColor::all(theme::border()),
                    ))
                    .with_child((
                        Text::new(""),
                        TextFont {
                            font_size: FontSize::Px(12.0),
                            ..default()
                        },
                        TextColor(theme::ink()),
                    ));
                }
            });
        });
}

type ChestOverlayFilter = (With<ChestOverlay>, Without<ChestCard>, Without<ChestReplace>);
type ChestCardFilter = (Without<ChestOverlay>, Without<ChestReplace>);
type ChestHintFilter = (
    With<ChestReplaceHint>,
    Without<ChestTitle>,
    Without<ChestEffect>,
    Without<ChestSellLabel>,
);
type ChestSellLabelFilter = (
    With<ChestSellLabel>,
    Without<ChestTitle>,
    Without<ChestEffect>,
    Without<ChestReplaceHint>,
);
type ChestReplaceItem = (
    &'static mut ChestReplace,
    &'static mut Node,
    &'static mut BackgroundColor,
    &'static Children,
);
type ChestReplaceFilter = (Without<ChestOverlay>, Without<ChestCard>);
type ChestReplaceLabelFilter = (
    Without<ChestTitle>,
    Without<ChestEffect>,
    Without<ChestReplaceHint>,
    Without<ChestSellLabel>,
);

pub(super) fn update_open(
    state: Res<State<GameState>>,
    chests: Res<ChestState>,
    mut overlays: Query<&mut Node, ChestOverlayFilter>,
    mut cards: Query<(&ChestCard, &mut Node), ChestCardFilter>,
) {
    let open = *state.get() == GameState::ChestOpen;
    for mut node in &mut overlays {
        node.display = if open { Display::Flex } else { Display::None };
    }
    for (card, mut node) in &mut cards {
        node.display = if open && card.0 < chests.offer.len() {
            Display::Flex
        } else {
            Display::None
        };
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn update_copy(
    state: Res<State<GameState>>,
    chests: Res<ChestState>,
    inventory: Res<ItemInventory>,
    framework: Res<FrameworkConfig>,
    profile: Res<Profile>,
    mut titles: Query<(&ChestTitle, &mut Text)>,
    mut effects: Query<(&ChestEffect, &mut Text), Without<ChestTitle>>,
    mut hint: Query<&mut Text, ChestHintFilter>,
    mut sell_labels: Query<&mut Text, ChestSellLabelFilter>,
) {
    let open = *state.get() == GameState::ChestOpen;
    let language = profile.data().language;
    for mut text in &mut sell_labels {
        let label = match language {
            Language::Chinese => "出售",
            Language::English => "SELL",
        };
        theme::sync_text(&mut text, label);
    }
    for (title, mut text) in &mut titles {
        let next = chests
            .offer
            .get(title.0)
            .map(|id| {
                item_name(
                    language,
                    id.as_str(),
                    &id.as_str().replace('_', " ").to_ascii_uppercase(),
                )
            })
            .unwrap_or_default();
        theme::sync_text(&mut text, next);
    }
    for (effect, mut text) in &mut effects {
        let next = chests
            .offer
            .get(effect.0)
            .map(|id| item_card_text(id.as_str(), &framework, &inventory, language))
            .unwrap_or_default();
        theme::sync_text(&mut text, next);
    }
    for mut text in &mut hint {
        let next = if open && chests.replace_for.is_some() {
            match language {
                Language::Chinese => "遗物槽已满 → 请点击下方已有遗物进行替换".to_owned(),
                Language::English => "Inventory full → select an item below to replace".to_owned(),
            }
        } else {
            String::new()
        };
        theme::sync_text(&mut text, next);
    }
}

pub(super) fn update_replace(
    state: Res<State<GameState>>,
    chests: Res<ChestState>,
    inventory: Res<ItemInventory>,
    profile: Res<Profile>,
    mut replaces: Query<ChestReplaceItem, ChestReplaceFilter>,
    mut labels: Query<&mut Text, ChestReplaceLabelFilter>,
) {
    let open = *state.get() == GameState::ChestOpen;
    let language = profile.data().language;
    let stacks: Vec<_> = inventory
        .stacks()
        .iter()
        .map(|(id, rank)| (id.clone(), *rank))
        .collect();
    for (index, (mut chip, mut node, mut color, children)) in replaces.iter_mut().enumerate() {
        let show = open && chests.replace_for.is_some() && index < stacks.len();
        node.display = if show { Display::Flex } else { Display::None };
        if show {
            let (id, rank) = &stacks[index];
            chip.0 = id.as_str().to_string();
            *color = BackgroundColor(theme::surface_raised());
            if let Some(child) = children.first()
                && let Ok(mut label) = labels.get_mut(*child)
            {
                label.0 = format!("{} x{rank}", item_name(language, id.as_str(), id.as_str()));
            }
        } else {
            chip.0.clear();
        }
    }
}

pub(super) fn handle(
    state: Res<State<GameState>>,
    chests: Res<ChestState>,
    mut cards: Query<(Ref<Interaction>, &ChestCard), Without<ChestSell>>,
    mut sells: Query<(Ref<Interaction>, &ChestSell), Without<ChestCard>>,
    mut replaces: Query<(Ref<Interaction>, &ChestReplace)>,
    mut requests: MessageWriter<ChooseChest>,
) {
    if *state.get() != GameState::ChestOpen {
        return;
    }
    for (interaction, sell) in &mut sells {
        if interaction.is_changed() && *interaction == Interaction::Pressed {
            requests.write(ChooseChest {
                revision: chests.revision,
                index: sell.0,
                sell: true,
                replace: None,
            });
            return;
        }
    }
    for (interaction, chip) in &mut replaces {
        if interaction.is_changed()
            && *interaction == Interaction::Pressed
            && !chip.0.is_empty()
            && let Some(index) = chests.replace_for
        {
            requests.write(ChooseChest {
                revision: chests.revision,
                index,
                sell: false,
                replace: chip.0.parse().ok(),
            });
            return;
        }
    }
    for (interaction, card) in &mut cards {
        if interaction.is_changed() && *interaction == Interaction::Pressed {
            requests.write(ChooseChest {
                revision: chests.revision,
                index: card.0,
                sell: false,
                replace: None,
            });
        }
    }
}

fn item_card_text(
    id: &str,
    framework: &FrameworkConfig,
    inventory: &ItemInventory,
    language: crate::game::profile::Language,
) -> String {
    let Some(item) = framework.items.get(id) else {
        return String::new();
    };
    let rank = inventory.rank(id);
    let next = (rank + 1).min(3);
    let mut lines = Vec::new();
    let fallback = item
        .effects
        .iter()
        .filter(|e| e.is_effective())
        .map(|e| {
            let label = attr_name(language, e.attribute.as_str());
            let mut parts = Vec::new();
            if e.flat.abs() > 0.0001 {
                if (e.flat - e.flat.round()).abs() < 0.01 {
                    parts.push(format!("{:+.0}", e.flat));
                } else {
                    parts.push(format!("{:+.2}", e.flat));
                }
            }
            if e.percent.abs() > 0.0001 {
                parts.push(format!("{:+.0}%", e.percent * 100.0));
            }
            if (e.multiplier - 1.0).abs() > 0.0001 {
                parts.push(format!("×{:.2}", e.multiplier));
            }
            format!("{label} {}", parts.join(" / "))
        })
        .collect::<Vec<_>>()
        .join("\n");
    let desc = item_description(language, id, &fallback);
    if !desc.is_empty() {
        lines.push(desc);
    } else if !fallback.is_empty() {
        lines.push(fallback);
    }
    let rank_prefix = match language {
        Language::Chinese => "阶数",
        Language::English => "Rank",
    };
    lines.push(format!("{rank_prefix} {rank} → {next}"));
    if let Some(tag) = item.tags.first() {
        let count = inventory
            .stacks()
            .iter()
            .filter(|(owned, _)| {
                framework
                    .items
                    .get(owned.as_str())
                    .is_some_and(|i| i.tags.iter().any(|t| t == tag))
            })
            .count();
        lines.push(format!("{} {count}/6", tag_name(language, tag.as_str())));
    }
    lines.join("\n")
}
