use bevy::prelude::*;

use super::{heroes, theme};
use crate::{
    app_state::GameState,
    game::{
        Boss, Health, Player, RunKit,
        profile::{Language, Profile},
        unique::UniqueState,
    },
};

pub(super) struct CombatHudPlugin;

impl Plugin for CombatHudPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_combat_hud)
            .add_systems(Update, (update_boss_bar, update_skill_bar));
    }
}

#[derive(Component)]
struct BossBarRoot;

#[derive(Component)]
struct BossBarTitle;

#[derive(Component)]
struct BossBarFill;

#[derive(Component)]
struct SkillBarRoot;

#[derive(Component)]
struct SkillBarLabel;

#[derive(Component)]
struct SkillBarFill;

fn setup_combat_hud(mut commands: Commands) {
    // Boss top health bar
    commands
        .spawn((
            BossBarRoot,
            Node {
                position_type: PositionType::Absolute,
                top: px(114),
                left: percent(50),
                margin: UiRect::left(px(-250)),
                width: px(500),
                max_width: percent(88),
                padding: UiRect::axes(px(16), px(10)),
                flex_direction: FlexDirection::Column,
                row_gap: px(6),
                border: UiRect::all(px(1)),
                border_radius: theme::radius(),
                display: Display::None,
                ..default()
            },
            BackgroundColor(Color::srgba(0.08, 0.04, 0.05, 0.92)),
            BorderColor::all(Color::srgba(0.92, 0.28, 0.24, 0.85)),
            GlobalZIndex(102),
        ))
        .with_children(|boss| {
            boss.spawn((
                BossBarTitle,
                Text::new(""),
                TextFont::from_font_size(14.0),
                TextColor(Color::srgb(1.0, 0.86, 0.72)),
            ));
            boss.spawn((
                Node {
                    width: percent(100),
                    height: px(12),
                    border_radius: BorderRadius::MAX,
                    overflow: Overflow::clip(),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.18, 0.06, 0.07, 0.95)),
            ))
            .with_child((
                BossBarFill,
                Node {
                    width: percent(100),
                    height: percent(100),
                    border_radius: BorderRadius::MAX,
                    ..default()
                },
                BackgroundColor(Color::srgb(0.88, 0.16, 0.18)),
            ));
        });

    // Bottom-center Hero Signature Skill cooldown bar
    commands
        .spawn((
            SkillBarRoot,
            Node {
                position_type: PositionType::Absolute,
                bottom: px(20),
                left: percent(50),
                margin: UiRect::left(px(-145)),
                width: px(290),
                padding: UiRect::axes(px(14), px(8)),
                flex_direction: FlexDirection::Column,
                row_gap: px(5),
                border: UiRect::all(px(1)),
                border_radius: theme::radius(),
                display: Display::None,
                ..default()
            },
            BackgroundColor(Color::srgba(0.05, 0.06, 0.08, 0.88)),
            BorderColor::all(Color::srgba(0.84, 0.66, 0.36, 0.65)),
            GlobalZIndex(101),
        ))
        .with_children(|bar| {
            bar.spawn((
                SkillBarLabel,
                Text::new(""),
                TextFont::from_font_size(13.0),
                TextColor(theme::ink()),
            ));
            bar.spawn((
                Node {
                    width: percent(100),
                    height: px(7),
                    border_radius: BorderRadius::MAX,
                    overflow: Overflow::clip(),
                    ..default()
                },
                BackgroundColor(theme::track()),
            ))
            .with_child((
                SkillBarFill,
                Node {
                    width: percent(100),
                    height: percent(100),
                    border_radius: BorderRadius::MAX,
                    ..default()
                },
                BackgroundColor(Color::srgb(0.95, 0.76, 0.32)),
            ));
        });
}

