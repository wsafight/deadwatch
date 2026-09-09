use super::i18n::{UiText, t};
use super::theme;
use crate::app_state::GameState;
use crate::game::{Health, Player, RunStats, WaveDirector, WavePhase};
use bevy::prelude::*;

mod overlay;

pub(super) struct HudPlugin;
impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup)
            .add_systems(Update, (update, overlay::handle_button));
    }
}
#[derive(Component)]
pub(super) struct HudRoot;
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

fn setup(mut commands: Commands) {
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
                super::settings::launcher(panel);
                super::menu::return_launcher(panel);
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

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn update(
    session: Res<crate::game::replay::ReplaySession>,
    profile: Res<crate::game::profile::Profile>,
    stats: Res<RunStats>,
    director: Res<WaveDirector>,
    state: Res<State<GameState>>,
    settings: Res<super::settings::SettingsOpen>,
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
                        "{} {} / {required}   {} {}",
                        t(language, UiText::Experience),
                        stats.progression.current(),
                        t(language, UiText::Gold),
                        stats.gold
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
                        "{} {}  ·  {}  ·  {remaining:02}s",
                        t(language, UiText::Wave),
                        wave_snapshot.wave,
                        t(language, UiText::Elite)
                    )
                }
                WavePhase::Active => format!(
                    "{} {}  ·  {remaining:02}s",
                    t(language, UiText::Wave),
                    wave_snapshot.wave
                ),
                WavePhase::Intermission => {
                    format!("{}  ·  {remaining:02}s", t(language, UiText::Break))
                }
                WavePhase::Complete => t(language, UiText::WavesComplete).into(),
            };
        } else if title.is_some() {
            text.0 = match state.get() {
                GameState::Menu
                | GameState::Playing
                | GameState::LevelUp
                | GameState::ChestOpen
                | GameState::MapView => String::new(),
                GameState::Paused => t(language, UiText::Paused).into(),
                GameState::GameOver => t(language, UiText::RunOver).into(),
                GameState::Victory => t(language, UiText::Victory).into(),
            };
        } else if summary.is_some() {
            text.0 = match state.get() {
                GameState::Paused | GameState::GameOver | GameState::Victory => format!(
                    "{} {}   ·   {} {}   ·   {minutes:02}:{seconds:02}",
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
                text.0 = format!("REPLAY COMPLETE   {} ticks", session.tick());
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
