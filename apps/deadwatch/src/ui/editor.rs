use crate::{
    app_state::GameState,
    game::{
        GameplayConfig, WeaponCatalog,
        authoring::{Content, stage_draft},
        configuration::PendingConfig,
    },
};
use bevy::prelude::*;
use serde_json::Value;

pub(super) struct EditorPlugin;
impl Plugin for EditorPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Draft>()
            .add_systems(Startup, setup)
            .add_systems(Update, (handle, update).chain());
    }
}
#[derive(Resource, Default)]
struct Draft {
    content: Option<Content>,
    weapon: usize,
    level: usize,
    error: String,
}
#[derive(Component, Clone, Copy)]
enum Edit {
    Open,
    Close,
    Weapon(i32),
    Level(i32),
    Value(usize, f64),
    Apply,
    Export,
}
#[derive(Component)]
struct EditorPanel;
#[derive(Component)]
struct Row(usize);
#[derive(Component)]
struct Summary;

pub(super) fn launcher(parent: &mut ChildSpawnerCommands) {
    button(parent, Edit::Open, "Content");
}
fn button(parent: &mut ChildSpawnerCommands, edit: Edit, label: &str) {
    parent
        .spawn((
            Button,
            edit,
            Node {
                min_width: px(34),
                min_height: px(32),
                padding: UiRect::axes(px(10), px(5)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(Color::srgb(0.12, 0.2, 0.17)),
        ))
        .with_child((
            Text::new(label),
            TextFont {
                font_size: FontSize::Px(14.0),
                ..default()
            },
        ));
}
fn setup(mut commands: Commands) {
    commands
        .spawn((
            EditorPanel,
            GlobalZIndex(400),
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                display: Display::None,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.025, 0.035, 0.03, 0.98)),
        ))
        .with_children(|root| {
            root.spawn(Node {
                width: px(640),
                max_width: percent(94),
                max_height: percent(94),
                overflow: Overflow::scroll_y(),
                padding: UiRect::all(px(16)),
                row_gap: px(8),
                flex_direction: FlexDirection::Column,
                ..default()
            })
            .with_children(|panel| {
                panel.spawn((
                    Text::new("CONTENT"),
                    TextFont {
                        font_size: FontSize::Px(20.0),
                        ..default()
                    },
                ));
                panel.spawn((
                    Summary,
                    Text::new(""),
                    TextFont {
                        font_size: FontSize::Px(14.0),
                        ..default()
                    },
                ));
                panel
                    .spawn(Node {
                        column_gap: px(8),
                        ..default()
                    })
                    .with_children(|row| {
                        button(row, Edit::Weapon(-1), "< Weapon");
                        button(row, Edit::Weapon(1), "Weapon >");
                        button(row, Edit::Level(-1), "< Level");
                        button(row, Edit::Level(1), "Level >");
                    });
                for index in 0..8 {
                    panel
                        .spawn(Node {
                            column_gap: px(8),
                            align_items: AlignItems::Center,
                            ..default()
                        })
                        .with_children(|row| {
                            row.spawn((
                                Row(index),
                                Text::new(""),
                                TextFont {
                                    font_size: FontSize::Px(14.0),
                                    ..default()
                                },
                                Node {
                                    flex_grow: 1.0,
                                    ..default()
                                },
                            ));
                            button(row, Edit::Value(index, -1.0), "-");
                            button(row, Edit::Value(index, 1.0), "+");
                        });
                }
                panel
                    .spawn(Node {
                        column_gap: px(8),
                        ..default()
                    })
                    .with_children(|row| {
                        button(row, Edit::Apply, "Apply");
                        button(row, Edit::Export, "Export");
                        button(row, Edit::Close, "Back");
                    });
            });
        });
}
fn field(row: usize, weapon: usize, level: usize) -> (&'static str, String, f64, bool) {
    let prefix = format!("/weapons/weapons/{weapon}/levels/{level}");
    match row {
        0 => ("Damage", format!("{prefix}/damage"), 1.0, false),
        1 => ("Cooldown", format!("{prefix}/cooldown"), 0.05, false),
        2 => ("Count", format!("{prefix}/count"), 1.0, true),
        3 => ("Waves", "/gameplay/waves/count".into(), 1.0, true),
        4 => (
            "Wave duration",
            "/gameplay/waves/duration".into(),
            5.0,
            false,
        ),
        5 => (
            "Healing drop 1/N",
            "/gameplay/pickup/heal_drop_frequency".into(),
            1.0,
            true,
        ),
        6 => (
            "Healing amount",
            "/gameplay/pickup/heal_amount".into(),
            1.0,
            false,
        ),
        _ => (
            "Enemy budget",
            "/gameplay/spawning/max_enemies".into(),
            10.0,
            true,
        ),
    }
}
fn handle(
    interactions: Query<(&Interaction, &Edit), Changed<Interaction>>,
    mut draft: ResMut<Draft>,
    gameplay: Res<GameplayConfig>,
    weapons: Res<WeaponCatalog>,
    framework: Res<crate::game::framework::FrameworkConfig>,
    mut pending: ResMut<PendingConfig>,
    state: Res<State<GameState>>,
) {
    if !state.get().permits_profile_changes() {
        draft.content = None;
        return;
    }
    for (interaction, edit) in &interactions {
        if *interaction != Interaction::Pressed {
            continue;
        }
        if matches!(edit, Edit::Open) {
            *draft = Draft {
                content: Some(Content {
                    gameplay: gameplay.clone(),
                    weapons: weapons.clone(),
                    framework: framework.clone(),
                }),
                ..default()
            };
            continue;
        }
        let Some(content) = &draft.content else {
            continue;
        };
        match *edit {
            Edit::Open => {}
            Edit::Close => draft.content = None,
            Edit::Weapon(step) => {
                let count = content.weapons.weapons.len();
                if count > 0 {
                    draft.weapon = (draft.weapon as i32 + step).rem_euclid(count as i32) as usize;
                    draft.level = 0;
                }
            }
            Edit::Level(step) => {
                let levels = content
                    .weapons
                    .weapons
                    .get(draft.weapon)
                    .map_or(0, |weapon| weapon.levels.len());
                if levels > 0 {
                    draft.level = (draft.level as i32 + step).rem_euclid(levels as i32) as usize;
                }
            }
            Edit::Value(row, delta) => {
                let (_, path, step, integer) = field(row, draft.weapon, draft.level);
                let Ok(document) = serde_json::to_value(content) else {
                    draft.error = "Failed to serialize draft content".into();
                    return;
                };
                let previous = document
                    .pointer(&path)
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0);
                let next = previous + delta * step;
                let value = if integer {
                    Value::from(next.max(0.0) as u64)
                } else {
                    Value::from(next)
                };
                if let Some(target) = draft.content.as_mut() {
                    draft.error = target.edit(&path, value).err().unwrap_or_default();
                }
            }
            Edit::Apply => {
                draft.error = stage_draft(content.clone(), &mut pending)
                    .err()
                    .unwrap_or_else(|| "NEXT RUN: QUEUED".into());
            }
            Edit::Export => {
                let result = directories::ProjectDirs::from("org", "survivors", "bevy-rouge")
                    .ok_or("Profile directory unavailable".to_owned())
                    .and_then(|dirs| {
                        let root = dirs.data_local_dir().join("exports");
                        std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
                        let stamp = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map_err(|e| e.to_string())?
                            .as_millis();
                        let path = root.join(format!("content-{stamp}"));
                        content.export_new(&path).map_err(|e| e.to_string())?;
                        Ok(path)
                    });
                draft.error =
                    result.map_or_else(|e| e, |path| format!("EXPORTED: {}", path.display()));
            }
        }
    }
}
fn update(
    draft: Res<Draft>,
    mut panels: Query<&mut Node, With<EditorPanel>>,
    mut labels: Query<(&mut Text, Option<&Row>, Option<&Summary>)>,
) {
    for mut panel in &mut panels {
        panel.display = if draft.content.is_some() {
            Display::Flex
        } else {
            Display::None
        };
    }
    let Some(content) = &draft.content else {
        return;
    };
    if !draft.is_changed() {
        return;
    }
    let Ok(document) = serde_json::to_value(content) else {
        return;
    };
    for (mut text, row, summary) in &mut labels {
        if let Some(row) = row {
            let (name, path, _, _) = field(row.0, draft.weapon, draft.level);
            let formatted = document
                .pointer(&path)
                .map_or_else(|| "N/A".to_string(), ToString::to_string);
            text.0 = format!("{name}: {formatted}");
        } else if summary.is_some() {
            let Some(weapon) = content.weapons.weapons.get(draft.weapon) else {
                text.0 = draft.error.clone();
                continue;
            };
            let Some(stats) = weapon.levels.get(draft.level) else {
                text.0 = draft.error.clone();
                continue;
            };
            let cooldown = stats.cooldown.max(f32::EPSILON);
            text.0 = format!(
                "{}   LV {}   |   nominal DPS {:.1}\n{}",
                weapon.name,
                draft.level + 1,
                stats.damage * stats.count as f32 / cooldown,
                draft.error
            );
        }
    }
}
