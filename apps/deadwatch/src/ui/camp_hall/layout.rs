use bevy::prelude::*;

use super::{
    CampHallRoot, HallAction, HallEconomyText, HallFooterSummary, HallLabel, HallShowcaseMeta,
    HallShowcaseName, HallShowcasePortrait, HallShowcaseWeapon, HallTab, HallTabBody, HallTitleText,
    hero_portrait_path,
};
use crate::{
    game::{curse::CurseTier, framework::FrameworkConfig},
    ui::theme,
};

pub(super) fn setup(
    mut commands: Commands,
    server: Res<AssetServer>,
    config: Res<FrameworkConfig>,
) {
    commands
        .spawn((
            CampHallRoot,
            GlobalZIndex(180),
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                display: Display::None,
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(px(24)),
                row_gap: px(16),
                ..default()
            },
            BackgroundColor(Color::srgba(0.03, 0.03, 0.04, 0.92)),
        ))
        .with_children(|root| {
            // Full-bleed gothic background artwork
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
                BackgroundColor(Color::srgba(0.03, 0.03, 0.04, 0.78)),
            ));

            // Top Header Bar
            root.spawn((
                Node {
                    width: percent(100),
                    padding: UiRect::axes(px(20), px(12)),
                    flex_direction: FlexDirection::Row,
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    border: UiRect::all(px(1)),
                    border_radius: theme::radius_lg(),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.07, 0.06, 0.07, 0.92)),
                BorderColor::all(Color::srgba(0.86, 0.66, 0.34, 0.45)),
            ))
            .with_children(|header| {
                header.spawn((
                    HallTitleText,
                    Text::new("DEADWATCH · CAMP"),
                    TextFont::from_font_size(22.0),
                    TextColor(Color::srgb(0.96, 0.86, 0.68)),
                ));
                header.spawn((
                    HallEconomyText,
                    Text::new(""),
                    TextFont::from_font_size(14.0),
                    TextColor(theme::warm()),
                ));
                header
                    .spawn(Node {
                        column_gap: px(10),
                        ..default()
                    })
                    .with_children(|actions| {
                        small_button(actions, HallAction::OpenSettings, "Settings");
                        small_button(actions, HallAction::Back, "Back");
                    });
            });

            // Main 2-Column Stage
            root.spawn(Node {
                width: percent(100),
                flex_grow: 1.0,
                min_height: px(0),
                flex_direction: FlexDirection::Row,
                column_gap: px(18),
                ..default()
            })
            .with_children(|stage| {
                // LEFT COLUMN: Hero Showcase + 6-Hero Roster Grid
                stage
                    .spawn((
                        Node {
                            width: percent(39),
                            height: percent(100),
                            padding: UiRect::all(px(18)),
                            flex_direction: FlexDirection::Column,
                            justify_content: JustifyContent::SpaceBetween,
                            row_gap: px(14),
                            border: UiRect::all(px(1)),
                            border_radius: theme::radius_lg(),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.07, 0.065, 0.075, 0.90)),
                        BorderColor::all(Color::srgba(0.86, 0.66, 0.34, 0.38)),
                    ))
                    .with_children(|left| {
                        // Selected Hero Spotlight
                        left.spawn(Node {
                            width: percent(100),
                            flex_direction: FlexDirection::Row,
                            column_gap: px(14),
                            align_items: AlignItems::FlexStart,
                            ..default()
                        })
                        .with_children(|spot| {
                            spot.spawn((
                                Node {
                                    width: px(108),
                                    height: px(108),
                                    flex_shrink: 0.0,
                                    border: UiRect::all(px(2)),
                                    border_radius: theme::radius(),
                                    overflow: Overflow::clip(),
                                    ..default()
                                },
                                BorderColor::all(Color::srgba(0.92, 0.72, 0.36, 0.78)),
                                BackgroundColor(Color::srgb(0.05, 0.05, 0.06)),
                            ))
                            .with_child((
                                HallShowcasePortrait,
                                ImageNode::new(server.load("textures/portraits/survivor.png")),
                                Node {
                                    width: percent(100),
                                    height: percent(100),
                                    ..default()
                                },
                            ));

                            spot.spawn(Node {
                                flex_grow: 1.0,
                                flex_shrink: 1.0,
                                min_width: px(0),
                                flex_direction: FlexDirection::Column,
                                row_gap: px(8),
                                ..default()
                            })
                            .with_children(|info| {
                                info.spawn(Node {
                                    width: percent(100),
                                    flex_direction: FlexDirection::Row,
                                    align_items: AlignItems::Center,
                                    column_gap: px(10),
                                    ..default()
                                })
                                .with_children(|row| {
                                    row.spawn((
                                        HallShowcaseWeapon,
                                        ImageNode::new(
                                            server.load("textures/icons/weapons/pistol.png"),
                                        ),
                                        Node {
                                            width: px(32),
                                            height: px(32),
                                            flex_shrink: 0.0,
                                            ..default()
                                        },
                                    ));
                                    row.spawn((
                                        HallShowcaseName,
                                        Text::new(""),
                                        TextFont::from_font_size(19.0),
                                        TextColor(theme::ink()),
                                    ));
                                });
                                info.spawn((
                                    HallShowcaseMeta,
                                    Text::new(""),
                                    TextFont::from_font_size(13.0),
                                    TextColor(theme::muted()),
                                ));
                            });
                        });

                        // 6-Hero Roster Selector Grid
                        left.spawn(Node {
                            width: percent(100),
                            flex_wrap: FlexWrap::Wrap,
                            column_gap: px(10),
                            row_gap: px(10),
                            ..default()
                        })
                        .with_children(|grid| {
                            for loadout in &config.metagame.loadouts {
                                let portrait = hero_portrait_path(loadout.id.as_str());
                                let action = HallAction::Hero(loadout.id.clone());
                                grid.spawn((
                                    Button,
                                    action.clone(),
                                    Node {
                                        width: percent(48),
                                        min_height: px(74),
                                        padding: UiRect::all(px(8)),
                                        flex_direction: FlexDirection::Row,
                                        align_items: AlignItems::Center,
                                        column_gap: px(10),
                                        border: UiRect::all(px(1)),
                                        border_radius: theme::radius(),
                                        ..default()
                                    },
                                    BackgroundColor(theme::surface()),
                                    BorderColor::all(theme::border()),
                                ))
                                .with_children(|tile| {
                                    tile.spawn((
                                        ImageNode::new(server.load(portrait)),
                                        Node {
                                            width: px(54),
                                            height: px(54),
                                            flex_shrink: 0.0,
                                            ..default()
                                        },
                                    ));
                                    tile.spawn((
                                        HallLabel(action),
                                        Text::new(""),
                                        TextFont {
                                            font_size: FontSize::Px(13.0),
                                            ..default()
                                        },
                                        TextColor(theme::ink()),
                                    ));
                                });
                            }
                        });
                    });

                // RIGHT COLUMN: Forge / Contracts / Bounties
                stage
                    .spawn((
                        Node {
                            flex_grow: 1.0,
                            height: percent(100),
                            padding: UiRect::all(px(18)),
                            flex_direction: FlexDirection::Column,
                            row_gap: px(14),
                            border: UiRect::all(px(1)),
                            border_radius: theme::radius_lg(),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.07, 0.065, 0.075, 0.90)),
                        BorderColor::all(Color::srgba(0.86, 0.66, 0.34, 0.38)),
                    ))
                    .with_children(|right| {
                        // Tab Strip
                        right
                            .spawn(Node {
                                width: percent(100),
                                column_gap: px(10),
                                ..default()
                            })
                            .with_children(|tabs| {
                                for tab in [HallTab::Forge, HallTab::Contracts, HallTab::Bounties] {
                                    let action = HallAction::Tab(tab);
                                    tabs.spawn((
                                        Button,
                                        action.clone(),
                                        Node {
                                            flex_grow: 1.0,
                                            height: px(42),
                                            justify_content: JustifyContent::Center,
                                            align_items: AlignItems::Center,
                                            border: UiRect::all(px(1)),
                                            border_radius: theme::radius(),
                                            ..default()
                                        },
                                        BackgroundColor(theme::surface()),
                                        BorderColor::all(theme::border()),
                                    ))
                                    .with_child((
                                        HallLabel(action),
                                        Text::new(""),
                                        TextFont {
                                            font_size: FontSize::Px(14.0),
                                            ..default()
                                        },
                                        TextColor(theme::ink()),
                                    ));
                                }
                            });

                        // Tab 1: Forge (2-column upgrade cards)
                        right
                            .spawn((
                                HallTabBody(HallTab::Forge),
                                Node {
                                    width: percent(100),
                                    flex_grow: 1.0,
                                    flex_wrap: FlexWrap::Wrap,
                                    align_content: AlignContent::FlexStart,
                                    column_gap: px(10),
                                    row_gap: px(10),
                                    overflow: Overflow::scroll_y(),
                                    ..default()
                                },
                            ))
                            .with_children(|grid| {
                                for upgrade in &config.metagame.upgrades {
                                    card_button(
                                        grid,
                                        HallAction::Upgrade(upgrade.id.clone()),
                                        percent(48.5),
                                        68.0,
                                        13.5,
                                    );
                                }
                            });

                        // Tab 2: Contracts (Difficulty / Curse Tiers)
                        right
                            .spawn((
                                HallTabBody(HallTab::Contracts),
                                Node {
                                    width: percent(100),
                                    flex_grow: 1.0,
                                    display: Display::None,
                                    flex_direction: FlexDirection::Column,
                                    row_gap: px(12),
                                    ..default()
                                },
                            ))
                            .with_children(|list| {
                                for tier in CurseTier::ALL {
                                    card_button(
                                        list,
                                        HallAction::Curse(tier),
                                        percent(100),
                                        84.0,
                                        15.0,
                                    );
                                }
                            });

                        // Tab 3: Bounties (Quests)
                        right
                            .spawn((
                                HallTabBody(HallTab::Bounties),
                                Node {
                                    width: percent(100),
                                    flex_grow: 1.0,
                                    display: Display::None,
                                    flex_direction: FlexDirection::Column,
                                    row_gap: px(10),
                                    overflow: Overflow::scroll_y(),
                                    ..default()
                                },
                            ))
                            .with_children(|list| {
                                for quest in &config.quests.quests {
                                    card_button(
                                        list,
                                        HallAction::Claim(quest.id.clone()),
                                        percent(100),
                                        66.0,
                                        13.5,
                                    );
                                }
                            });
                    });
            });

            // Bottom Action Bar
            root.spawn((
                Node {
                    width: percent(100),
                    padding: UiRect::axes(px(20), px(12)),
                    flex_direction: FlexDirection::Row,
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    border: UiRect::all(px(1)),
                    border_radius: theme::radius_lg(),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.07, 0.06, 0.07, 0.94)),
                BorderColor::all(Color::srgba(0.86, 0.66, 0.34, 0.45)),
            ))
            .with_children(|footer| {
                footer.spawn((
                    HallFooterSummary,
                    Text::new(""),
                    TextFont::from_font_size(14.0),
                    TextColor(theme::ink()),
                ));
                footer
                    .spawn((
                        Button,
                        HallAction::StartRun,
                        Node {
                            min_width: px(240),
                            height: px(48),
                            padding: UiRect::axes(px(26), px(10)),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            border: UiRect::all(px(1.5)),
                            border_radius: theme::radius(),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.48, 0.13, 0.11)),
                        BorderColor::all(Color::srgba(1.0, 0.78, 0.42, 0.90)),
                    ))
                    .with_child((
                        HallLabel(HallAction::StartRun),
                        Text::new("START RUN"),
                        TextFont::from_font_size(16.0),
                        TextColor(Color::srgb(1.0, 0.94, 0.84)),
                    ));
            });
        });
}

