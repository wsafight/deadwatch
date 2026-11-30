use super::i18n::{UiText, t};
use super::theme;
use crate::app_state::GameState;
use crate::game::{
    Boss, Elite, Health, Player, RunStats, WaveDirector, WavePhase, WorldAltar, WorldPosition,
    chests::WorldChest, unique::UniqueState,
};
use bevy::prelude::*;

mod layout;
mod overlay;

pub(super) struct HudPlugin;
impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, layout::setup)
            .add_systems(
                Update,
                (
                    update,
                    sync_portrait,
                    update_combo_and_events,
                    overlay::handle_button,
                    update_minimap,
                ),
            );
    }
}
#[derive(Component)]
pub(super) struct HudRoot;
#[derive(Component)]
struct HudPortrait;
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
#[derive(Component)]
struct HudMinimap;
#[derive(Component)]
struct HudPing(u8);
#[derive(Component)]
struct HudCombo;
#[derive(Component)]
struct HudComboText;
#[derive(Component)]
struct HudEventBanner;
#[derive(Component)]
struct HudEventText;

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn update_combo_and_events(
    state: Res<State<GameState>>,
    profile: Res<crate::game::profile::Profile>,
    stats: Res<RunStats>,
    events: Res<crate::game::props::WaveEventState>,
    mut combo_nodes: Query<(&mut Node, &mut BorderColor), With<HudCombo>>,
    mut combo_texts: Query<(&mut Text, &mut TextColor), With<HudComboText>>,
    mut event_nodes: Query<&mut Node, (With<HudEventBanner>, Without<HudCombo>)>,
    mut event_texts: Query<&mut Text, (With<HudEventText>, Without<HudComboText>)>,
) {
    let playing = *state.get() == GameState::Playing;
    let language = profile.data().language;
    let show_combo = playing && stats.combo >= 3;
    let (accent, label) = if stats.combo >= 60 {
        (
            Color::srgb(1.0, 0.34, 0.26),
            match language {
                crate::game::profile::Language::Chinese => {
                    format!("{}x 血怒连击", stats.combo)
                }
                crate::game::profile::Language::English => format!("{}x BLOOD FURY", stats.combo),
            },
        )
    } else if stats.combo >= 25 {
        (
            Color::srgb(1.0, 0.62, 0.22),
            match language {
                crate::game::profile::Language::Chinese => format!("{}x 狂热连击", stats.combo),
                crate::game::profile::Language::English => format!("{}x FRENZY", stats.combo),
            },
        )
    } else {
        (
            theme::combo_gold(),
            match language {
                crate::game::profile::Language::Chinese => format!("{}x 连击", stats.combo),
                crate::game::profile::Language::English => format!("{}x COMBO", stats.combo),
            },
        )
    };
    for (mut node, mut border) in &mut combo_nodes {
        node.display = if show_combo {
            Display::Flex
        } else {
            Display::None
        };
        *border = BorderColor::all(accent.with_alpha(0.8));
    }
    for (mut text, mut color) in &mut combo_texts {
        if show_combo {
            theme::sync_text(&mut text, &label);
            color.0 = accent;
        }
    }

    let show_event = playing && events.banner_timer > 0.0 && events.active.is_some();
    for mut node in &mut event_nodes {
        node.display = if show_event {
            Display::Flex
        } else {
            Display::None
        };
    }
    if let Some(kind) = events.active
        && show_event
    {
        let banner = kind.banner(language);
        for mut text in &mut event_texts {
            theme::sync_text(&mut text, banner);
        }
    }
}

fn sync_portrait(
    kit: Res<crate::game::RunKit>,
    server: Res<AssetServer>,
    mut last: Local<String>,
    mut portraits: Query<&mut ImageNode, With<HudPortrait>>,
) {
    let loadout = kit.loadout.as_ref().map_or("survivor", |id| id.as_str());
    if last.as_str() == loadout {
        return;
    }
    *last = loadout.to_string();
    let image = server.load(format!("textures/portraits/{loadout}.png"));
    for mut node in &mut portraits {
        node.image = image.clone();
    }
}