#[allow(clippy::type_complexity)]
fn update_boss_bar(
    state: Res<State<GameState>>,
    profile: Res<Profile>,
    bosses: Query<&Health, With<Boss>>,
    mut roots: Query<(&mut Node, &mut BorderColor), With<BossBarRoot>>,
    mut titles: Query<&mut Text, With<BossBarTitle>>,
    mut fills: Query<(&mut Node, &mut BackgroundColor), (With<BossBarFill>, Without<BossBarRoot>)>,
) {
    let boss_hp = (*state.get() == GameState::Playing)
        .then(|| bosses.iter().next())
        .flatten();
    let Some(hp) = boss_hp else {
        for (mut node, _) in &mut roots {
            if node.display != Display::None {
                node.display = Display::None;
            }
        }
        return;
    };

    let ratio = (hp.current / hp.max.max(1.0)).clamp(0.0, 1.0);
    let enraged = ratio < 0.40;
    let lang = profile.data().language;
    let label = match (lang, enraged) {
        (Language::Chinese, true) => format!(
            "【狂暴】暗夜领主   {:.0} / {:.0} ({:.0}%)",
            hp.current.ceil(),
            hp.max.ceil(),
            ratio * 100.0
        ),
        (Language::Chinese, false) => format!(
            "暗夜领主   {:.0} / {:.0} ({:.0}%)",
            hp.current.ceil(),
            hp.max.ceil(),
            ratio * 100.0
        ),
        (Language::English, true) => format!(
            "[ENRAGED] NIGHTFALL WARDEN   {:.0} / {:.0} ({:.0}%)",
            hp.current.ceil(),
            hp.max.ceil(),
            ratio * 100.0
        ),
        (Language::English, false) => format!(
            "NIGHTFALL WARDEN   {:.0} / {:.0} ({:.0}%)",
            hp.current.ceil(),
            hp.max.ceil(),
            ratio * 100.0
        ),
    };

    for (mut node, mut border) in &mut roots {
        if node.display != Display::Flex {
            node.display = Display::Flex;
        }
        *border = BorderColor::all(if enraged {
            Color::srgba(1.0, 0.52, 0.16, 0.95)
        } else {
            Color::srgba(0.92, 0.28, 0.24, 0.85)
        });
    }
    for mut text in &mut titles {
        if text.0 != label {
            text.0 = label.clone();
        }
    }
    for (mut node, mut bg) in &mut fills {
        node.width = percent(ratio * 100.0);
        bg.0 = if enraged {
            Color::srgb(1.0, 0.42, 0.14)
        } else {
            Color::srgb(0.88, 0.16, 0.18)
        };
    }
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn update_skill_bar(
    state: Res<State<GameState>>,
    profile: Res<Profile>,
    kit: Res<RunKit>,
    config: Res<crate::game::GameplayConfig>,
    overdrive: Res<survivors_gameplay::skills::Overdrive>,
    players: Query<&UniqueState, With<Player>>,
    mut roots: Query<(&mut Node, &mut BorderColor), With<SkillBarRoot>>,
    mut labels: Query<&mut Text, With<SkillBarLabel>>,
    mut fills: Query<(&mut Node, &mut BackgroundColor), (With<SkillBarFill>, Without<SkillBarRoot>)>,
) {
    let unique = (*state.get() == GameState::Playing)
        .then(|| players.single().ok())
        .flatten();
    let Some(unique) = unique else {
        for (mut node, _) in &mut roots {
            if node.display != Display::None {
                node.display = Display::None;
            }
        }
        return;
    };

    let lang = profile.data().language;
    let loadout = kit.loadout.as_ref().map_or("survivor", |id| id.as_str());
    let name = heroes::hero_skill_name(lang, loadout);
    let max_charges = unique.dodge_max.max(1);
    let ready = unique.dodge_charges > 0;
    let interval = config.player.dodge_recharge.max(0.5);
    let progress = if unique.dodge_charges >= max_charges {
        1.0
    } else {
        (1.0 - (unique.dodge_recharge / interval)).clamp(0.0, 1.0)
    };

    let status = if ready {
        if lang == Language::Chinese { "就绪" } else { "READY" }
    } else if lang == Language::Chinese {
        "充能中"
    } else {
        "RECHARGING"
    };
    let od_pct = (overdrive.energy.clamp(0.0, 1.0) * 100.0).round() as u32;
    let od_tag = if overdrive.ready() {
        if lang == Language::Chinese { " [Q]过载就绪!".to_owned() } else { " [Q]OD READY!".to_owned() }
    } else if lang == Language::Chinese {
        format!(" [Q]过载 {od_pct}%")
    } else {
        format!(" [Q]OD {od_pct}%")
    };
    let label = format!(
        "[Space] {name} {}/{max_charges} · {status}  |{od_tag}",
        unique.dodge_charges
    );
    let accent = match loadout {
        "runner" => Color::srgb(0.32, 0.90, 1.0),
        "medic" => Color::srgb(0.32, 0.98, 0.58),
        "breaker" => Color::srgb(1.0, 0.48, 0.16),
        "warden" => Color::srgb(1.0, 0.78, 0.28),
        "ghost" => Color::srgb(0.78, 0.40, 1.0),
        "necromancer" => Color::srgb(0.24, 1.0, 0.78),
        "artificer" => Color::srgb(1.0, 0.74, 0.24),
        _ => Color::srgb(0.42, 0.88, 1.0),
    };

    for (mut node, mut border) in &mut roots {
        if node.display != Display::Flex {
            node.display = Display::Flex;
        }
        *border = BorderColor::all(if ready {
            accent.with_alpha(0.9)
        } else {
            theme::border()
        });
    }
    for mut text in &mut labels {
        if text.0 != label {
            text.0 = label.clone();
        }
    }
    for (mut node, mut bg) in &mut fills {
        node.width = percent(progress * 100.0);
        bg.0 = if ready { accent } else { accent.with_alpha(0.45) };
    }
}
