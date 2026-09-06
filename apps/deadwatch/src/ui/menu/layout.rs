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
                    48
                } else {
                    36
                }),
                flex_shrink: 0.0,
                padding: UiRect::axes(px(18), px(8)),
                align_items: AlignItems::Center,
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(4)),
                ..default()
            },
            BackgroundColor(Color::srgb(0.08, 0.12, 0.13)),
            BorderColor::all(Color::srgba(0.4, 0.5, 0.5, 0.22)),
        ))
        .with_children(|button| {
            let mut text = button.spawn((
                Text::new(label),
                TextFont {
                    font_size: FontSize::Px(if large { 18.0 } else { 15.0 }),
                    ..default()
                },
                TextColor(Color::srgb(0.92, 0.95, 0.94)),
            ));
            if let MenuAction::Slot(index) = action {
                text.insert(SlotLabel(index));
            }
        });
}

fn label(parent: &mut ChildSpawnerCommands, text: &str, size: f32) {
    parent.spawn((
        Text::new(text),
        TextFont {
            font_size: FontSize::Px(size),
            ..default()
        },
    ));
}

fn error(parent: &mut ChildSpawnerCommands) {
    parent.spawn((
        MenuError,
        Text::new(""),
        TextFont {
            font_size: FontSize::Px(13.0),
            ..default()
        },
        TextColor(Color::srgb(1.0, 0.66, 0.42)),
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
                padding: UiRect::axes(percent(6), px(24)),
                align_items: AlignItems::Center,
                ..default()
            },
        ))
        .with_children(|root| {
            root.spawn(Node {
                width: px(420),
                max_width: percent(58),
                flex_direction: FlexDirection::Column,
                row_gap: px(10),
                flex_shrink: 0.0,
                ..default()
            })
            .with_children(|menu| {
                label(menu, "DEADWATCH", 42.0);
                menu.spawn((
                    ActiveProfile,
                    Text::new(""),
                    TextFont {
                        font_size: FontSize::Px(13.0),
                        ..default()
                    },
                    TextColor(Color::srgb(0.68, 0.77, 0.76)),
                    Node {
                        margin: UiRect::bottom(px(14)),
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
            BackgroundColor(Color::srgba(0.018, 0.028, 0.03, 0.96)),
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
                    ..default()
                },
            ))
            .with_children(|panel| {
                label(panel, "SAVE SLOTS", 28.0);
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
    commands.spawn((
        ScreenRoot(Screen::Confirm), GlobalZIndex(350), Interaction::None,
        Node {
            position_type: PositionType::Absolute,
            width: percent(100), height: percent(100), display: Display::None,
            align_items: AlignItems::Center, justify_content: JustifyContent::Center,
            ..default()
        },
        BackgroundColor(Color::srgba(0.015, 0.02, 0.025, 0.97)),
    )).with_children(|root| {
        root.spawn(Node {
            width: px(440), max_width: percent(90),
            flex_direction: FlexDirection::Column, row_gap: px(16), ..default()
        }).with_children(|panel| {
            label(panel, "LEAVE THIS RUN?", 26.0);
            label(panel, "This run cannot be resumed and will grant no rewards.\nSaved upgrades and settings will be kept.", 16.0);
            button(panel, MenuAction::Cancel, Screen::Confirm, 0, "Cancel", true);
            button(panel, MenuAction::Confirm, Screen::Confirm, 1, "Leave Run", true);
        });
    });
}
