use super::theme;
use crate::app_state::GameState;
use crate::game::chests::{ChestState, ChooseChest};
use bevy::prelude::*;

#[derive(Component)]
pub(crate) struct ChestOverlay;
#[derive(Component)]
pub(crate) struct ChestCard(usize);
#[derive(Component)]
pub(crate) struct ChestTitle(usize);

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
                            width: px(200),
                            height: px(140),
                            padding: UiRect::all(px(16)),
                            border: UiRect::all(px(1)),
                            border_radius: theme::radius_lg(),
                            display: Display::None,
                            ..default()
                        },
                        BackgroundColor(theme::surface_raised()),
                        BorderColor::all(theme::border()),
                    ))
                    .with_child((
                        ChestTitle(index),
                        Text::new(""),
                        TextFont {
                            font_size: FontSize::Px(16.0),
                            ..default()
                        },
                        TextColor(theme::ink()),
                    ));
                }
            });
        });
}

pub(super) fn update(
    state: Res<State<GameState>>,
    chests: Res<ChestState>,
    mut overlays: Query<&mut Node, (With<ChestOverlay>, Without<ChestCard>)>,
    mut cards: Query<(&ChestCard, &mut Node), Without<ChestOverlay>>,
    mut titles: Query<(&ChestTitle, &mut Text)>,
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
    for (title, mut text) in &mut titles {
        text.0 = chests
            .offer
            .get(title.0)
            .map(|id| id.as_str().replace('_', " ").to_ascii_uppercase())
            .unwrap_or_default();
    }
}

pub(super) fn handle(
    state: Res<State<GameState>>,
    chests: Res<ChestState>,
    mut cards: Query<(Ref<Interaction>, &ChestCard)>,
    mut requests: MessageWriter<ChooseChest>,
) {
    if *state.get() != GameState::ChestOpen {
        return;
    }
    for (interaction, card) in &mut cards {
        if interaction.is_changed() && *interaction == Interaction::Pressed {
            requests.write(ChooseChest {
                revision: chests.revision,
                index: card.0,
                sell: false,
            });
        }
    }
}