/// Caches the inputs behind each HUD text widget so strings are only
/// formatted when something they display actually changed.
#[derive(Default)]
struct HudCache {
    health: Option<(i32, i32, u32, u32, &'static str, u8, String)>,
    experience: Option<(u64, u64, Option<u64>, u8)>,
    level: Option<u32>,
    time: Option<(u32, u32)>,
    kills: Option<u32>,
    wave: Option<(u32, u8, u32, bool, u8)>,
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn update(
    session: Res<crate::game::replay::ReplaySession>,
    profile: Res<crate::game::profile::Profile>,
    kit: Res<crate::game::RunKit>,
    stats: Res<RunStats>,
    director: Res<WaveDirector>,
    state: Res<State<GameState>>,
    settings: Res<super::settings::SettingsOpen>,
    players: Query<(&Health, Option<&UniqueState>), With<Player>>,
    mut cache: Local<HudCache>,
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
        (
            &mut Node,
            &mut BackgroundColor,
            Option<&HealthFill>,
            Option<&ExperienceFill>,
        ),
        Or<(With<HealthFill>, With<ExperienceFill>)>,
    >,
    mut overlays: Query<&mut Node, (With<Overlay>, Without<HealthFill>, Without<ExperienceFill>)>,
) {
    let player = players.single().ok();
    let health = player.map(|(health, _)| health);
    let unique = player.and_then(|(_, unique)| unique);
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
            let loadout_id = kit.loadout.as_ref().map_or("survivor", |id| id.as_str());
            let key = (
                current as i32,
                max as i32,
                unique.map_or(0, |state| state.dodge_charges),
                unique.map_or(0, |state| state.dodge_max),
                stats.last_reaction,
                language as u8,
                loadout_id.to_string(),
            );
            if cache.health.as_ref() != Some(&key) {
                cache.health = Some(key);
                let skill = super::heroes::hero_skill_name(language, loadout_id);
                let dodge = unique.map_or(String::new(), |state| {
                    format!(
                        "   [Space] {skill} {}/{}",
                        state.dodge_charges,
                        state.dodge_max.max(1)
                    )
                });
                let reaction = if stats.last_reaction.is_empty() {
                    String::new()
                } else {
                    format!("   {}", stats.last_reaction)
                };
                let next = format!(
                    "{} {current:.0} / {max:.0}{dodge}{reaction}",
                    t(language, UiText::Health)
                );
                theme::sync_text(&mut text, next);
            }
        } else if xp.is_some() {
            let key = (
                stats.progression.current(),
                stats.gold,
                stats.progression.required(),
                language as u8,
            );
            if cache.experience.as_ref() != Some(&key) {
                cache.experience = Some(key);
                let next = stats.progression.required().map_or_else(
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
                theme::sync_text(&mut text, next);
            }
        } else if level.is_some() {
            let level = stats.progression.level();
            if cache.level != Some(level) {
                cache.level = Some(level);
                theme::sync_text(&mut text, level.to_string());
            }
        } else if time.is_some() {
            if cache.time != Some((minutes, seconds)) {
                cache.time = Some((minutes, seconds));
                theme::sync_text(&mut text, format!("{minutes:02}:{seconds:02}"));
            }
        } else if kills.is_some() {
            if cache.kills != Some(stats.kills) {
                cache.kills = Some(stats.kills);
                theme::sync_text(&mut text, stats.kills.to_string());
            }
        } else if wave.is_some() {
            let remaining = wave_snapshot.remaining.ceil() as u32;
            let key = (
                wave_snapshot.wave,
                wave_snapshot.phase as u8,
                remaining,
                director.elite_wave(),
                language as u8,
            );
            if cache.wave.as_ref() != Some(&key) {
                cache.wave = Some(key);
                let next: String = match wave_snapshot.phase {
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
                theme::sync_text(&mut text, next);
            }
        } else if title.is_some() {
            let next = match state.get() {
                GameState::Menu
                | GameState::Playing
                | GameState::LevelUp
                | GameState::ChestOpen
                | GameState::MapView => "",
                GameState::Paused => t(language, UiText::Paused),
                GameState::GameOver => t(language, UiText::RunOver),
                GameState::Victory => t(language, UiText::Victory),
            };
            theme::sync_text(&mut text, next);
        } else if summary.is_some() {
            let next = if let Some(error) = &session.error {
                error.clone()
            } else if session.finished {
                format!("REPLAY COMPLETE   {} ticks", session.tick())
            } else {
                match state.get() {
                    GameState::Paused | GameState::GameOver | GameState::Victory => {
                        let source = if matches!(state.get(), GameState::Paused)
                            || stats.death_source.is_empty()
                        {
                            String::new()
                        } else {
                            format!("  ·  {}", stats.death_source)
                        };
                        let reaction = if stats.last_reaction.is_empty() {
                            String::new()
                        } else {
                            format!("  ·  {}", stats.last_reaction)
                        };
                        format!(
                            "{} {}   ·   {} {}   ·   {minutes:02}:{seconds:02}\n{} {}{source}{reaction}\n{} {:.0}  ·  {} {:.0}  ·  {} {:.0}  ·  {} {:.0}\n{} {}  {} {}  {} {}  ·  {} {:.0}",
                            t(language, UiText::Level),
                            stats.progression.level(),
                            stats.kills,
                            t(language, UiText::Kills),
                            t(language, UiText::Wave),
                            stats.death_wave.max(wave_snapshot.wave),
                            t(language, UiText::WeaponDmg),
                            stats.weapon_damage,
                            t(language, UiText::SkillDmg),
                            stats.skill_damage,
                            t(language, UiText::OverdriveDmg),
                            stats.overdrive_damage,
                            t(language, UiText::UniqueDmg),
                            stats.unique_damage,
                            t(language, UiText::Melt),
                            stats.melt,
                            t(language, UiText::Shatter),
                            stats.shatter,
                            t(language, UiText::Overload),
                            stats.overload,
                            t(language, UiText::Absorb),
                            stats.absorbed,
                        )
                    }
                    _ => String::new(),
                }
            };
            theme::sync_text(&mut text, next);
        } else if button.is_some() {
            let next = match state.get() {
                GameState::GameOver | GameState::Victory => t(language, UiText::Restart),
                _ => t(language, UiText::Resume),
            };
            theme::sync_text(&mut text, next);
        } else if let Some(metric_label) = metric_label {
            theme::sync_text(&mut text, t(language, metric_label.0));
        }
    }

    for (mut node, mut color, health_fill, experience_fill) in &mut fills {
        if health_fill.is_some() {
            node.width = percent(health_ratio * 100.0);
            color.0 = if health_ratio > 0.0 && health_ratio < 0.30 {
                let pulse = (stats.elapsed * 9.0).sin() * 0.5 + 0.5;
                Color::srgb(0.96, 0.22 + pulse * 0.36, 0.16)
            } else {
                theme::hp()
            };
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

type ElitePingFilter = (With<Elite>, Without<Player>, Without<WorldChest>);
type BossPingFilter = (With<Boss>, Without<Player>, Without<Elite>);
type AltarPingFilter = (With<WorldAltar>, Without<Player>, Without<Boss>);

#[allow(clippy::too_many_arguments)]
fn update_minimap(
    state: Res<State<GameState>>,
    players: Query<&WorldPosition, With<Player>>,
    chests: Query<&WorldPosition, (With<WorldChest>, Without<Player>)>,
    elites: Query<&WorldPosition, ElitePingFilter>,
    bosses: Query<&WorldPosition, BossPingFilter>,
    altars: Query<&WorldPosition, AltarPingFilter>,
    mut maps: Query<&mut Node, (With<HudMinimap>, Without<HudPing>)>,
    mut pings: Query<(&mut HudPing, &mut Node, &mut BackgroundColor), Without<HudMinimap>>,
) {
    let playing = *state.get() == GameState::Playing;
    for mut node in &mut maps {
        node.display = if playing {
            Display::Flex
        } else {
            Display::None
        };
    }
    if !playing {
        for (_, mut node, _) in &mut pings {
            node.display = Display::None;
        }
        return;
    }
    let origin = players.single().ok().map_or(Vec2::ZERO, |p| p.0);
    let mut marks = Vec::new();
    marks.extend(chests.iter().map(|p| (p.0, 0_u8)));
    marks.extend(elites.iter().map(|p| (p.0, 1)));
    marks.extend(bosses.iter().map(|p| (p.0, 2)));
    marks.extend(altars.iter().map(|p| (p.0, 3)));
    let colors = [
        Color::srgb(1.0, 0.82, 0.28),
        Color::srgb(1.0, 0.46, 0.12),
        Color::srgb(0.95, 0.18, 0.18),
        Color::srgb(0.22, 0.92, 0.48),
    ];
    let scale = 72.0 / 900.0;
    for (mut ping, mut node, mut color) in &mut pings {
        if let Some((position, kind)) = marks.pop() {
            ping.0 = kind;
            let x = ((position.x - origin.x) * scale + 32.0).clamp(4.0, 61.0);
            let y = ((origin.y - position.y) * scale + 32.0).clamp(4.0, 61.0);
            node.display = Display::Flex;
            node.left = px(x);
            node.top = px(y);
            *color = BackgroundColor(colors[kind as usize]);
        } else {
            node.display = Display::None;
        }
    }
}
