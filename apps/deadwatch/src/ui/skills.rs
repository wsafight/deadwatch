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
struct SlotRoot(usize);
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
                left: px(14),
                bottom: px(86),
                width: px(54),
                flex_direction: FlexDirection::Column,
                row_gap: px(6),
                display: Display::None,
                ..default()
            },
        ))
        .with_children(|column| {
            for index in 0..4 {
                column
                    .spawn((
                        SlotRoot(index),
                        Node {
                            width: px(54),
                            height: px(48),
                            padding: UiRect::all(px(6)),
                            flex_direction: FlexDirection::Column,
                            justify_content: JustifyContent::SpaceBetween,
                            border: UiRect::all(px(1)),
                            border_radius: theme::radius(),
                            display: Display::None,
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
                                font_size: FontSize::Px(10.0),
                                ..default()
                            },
                            TextColor(theme::ink()),
                        ));
                        slot.spawn((
                            Node {
                                height: px(3),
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
type SkillRootFilter = (With<SkillHud>, Without<Fill>, Without<SlotRoot>);
type SkillCardFilter = (Without<SkillHud>, Without<Fill>);
type SkillFillFilter = (Without<SkillHud>, Without<SlotRoot>);

#[allow(clippy::too_many_arguments)]
fn update(
    time: Res<Time>,
    state: Res<State<GameState>>,
    build: Res<PlayerBuild>,
    profile: Res<Profile>,
    players: Query<(&SkillBook, &Barrier), With<Player>>,
    mut roots: Query<&mut Node, SkillRootFilter>,
    mut cards: Query<(&SlotRoot, &mut Node), SkillCardFilter>,
    mut labels: Query<(&Label, &mut Text, &mut TextColor)>,
    mut fills: Query<(&Fill, &mut Node), SkillFillFilter>,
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
    for (root, mut node) in &mut cards {
        node.display = if slots.get(root.0).is_some() {
            Display::Flex
        } else {
            Display::None
        };
    }
    for (label, mut text, mut color) in &mut labels {
        let slot = slots.get(label.0);
        color.0 = if slot.is_some() {
            theme::xp()
        } else {
            theme::faint()
        };
        let next = slot.map_or_else(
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
                    format!("{name}\nLv{}  {shield:.0}", s.rank)
                } else {
                    format!("{name}\nLv{}", s.rank)
                }
            },
        );
        theme::sync_text(&mut text, next);
    }
    for (fill, mut node) in &mut fills {
        let slot = slots.get(fill.0);
        node.width = percent(slot.map_or(0.0, |s| {
            100.0 * (1.0 - s.remaining() / s.level.cooldown).clamp(0.0, 1.0)
        }));
    }
}
