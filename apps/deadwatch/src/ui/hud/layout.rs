use super::{
    ExperienceFill, HealthFill, HudCombo, HudComboText, HudEventBanner, HudEventText,
    HudExperience, HudHealth, HudKills, HudLevel, HudMetricLabel, HudMinimap, HudPing, HudPortrait,
    HudRoot, HudTime, HudWave, Overlay, OverlayButton, OverlayButtonText, OverlaySummary,
    OverlayTitle,
};
use crate::ui::{i18n::UiText, theme};
use bevy::prelude::*;

pub(super) fn setup(mut commands: Commands, server: Res<AssetServer>) {
    let label_font = TextFont {
        font_size: FontSize::Px(13.0),
        ..default()
    };
    let value_font = TextFont {
        font_size: FontSize::Px(22.0),
        ..default()
    };

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                padding: UiRect::all(px(20)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                ..default()
            },
            GlobalZIndex(100),
            HudRoot,
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    width: px(760),
                    max_width: percent(100),
                    min_height: px(84),
                    padding: UiRect::axes(px(20), px(14)),
                    display: Display::Flex,
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: px(16),
                    border: UiRect::all(px(1)),
                    border_radius: theme::radius_lg(),
                    ..default()
                },
                BackgroundColor(theme::surface()),
                BorderColor::all(theme::border()),
            ))
            .with_children(|bar| {
                bar.spawn((
                    Node {
                        width: px(58),
                        height: px(58),
                        flex_shrink: 0.0,
                        border: UiRect::all(px(1)),
                        border_radius: theme::radius(),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    BorderColor::all(Color::srgba(0.84, 0.66, 0.36, 0.55)),
                    BackgroundColor(Color::srgb(0.06, 0.06, 0.07)),
                ))
                .with_child((
                    HudPortrait,
                    ImageNode::new(server.load("textures/portraits/survivor.png")),
                    Node {
                        width: percent(100),
                        height: percent(100),
                        ..default()
                    },
                ));
                bar.spawn(Node {
                    width: px(300),
                    max_width: percent(48),
                    min_width: px(160),
                    display: Display::Flex,
                    flex_direction: FlexDirection::Column,
                    row_gap: px(8),
                    ..default()
                })
                .with_children(|vitals| {
                    vitals.spawn((
                        Text::new("HP 100 / 100"),
                        label_font.clone(),
                        TextColor(theme::ink()),
                        HudHealth,
                    ));
                    vitals
                        .spawn((
                            Node {
                                width: percent(100),
                                height: px(11),
                                border_radius: BorderRadius::MAX,
                                ..default()
                            },
                            BackgroundColor(theme::track()),
                        ))
                        .with_children(|track| {
                            track.spawn((
                                Node {
                                    width: percent(100),
                                    height: percent(100),
                                    border_radius: BorderRadius::MAX,
                                    ..default()
                                },
                                BackgroundColor(theme::hp()),
                                HealthFill,
                            ));
                        });
                    vitals
                        .spawn((
                            Node {
                                width: percent(100),
                                height: px(7),
                                border_radius: BorderRadius::MAX,
                                ..default()
                            },
                            BackgroundColor(theme::track()),
                        ))
                        .with_children(|track| {
                            track.spawn((
                                Node {
                                    width: percent(0),
                                    height: percent(100),
                                    border_radius: BorderRadius::MAX,
                                    ..default()
                                },
                                BackgroundColor(theme::xp()),
                                ExperienceFill,
                            ));
                        });
                    vitals.spawn((
                        Text::new("XP 0 / 30"),
                        TextFont {
                            font_size: FontSize::Px(12.0),
                            ..default()
                        },
                        TextColor(theme::muted()),
                        HudExperience,
                    ));
                });

                spawn_metric(
                    bar,
                    "LEVEL",
                    UiText::Level,
                    "1",
                    value_font.clone(),
                    HudLevel,
                );
                spawn_metric(
                    bar,
                    "TIME",
                    UiText::Time,
                    "00:00",
                    value_font.clone(),
                    HudTime,
                );
                spawn_metric(bar, "KILLS", UiText::Kills, "0", value_font, HudKills);
            });

            root.spawn(Node {
                position_type: PositionType::Absolute,
                top: px(112),
                left: px(0),
                width: percent(100),
                justify_content: JustifyContent::Center,
                ..default()
            })
            .with_children(|wave| {
                wave.spawn((
                    Node {
                        padding: UiRect::axes(px(16), px(8)),
                        border: UiRect::all(px(1)),
                        border_radius: BorderRadius::MAX,
                        ..default()
                    },
                    BackgroundColor(theme::surface_raised()),
                    BorderColor::all(Color::srgba(1.0, 0.72, 0.42, 0.38)),
                ))
                .with_child((
                    Text::new("WAVE 1   00:30"),
                    TextFont {
                        font_size: FontSize::Px(14.0),
                        ..default()
                    },
                    TextColor(theme::warm()),
                    HudWave,
                ));
            });

            root.spawn((
                HudCombo,
                Node {
                    position_type: PositionType::Absolute,
                    top: px(118),
                    right: px(28),
                    display: Display::None,
                    padding: UiRect::axes(px(16), px(8)),
                    border: UiRect::all(px(1)),
                    border_radius: theme::radius(),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.10, 0.05, 0.05, 0.90)),
                BorderColor::all(Color::srgba(0.96, 0.72, 0.28, 0.75)),
            ))
            .with_child((
                HudComboText,
                Text::new(""),
                TextFont {
                    font_size: FontSize::Px(18.0),
                    ..default()
                },
                TextColor(Color::srgb(1.0, 0.84, 0.36)),
            ));

            root.spawn((
                HudEventBanner,
                Node {
                    position_type: PositionType::Absolute,
                    top: px(158),
                    left: px(0),
                    width: percent(100),
                    display: Display::None,
                    justify_content: JustifyContent::Center,
                    ..default()
                },
            ))
            .with_children(|banner| {
                banner
                    .spawn((
                        Node {
                            padding: UiRect::axes(px(22), px(9)),
                            border: UiRect::all(px(1)),
                            border_radius: theme::radius(),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.14, 0.04, 0.05, 0.92)),
                        BorderColor::all(Color::srgba(0.95, 0.38, 0.24, 0.78)),
                    ))
                    .with_child((
                        HudEventText,
                        Text::new(""),
                        TextFont {
                            font_size: FontSize::Px(15.0),
                            ..default()
                        },
                        TextColor(Color::srgb(1.0, 0.88, 0.74)),
                    ));
            });
        });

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
            BackgroundColor(theme::scrim(0.84)),
            GlobalZIndex(200),
            Overlay,
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    width: px(400),
                    padding: UiRect::all(px(32)),
                    display: Display::Flex,
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: px(20),
                    border: UiRect::all(px(1)),
                    border_radius: theme::radius_lg(),
                    ..default()
                },
                BackgroundColor(theme::surface_raised()),
                BorderColor::all(theme::border()),
            ))
            .with_children(|panel| {
                panel.spawn((
                    Text::new("PAUSED"),
                    TextFont {
                        font_size: FontSize::Px(32.0),
                        ..default()
                    },
                    TextColor(theme::ink()),
                    OverlayTitle,
                ));
                panel.spawn((
                    Text::new(""),
                    label_font,
                    TextColor(theme::muted()),
                    TextLayout::justify(Justify::Center),
                    OverlaySummary,
                ));
                panel
                    .spawn((
                        Button,
                        Node {
                            width: percent(100),
                            height: px(48),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            border: UiRect::all(px(1)),
                            border_radius: theme::radius(),
                            ..default()
                        },
                        BackgroundColor(theme::accent_strong()),
                        BorderColor::all(theme::accent()),
                        OverlayButton,
                    ))
                    .with_children(|button| {
                        button.spawn((
                            Text::new("Resume"),
                            TextFont {
                                font_size: FontSize::Px(18.0),
                                ..default()
                            },
                            TextColor(theme::on_accent()),
                            OverlayButtonText,
                        ));
                    });
                crate::ui::camp_hall::post_run_camp_launcher(panel);
                crate::ui::settings::launcher(panel);
                crate::ui::menu::return_launcher(panel);
            });
        });

    commands
        .spawn((
            HudMinimap,
            GlobalZIndex(110),
            Node {
                position_type: PositionType::Absolute,
                right: px(14),
                bottom: px(14),
                width: px(72),
                height: px(72),
                border: UiRect::all(px(1)),
                border_radius: theme::radius(),
                display: Display::None,
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(theme::surface_raised()),
            BorderColor::all(theme::border()),
        ))
        .with_children(|map| {
            map.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: px(32),
                    top: px(32),
                    width: px(7),
                    height: px(7),
                    border_radius: BorderRadius::MAX,
                    ..default()
                },
                BackgroundColor(theme::hp()),
            ));
            for _ in 0..16 {
                map.spawn((
                    HudPing(0),
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(0),
                        top: px(0),
                        width: px(7),
                        height: px(7),
                        display: Display::None,
                        border_radius: BorderRadius::MAX,
                        ..default()
                    },
                    BackgroundColor(theme::warm()),
                ));
            }
        });
}

fn spawn_metric<M: Component>(
    parent: &mut ChildSpawnerCommands,
    label: &str,
    label_key: UiText,
    value: &str,
    value_font: TextFont,
    marker: M,
) {
    parent
        .spawn(Node {
            min_width: px(96),
            padding: UiRect {
                left: px(16),
                ..default()
            },
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            row_gap: px(4),
            border: UiRect {
                left: px(1),
                ..default()
            },
            ..default()
        })
        .insert(BorderColor::all(theme::border()))
        .with_children(|metric| {
            metric.spawn((
                Text::new(label),
                TextFont {
                    font_size: FontSize::Px(11.0),
                    ..default()
                },
                TextColor(theme::faint()),
                HudMetricLabel(label_key),
            ));
            metric.spawn((
                Text::new(value),
                value_font,
                TextColor(theme::ink()),
                marker,
            ));
        });
}
