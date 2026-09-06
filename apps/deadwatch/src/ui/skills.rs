use crate::{
    app_state::GameState,
    game::{Player, PlayerBuild},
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
                left: px(18),
                right: px(18),
                bottom: px(92),
                height: px(44),
                column_gap: px(8),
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
                        padding: UiRect::axes(px(8), px(4)),
                        flex_direction: FlexDirection::Column,
                        justify_content: JustifyContent::SpaceBetween,
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.025, 0.03, 0.033, 0.82)),
                ))
                .with_children(|slot| {
                    slot.spawn((
                        Label(index),
                        Text::new(""),
                        TextFont {
                            font_size: FontSize::Px(11.0),
                            ..default()
                        },
                        TextColor(Color::srgb(0.78, 0.85, 0.88)),
                    ));
                    slot.spawn((
                        Node {
                            height: px(3),
                            width: percent(100),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.15, 0.18, 0.17)),
                    ))
                    .with_child((
                        Fill(index),
                        Node {
                            width: percent(0),
                            height: percent(100),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.35, 0.8, 1.0)),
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
    players: Query<(&SkillBook, &Barrier), With<Player>>,
    mut roots: Query<&mut Node, (With<SkillHud>, Without<Fill>)>,
    mut labels: Query<(&Label, &mut Text)>,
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
    let player = players.single().ok();
    for (label, mut text) in &mut labels {
        let Some(def) = build.skills.skills.get(label.0) else {
            text.0.clear();
            continue;
        };
        let slot = player.and_then(|(book, _)| book.slots().iter().find(|s| s.id == def.id));
        text.0 = slot.map_or_else(
            || format!("{}\nLOCKED", def.name),
            |s| {
                if !s.level.effect.is_offensive() {
                    let shield = player.map_or(0.0, |(_, b)| b.current());
                    format!(
                        "{} L{}   {:.0} HP\nREFILL {:.1}s",
                        s.name,
                        s.rank,
                        shield,
                        s.remaining()
                    )
                } else {
                    format!("{} L{}\n{:.1}s", s.name, s.rank, s.remaining())
                }
            },
        );
    }
    for (fill, mut node) in &mut fills {
        let slot =
            build.skills.skills.get(fill.0).and_then(|def| {
                player.and_then(|(b, _)| b.slots().iter().find(|s| s.id == def.id))
            });
        node.width = percent(slot.map_or(0.0, |s| {
            100.0 * (1.0 - s.remaining() / s.level.cooldown).clamp(0.0, 1.0)
        }));
    }
}
