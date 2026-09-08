use super::*;

pub(super) fn button(
    parent: &mut ChildSpawnerCommands,
    action: MenuAction,
    screen: Screen,
    order: usize,
    label: &str,
    large: bool,
) {
    parent
        .spawn((
            Button,
            MenuButton {
                action,
                screen,
                order,
            },
            Node {
                width: percent(100),
                min_height: px(if matches!(action, MenuAction::Slot(_)) {
                    84
                } else if large {
                    44
                } else {
                    36
                }),
                flex_shrink: 0.0,
                padding: UiRect::axes(px(18), px(7)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                border: UiRect::all(px(1)),
                border_radius: theme::radius(),
                ..default()
            },
            BackgroundColor(theme::surface()),
            BorderColor::all(theme::border()),
        ))
        .with_children(|button| {
            let mut text = button.spawn((
                Text::new(label),
                TextFont {
                    font_size: FontSize::Px(if large { 18.0 } else { 15.0 }),
                    ..default()
                },
                TextColor(theme::ink()),
            ));
            if let MenuAction::Slot(index) = action {
                text.insert(SlotLabel(index));
            } else {
                text.insert(MenuButtonLabel(action));
            }
        });
}

fn error(parent: &mut ChildSpawnerCommands) {
    parent.spawn((
        MenuError,
        Text::new(""),
        TextFont {
            font_size: FontSize::Px(13.0),
            ..default()
        },
        TextColor(theme::warm()),
    ));
}

pub(super) fn setup(mut commands: Commands) {
    commands
        .spawn((
            ScreenRoot(Screen::Home),
            GlobalZIndex(180),
            ScrollPosition::default(),
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                display: Display::None,
                overflow: Overflow::scroll_y(),
                padding: UiRect::axes(percent(5), px(12)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(theme::scrim(0.28)),
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    width: px(470),
                    max_width: percent(52),
                    min_width: px(320),
                    padding: UiRect::all(px(18)),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(7),
                    flex_shrink: 0.0,
                    border: UiRect::all(px(1)),
                    border_radius: theme::radius(),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.025, 0.034, 0.035, 0.91)),
                BorderColor::all(theme::border()),
            ))
            .with_children(|menu| {
                menu.spawn((
                    MenuEyebrow,
                    Text::new("SURVIVE THE NIGHT"),
                    TextFont {
                        font_size: FontSize::Px(12.0),
                        ..default()
                    },
                    TextColor(theme::accent()),
                ));
                menu.spawn((
                    MenuHeading(Screen::Home),
                    Text::new("DEADWATCH"),
                    TextFont {
                        font_size: FontSize::Px(46.0),
                        ..default()
                    },
                    TextColor(theme::ink()),
                ));
                menu.spawn((
                    MenuTagline,
                    Text::new("Build your arsenal. Hold the line."),
                    TextFont {
                        font_size: FontSize::Px(14.0),
                        ..default()
                    },
                    TextColor(theme::muted()),
                    Node {
                        margin: UiRect::bottom(px(8)),
                        ..default()
                    },
                ));
                menu.spawn((
                    ActiveProfile,
                    Text::new(""),
                    TextFont {
                        font_size: FontSize::Px(13.0),
                        ..default()
                    },
                    TextColor(theme::muted()),
                    Node {
                        margin: UiRect::bottom(px(12)),
                        ..default()
                    },
                ));
                for (order, (action, text)) in [
                    (MenuAction::Start, "Start Game"),
                    (MenuAction::Slots, "Save Slots"),
                    (MenuAction::Settings, "Settings"),
                    (MenuAction::Camp, "Camp"),
                    (MenuAction::Exit, "Exit"),
                ]
                .into_iter()
                .enumerate()
                {
                    button(menu, action, Screen::Home, order, text, true);
                }
                error(menu);
            });
        });

    commands
        .spawn((
            ScreenRoot(Screen::Slots),
            GlobalZIndex(190),
            Interaction::None,
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                display: Display::None,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(theme::scrim(0.96)),
        ))
        .with_children(|root| {
            root.spawn((
                ScrollPosition::default(),
                Node {
                    width: px(600),
                    max_width: percent(90),
                    max_height: percent(90),
                    overflow: Overflow::scroll_y(),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(12),
                    padding: UiRect::all(px(24)),
                    border: UiRect::all(px(1)),
                    border_radius: theme::radius(),
                    ..default()
                },
                BackgroundColor(theme::surface()),
                BorderColor::all(theme::border()),
            ))
            .with_children(|panel| {
                panel.spawn((
                    MenuHeading(Screen::Slots),
                    Text::new("SAVE SLOTS"),
                    TextFont {
                        font_size: FontSize::Px(28.0),
                        ..default()
                    },
                    TextColor(theme::ink()),
                ));
                for index in 0..crate::game::profile::slots::SLOT_COUNT {
                    button(
                        panel,
                        MenuAction::Slot(index),
                        Screen::Slots,
                        index,
                        "",
                        false,
                    );
                }
                error(panel);
                button(
                    panel,
                    MenuAction::Back,
                    Screen::Slots,
                    crate::game::profile::slots::SLOT_COUNT,
                    "Back",
                    true,
                );
            });
        });

    commands
        .spawn((
            ScreenRoot(Screen::Confirm),
            GlobalZIndex(350),
            Interaction::None,
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                display: Display::None,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(theme::scrim(0.96)),
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    width: px(440),
                    max_width: percent(90),
                    padding: UiRect::all(px(26)),
                    border: UiRect::all(px(1)),
                    border_radius: theme::radius(),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(16),
                    ..default()
                },
                BackgroundColor(theme::surface_raised()),
                BorderColor::all(theme::border()),
            ))
            .with_children(|panel| {
                panel.spawn((
                    MenuHeading(Screen::Confirm),
                    Text::new("LEAVE THIS RUN?"),
                    TextFont {
                        font_size: FontSize::Px(26.0),
                        ..default()
                    },
                    TextColor(theme::ink()),
                ));
                panel.spawn((
                    ConfirmBody,
                    Text::new(
                        "This run cannot be resumed and will grant no rewards.\nSaved upgrades and settings will be kept.",
                    ),
                    TextFont {
                        font_size: FontSize::Px(15.0),
                        ..default()
                    },
                    TextColor(theme::muted()),
                ));
                button(panel, MenuAction::Cancel, Screen::Confirm, 0, "Cancel", true);
                button(
                    panel,
                    MenuAction::Confirm,
                    Screen::Confirm,
                    1,
                    "Leave Run",
                    true,
                );
            });
        });
}
