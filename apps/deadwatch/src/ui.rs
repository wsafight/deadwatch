mod editor;
mod i18n;
mod menu;
mod performance;
use survivors_presentation::scroll;
mod settings;
mod skills;
mod theme;
mod upgrade;
mod weapons;

use bevy::diagnostic::{EntityCountDiagnosticsPlugin, FrameTimeDiagnosticsPlugin};
use bevy::prelude::*;
use i18n::{UiText, t};

use crate::app_state::GameState;
use crate::game::{Health, Player, RunStats, WaveDirector, WavePhase};
use performance::{
    PerformanceOverlayState, setup_performance_overlay, toggle_performance_overlay,
    update_performance_overlay,
};
use survivors_gameplay::session::{SessionCommand, SessionRequest};
use upgrade::{handle_upgrade_choice, setup_upgrade_ui, update_upgrade_ui};
use weapons::{setup_weapon_hud, update_weapon_hud};

pub struct GameUiPlugin;

impl Plugin for GameUiPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            editor::EditorPlugin,
            menu::MenuPlugin,
            skills::SkillHudPlugin,
            FrameTimeDiagnosticsPlugin::default(),
            EntityCountDiagnosticsPlugin::default(),
        ))
        .init_resource::<PerformanceOverlayState>()
        .init_resource::<settings::SettingsOpen>()
        .init_resource::<settings::CampTab>()
        .add_systems(
            Startup,
            (
                setup_hud,
                setup_upgrade_ui,
                setup_performance_overlay,
                settings::setup,
            ),
        )
        .add_systems(
            Update,
            (
                update_hud,
                (setup_weapon_hud, update_weapon_hud).chain(),
                update_upgrade_ui,
                theme::apply_font,
                handle_overlay_button,
                handle_upgrade_choice,
                toggle_performance_overlay,
                update_performance_overlay,
                scroll::scroll_panels,
                (
                    settings::setup,
                    settings::handle,
                    settings::tabs,
                    settings::update,
                    settings::style,
                )
                    .chain()
                    .before(crate::game::profile::handle_requests)
                    .before(crate::game::profile::handle_quests),
            ),
        );
    }
}

#[derive(Component)]
struct HudRoot;
#[derive(Component)]
struct HudHealth;
#[derive(Component)]
struct HudExperience;
#[derive(Component)]
struct HudLevel;
#[derive(Component)]
struct HudTime;
#[derive(Component)]
struct HudKills;
#[derive(Component)]
struct HudWave;
#[derive(Component)]
struct HealthFill;
#[derive(Component)]
struct ExperienceFill;
#[derive(Component)]
struct Overlay;
#[derive(Component)]
struct OverlayTitle;
#[derive(Component)]
struct OverlaySummary;
#[derive(Component)]
struct OverlayButton;
#[derive(Component)]
struct OverlayButtonText;
#[derive(Component)]
struct HudMetricLabel(UiText);