fn card_button(
    parent: &mut ChildSpawnerCommands,
    action: HallAction,
    width: Val,
    min_height: f32,
    font_size: f32,
) {
    parent
        .spawn((
            Button,
            action.clone(),
            Node {
                width,
                min_height: px(min_height),
                padding: UiRect::axes(px(16), px(10)),
                align_items: AlignItems::Center,
                border: UiRect::all(px(1)),
                border_radius: theme::radius(),
                ..default()
            },
            BackgroundColor(theme::surface()),
            BorderColor::all(theme::border()),
        ))
        .with_child((
            HallLabel(action),
            Text::new(""),
            TextFont::from_font_size(font_size),
            TextColor(theme::ink()),
        ));
}

fn small_button(parent: &mut ChildSpawnerCommands, action: HallAction, label: &str) {
    parent
        .spawn((
            Button,
            action.clone(),
            Node {
                height: px(36),
                padding: UiRect::axes(px(16), px(6)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border: UiRect::all(px(1)),
                border_radius: theme::radius(),
                ..default()
            },
            BackgroundColor(theme::surface()),
            BorderColor::all(theme::border()),
        ))
        .with_child((
            HallLabel(action),
            Text::new(label),
            TextFont::from_font_size(13.5),
            TextColor(theme::ink()),
        ));
}
