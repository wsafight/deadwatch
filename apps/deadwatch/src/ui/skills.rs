use super::i18n::{UiText, t};
use super::names;
use super::theme;
use crate::{
    app_state::GameState,
    game::{Player, PlayerBuild, profile::Profile},
};
use bevy::prelude::*;
use survivors_gameplay::skills::{Barrier, SkillBook};

pub(super) struct SkillHudPlugin;
impl Plugin for SkillHudPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup).add_systems(Update, update);
    }
}
#[derive(Component)]
struct SkillHud;
#[derive(Component)]
struct Label(usize);
#[derive(Component)]
struct Fill(usize);
fn setup(mut commands: Commands) {
    commands
        .spawn((
            SkillHud,
            GlobalZIndex(100),
            Node {
                position_type: PositionType::Absolute,
                left: px(20),
                right: px(20),
                bottom: px(104),
                height: px(58),
                column_gap: px(10),
                display: Display::None,
                ..default()
            },
        ))
        .with_children(|row| {
            for index in 0..4 {
                row.spawn((
                    Node {
                        flex_grow: 1.0,
                        flex_basis: px(0),
                        min_width: px(0),
                        padding: UiRect::axes(px(10), px(8)),
                        flex_direction: FlexDirection::Column,
                        justify_content: JustifyContent::SpaceBetween,
                        border: UiRect::all(px(1)),
                        border_radius: theme::radius(),
                        ..default()
                    },
                    BackgroundColor(theme::surface()),
                    BorderColor::all(theme::border()),
                ))
                .with_children(|slot| {
                    slot.spawn((
                        Label(index),
                        Text::new(""),
                        TextFont {
                            font_size: FontSize::Px(11.0),
                            ..default()
                        },
                        TextColor(theme::ink()),
                    ));
                    slot.spawn((
                        Node {
                            height: px(4),
                            width: percent(100),
                            border_radius: BorderRadius::MAX,
                            ..default()
                        },
                        BackgroundColor(theme::track()),
                    ))
                    .with_child((
                        Fill(index),
                        Node {
                            width: percent(0),
                            height: percent(100),
                            ..default()
                        },
                        BackgroundColor(theme::xp()),
                    ));
                });
            }
        });
}
#[allow(clippy::too_many_arguments)]
fn update(
    time: Res<Time>,
    state: Res<State<GameState>>,
    build: Res<PlayerBuild>,
    profile: Res<Profile>,
    players: Query<(&SkillBook, &Barrier), With<Player>>,
    mut roots: Query<&mut Node, (With<SkillHud>, Without<Fill>)>,
    mut labels: Query<(&Label, &mut Text, &mut TextColor)>,
    mut fills: Query<(&Fill, &mut Node), Without<SkillHud>>,
    mut elapsed: Local<f32>,
) {
    for mut root in &mut roots {
        root.display = if *state.get() == GameState::Menu
            || players.is_empty()
            || build.skills.skills.is_empty()
        {
            Display::None
        } else {
            Display::Flex
        };
    }
    *elapsed += time.delta_secs();
    if *elapsed < 0.1 && !build.is_changed() {
        return;
    }
    *elapsed = 0.0;
    let language = profile.data().language;
    let player = players.single().ok();
    let slots = player.map(|(book, _)| book.slots()).unwrap_or(&[]);
    for (label, mut text, mut color) in &mut labels {
        let slot = slots.get(label.0);
        color.0 = if slot.is_some() {
            theme::xp()
        } else {
            theme::faint()
        };
        text.0 = slot.map_or_else(
            || t(language, UiText::Locked).into(),
            |s| {
                let name_id = s
                    .evolution
                    .as_ref()
                    .map(|id| id.as_str())
                    .unwrap_or(s.id.as_str());
                let mut name = names::item_name(language, name_id, &s.name);
                if let Some(augment) = &s.augment {
                    name.push_str(" · ");
                    name.push_str(&names::item_name(
                        language,
                        augment.as_str(),
                        augment.as_str(),
                    ));
                }
                if !s.level.effect.is_offensive() {
                    let shield = player.map_or(0.0, |(_, b)| b.current());
                    format!(
                        "{} {} {}   {:.0} HP\n{} {:.1}s",
                        name,
                        t(language, UiText::Level),
                        s.rank,
                        shield,
                        t(language, UiText::Refill),
                        s.remaining()
                    )
                } else {
                    format!(
                        "{} {} {}\n{:.1}s",
                        name,
                        t(language, UiText::Level),
                        s.rank,
                        s.remaining()
                    )
                }
            },
        );
    }
    for (fill, mut node) in &mut fills {
        let slot = slots.get(fill.0);
        node.width = percent(slot.map_or(0.0, |s| {
            100.0 * (1.0 - s.remaining() / s.level.cooldown).clamp(0.0, 1.0)
        }));
    }
}