fn setup_hud(mut commands: Commands) {
    let label_font = TextFont {
        font_size: FontSize::Px(14.0),
        ..default()
    };
    let value_font = TextFont {
        font_size: FontSize::Px(20.0),
        ..default()
    };

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                padding: UiRect::all(px(16)),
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
                    width: px(680),
                    max_width: percent(100),
                    min_height: px(70),
                    padding: UiRect::axes(px(16), px(10)),
                    display: Display::Flex,
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: px(12),
                    border: UiRect::all(px(1)),
                    border_radius: theme::radius(),
                    ..default()
                },
                BackgroundColor(theme::surface()),
                BorderColor::all(theme::border()),
            ))
            .with_children(|bar| {
                bar.spawn(Node {
                    width: px(280),
                    max_width: percent(45),
                    min_width: px(150),
                    display: Display::Flex,
                    flex_direction: FlexDirection::Column,
                    row_gap: px(6),
                    ..default()
                })
                .with_children(|vitals| {
                    vitals.spawn((
                        Text::new("HP 100 / 100"),
                        label_font.clone(),
                        TextColor(Color::srgb(0.93, 0.95, 0.94)),
                        HudHealth,
                    ));
                    vitals
                        .spawn((
                            Node {
                                width: percent(100),
                                height: px(9),
                                border_radius: BorderRadius::MAX,
                                ..default()
                            },
                            BackgroundColor(Color::srgb(0.14, 0.16, 0.17)),
                        ))
                        .with_children(|track| {
                            track.spawn((
                                Node {
                                    width: percent(100),
                                    height: percent(100),
                                    border_radius: BorderRadius::MAX,
                                    ..default()
                                },
                                BackgroundColor(Color::srgb(0.94, 0.28, 0.26)),
                                HealthFill,
                            ));
                        });
                    vitals
                        .spawn((
                            Node {
                                width: percent(100),
                                height: px(6),
                                border_radius: BorderRadius::MAX,
                                ..default()
                            },
                            BackgroundColor(Color::srgb(0.14, 0.16, 0.17)),
                        ))
                        .with_children(|track| {
                            track.spawn((
                                Node {
                                    width: percent(0),
                                    height: percent(100),
                                    border_radius: BorderRadius::MAX,
                                    ..default()
                                },
                                BackgroundColor(Color::srgb(0.18, 0.70, 1.0)),
                                ExperienceFill,
                            ));
                        });
                    vitals.spawn((
                        Text::new("XP 0 / 30"),
                        TextFont {
                            font_size: FontSize::Px(12.0),
                            ..default()
                        },
                        TextColor(Color::srgb(0.62, 0.72, 0.75)),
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
                spawn_metric(
                    bar,
                    "KILLS",
                    UiText::Kills,
                    "0",
                    value_font.clone(),
                    HudKills,
                );
            });

            root.spawn(Node {
                position_type: PositionType::Absolute,
                top: px(96),
                left: px(0),
                width: percent(100),
                justify_content: JustifyContent::Center,
                ..default()
            })
            .with_children(|wave| {
                wave.spawn((
                    Node {
                        padding: UiRect::axes(px(14), px(7)),
                        border: UiRect::all(px(1)),
                        border_radius: theme::radius(),
                        ..default()
                    },
                    BackgroundColor(theme::surface_raised()),
                    BorderColor::all(Color::srgba(1.0, 0.65, 0.35, 0.34)),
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
            BackgroundColor(theme::scrim(0.80)),
            GlobalZIndex(200),
            Overlay,
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    width: px(360),
                    padding: UiRect::all(px(28)),
                    display: Display::Flex,
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: px(18),
                    border: UiRect::all(px(1)),
                    border_radius: theme::radius(),
                    ..default()
                },
                BackgroundColor(theme::surface_raised()),
                BorderColor::all(theme::border()),
            ))
            .with_children(|panel| {
                panel.spawn((
                    Text::new("PAUSED"),
                    TextFont {
                        font_size: FontSize::Px(34.0),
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
                            height: px(46),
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
                            TextColor(Color::srgb(0.02, 0.06, 0.05)),
                            OverlayButtonText,
                        ));
                    });
                settings::launcher(panel);
                menu::return_launcher(panel);
            });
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
            min_width: px(92),
            padding: UiRect {
                left: px(14),
                ..default()
            },
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            row_gap: px(3),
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
                TextColor(Color::srgb(0.52, 0.60, 0.61)),
                HudMetricLabel(label_key),
            ));
            metric.spawn((
                Text::new(value),
                value_font,
                TextColor(Color::srgb(0.94, 0.96, 0.95)),
                marker,
            ));
        });
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn update_hud(
    session: Res<crate::game::replay::ReplaySession>,
    profile: Res<crate::game::profile::Profile>,
    stats: Res<RunStats>,
    director: Res<WaveDirector>,
    state: Res<State<GameState>>,
    settings: Res<settings::SettingsOpen>,
    players: Query<&Health, With<Player>>,
    mut texts: Query<(
        &mut Text,
        Option<&HudHealth>,
        Option<&HudExperience>,
        Option<&HudLevel>,
        Option<&HudTime>,
        Option<&HudKills>,
        Option<&HudWave>,
        Option<&OverlayTitle>,
        Option<&OverlaySummary>,
        Option<&OverlayButtonText>,
        Option<&HudMetricLabel>,
    )>,
    mut fills: Query<
        (&mut Node, Option<&HealthFill>, Option<&ExperienceFill>),
        Or<(With<HealthFill>, With<ExperienceFill>)>,
    >,
    mut overlays: Query<&mut Node, (With<Overlay>, Without<HealthFill>, Without<ExperienceFill>)>,
) {
    let health = players.single().ok();
    let health_ratio = health
        .map(|health| health.current / health.max)
        .unwrap_or(0.0)
        .clamp(0.0, 1.0);
    let experience_ratio = stats.progression.fraction();
    let wave_snapshot = director.snapshot();
    let minutes = stats.elapsed as u32 / 60;
    let seconds = stats.elapsed as u32 % 60;

    let language = profile.data().language;
    for (mut text, hp, xp, level, time, kills, wave, title, summary, button, metric_label) in
        &mut texts
    {
        if hp.is_some() {
            let (current, max) = health
                .map(|health| (health.current.ceil(), health.max.ceil()))
                .unwrap_or((0.0, 0.0));
            text.0 = format!("{} {current:.0} / {max:.0}", t(language, UiText::Health));
        } else if xp.is_some() {
            text.0 = stats.progression.required().map_or_else(
                || format!("{} MAX", t(language, UiText::Experience)),
                |required| {
                    format!(
                        "{} {} / {required}",
                        t(language, UiText::Experience),
                        stats.progression.current()
                    )
                },
            );
        } else if level.is_some() {
            text.0 = stats.progression.level().to_string();
        } else if time.is_some() {
            text.0 = format!("{minutes:02}:{seconds:02}");
        } else if kills.is_some() {
            text.0 = stats.kills.to_string();
        } else if wave.is_some() {
            let remaining = wave_snapshot.remaining.ceil() as u32;
            text.0 = match wave_snapshot.phase {
                WavePhase::Active if director.elite_wave() => {
                    format!(
                        "{} {}  |  {}  |  {remaining:02}s",
                        t(language, UiText::Wave),
                        wave_snapshot.wave,
                        t(language, UiText::Elite)
                    )
                }
                WavePhase::Active => format!(
                    "{} {}  |  {remaining:02}s",
                    t(language, UiText::Wave),
                    wave_snapshot.wave
                ),
                WavePhase::Intermission => {
                    format!("{}  |  {remaining:02}s", t(language, UiText::Break))
                }
                WavePhase::Complete => t(language, UiText::WavesComplete).into(),
            };
        } else if title.is_some() {
            text.0 = match state.get() {
                GameState::Menu | GameState::Playing => String::new(),
                GameState::LevelUp => String::new(),
                GameState::Paused => t(language, UiText::Paused).into(),
                GameState::GameOver => t(language, UiText::RunOver).into(),
                GameState::Victory => t(language, UiText::Victory).into(),
            };
        } else if summary.is_some() {
            text.0 = match state.get() {
                GameState::Paused | GameState::GameOver | GameState::Victory => format!(
                    "{} {}   |   {} {}   |   {minutes:02}:{seconds:02}",
                    t(language, UiText::Level),
                    stats.progression.level(),
                    stats.kills,
                    t(language, UiText::Kills),
                ),
                _ => String::new(),
            };
            if let Some(error) = &session.error {
                text.0 = error.clone();
            } else if session.finished {
                text.0 = format!("REPLAY COMPLETE   {} ticks", session.tick);
            }
        } else if button.is_some() {
            text.0 = match state.get() {
                GameState::GameOver | GameState::Victory => t(language, UiText::Restart).into(),
                _ => t(language, UiText::Resume).into(),
            };
        } else if let Some(metric_label) = metric_label {
            text.0 = t(language, metric_label.0).into();
        }
    }

    for (mut node, health_fill, experience_fill) in &mut fills {
        if health_fill.is_some() {
            node.width = percent(health_ratio * 100.0);
        } else if experience_fill.is_some() {
            node.width = percent(experience_ratio.clamp(0.0, 1.0) * 100.0);
        }
    }

    for mut node in &mut overlays {
        node.display = if !settings.0
            && matches!(
                state.get(),
                GameState::Paused | GameState::GameOver | GameState::Victory
            ) {
            Display::Flex
        } else {
            Display::None
        };
    }
}

#[allow(clippy::type_complexity)]
fn handle_overlay_button(
    mut interactions: Query<
        (&Interaction, &mut BackgroundColor),
        (Changed<Interaction>, With<OverlayButton>),
    >,
    state: Res<State<GameState>>,
    mut requests: MessageWriter<SessionRequest>,
) {
    for (interaction, mut color) in &mut interactions {
        match *interaction {
            Interaction::Pressed => {
                *color = BackgroundColor(Color::srgb(0.09, 0.52, 0.36));
                match state.get() {
                    GameState::Paused => {
                        requests.write(SessionRequest(SessionCommand::Resume));
                    }
                    GameState::GameOver | GameState::Victory => {
                        requests.write(SessionRequest(SessionCommand::Restart));
                    }
                    GameState::Menu | GameState::Playing | GameState::LevelUp => {}
                }
            }
            Interaction::Hovered => {
                *color = BackgroundColor(theme::accent());
            }
            Interaction::None => {
                *color = BackgroundColor(theme::accent_strong());
            }
        }
    }
}
