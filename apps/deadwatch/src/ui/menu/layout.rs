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
                    88
                } else if large {
                    48
                } else {
                    42
                }),
                flex_shrink: 0.0,
                padding: UiRect::axes(px(18), px(10)),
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

pub(super) fn setup(mut commands: Commands, server: Res<AssetServer>) {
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
                padding: UiRect::axes(percent(7), px(28)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::FlexStart,
                ..default()
            },
            BackgroundColor(Color::srgb(0.04, 0.04, 0.05)),
        ))
        .with_children(|root| {
            root.spawn((
                ImageNode::new(server.load("textures/ui/menu_bg.png")),
                Node {
                    position_type: PositionType::Absolute,
                    left: px(0),
                    top: px(0),
                    width: percent(100),
                    height: percent(100),
                    ..default()
                },
                ZIndex(-2),
            ));
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: px(0),
                    top: px(0),
                    width: percent(100),
                    height: percent(100),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.03, 0.03, 0.04, 0.34)),
                ZIndex(-1),
            ));
            root.spawn((
                Node {
                    width: px(460),
                    max_width: percent(54),
                    min_width: px(320),
                    padding: UiRect::all(px(28)),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(10),
                    flex_shrink: 0.0,
                    border: UiRect::all(px(1)),
                    border_radius: theme::radius_lg(),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.06, 0.06, 0.07, 0.86)),
                BorderColor::all(Color::srgba(0.84, 0.66, 0.36, 0.48)),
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
                    Node {
                        width: px(48),
                        height: px(2),
                        margin: UiRect::bottom(px(4)),
                        ..default()
                    },
                    BackgroundColor(theme::accent()),
                ));
                menu.spawn((
                    MenuHeading(Screen::Home),
                    Text::new("DEADWATCH"),
                    TextFont {
                        font_size: FontSize::Px(48.0),
                        ..default()
                    },
                    TextColor(theme::ink()),
                ));
                menu.spawn((
                    MenuTagline,
                    Text::new("Build your arsenal. Hold the line."),
                    TextFont {
                        font_size: FontSize::Px(15.0),
                        ..default()
                    },
                    TextColor(theme::muted()),
                    Node {
                        margin: UiRect::bottom(px(10)),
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
                    padding: UiRect::all(px(28)),
                    border: UiRect::all(px(1)),
                    border_radius: theme::radius_lg(),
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
                    padding: UiRect::all(px(32)),
                    border: UiRect::all(px(1)),
                    border_radius: theme::radius_lg(),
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
