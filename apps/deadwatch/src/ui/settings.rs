use crate::{
    app_state::GameState,
    game::{
        framework::FrameworkConfig,
        input::{Action, InputEditing},
        profile::{PreferenceRequest, Profile},
    },
};
use bevy::prelude::*;
use survivors_gameplay::{
    content::ContentId,
    metagame::{MetaRequest, MetaView, Requirement},
};
mod layout;
pub(super) use layout::{setup, tabs};
#[derive(Resource, Default, Clone, Copy, PartialEq, Eq)]
pub(super) enum CampTab {
    #[default]
    Training,
    Missions,
    Settings,
}

#[derive(Resource, Default)]
pub(super) struct SettingsOpen(pub bool);
#[derive(Component)]
pub(super) struct SettingsPanel;
#[derive(Component, Clone)]
pub(super) enum Setting {
    Open,
    Close,
    Sound,
    Save,
    Tab(CampTab),
    Claim(ContentId),
    Loadout(ContentId),
    Upgrade(ContentId),
    Bind(Action),
    Reset,
}
#[derive(Component)]
pub(super) struct SettingLabel(Setting);
#[derive(Component)]
pub(super) struct ProfileSummary;
#[derive(Component)]
pub(super) struct SettingsTitle;

pub(super) fn launcher(parent: &mut ChildSpawnerCommands) {
    button(parent, Setting::Open, "Camp / Profile");
}
fn button(parent: &mut ChildSpawnerCommands, action: Setting, text: &str) {
    parent
        .spawn((
            Button,
            action.clone(),
            Node {
                min_height: px(if matches!(action, Setting::Claim(_)) {
                    58
                } else {
                    32
                }),
                width: percent(100),
                padding: UiRect::axes(px(12), px(6)),
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgb(0.11, 0.15, 0.14)),
        ))
        .with_child((
            Text::new(text),
            TextFont {
                font_size: FontSize::Px(14.0),
                ..default()
            },
            SettingLabel(action),
        ));
}
#[allow(clippy::too_many_arguments)]
pub(super) fn update(
    state: Res<State<GameState>>,
    mut open: ResMut<SettingsOpen>,
    profile: Res<Profile>,
    config: Res<FrameworkConfig>,
    view: Res<MetaView>,
    mut editing: ResMut<InputEditing>,
    mut panels: Query<&mut Node, With<SettingsPanel>>,
    mut labels: Query<(&mut Text, Option<&SettingLabel>, Option<&ProfileSummary>)>,
) {
    if !state.get().permits_profile_changes() {
        open.0 = false;
        editing.0 = None;
    }
    for mut panel in &mut panels {
        panel.display = if open.0 { Display::Flex } else { Display::None };
    }
    if !open.0 {
        return;
    }
    let data = profile.data();
    for (mut text, label, summary) in &mut labels {
        let value = if summary.is_some() {
            format!(
                "{} credits   |   {} runs   |   {} wins\n{}{}\n{}",
                view.credits,
                view.counters
                    .get(&config.metagame.rewards.run_counter)
                    .copied()
                    .unwrap_or(0),
                view.counters
                    .get(&config.metagame.rewards.victory_counter)
                    .copied()
                    .unwrap_or(0),
                if profile.writable() {
                    ""
                } else {
                    "READ-ONLY: "
                },
                profile.error().unwrap_or(if profile.saves() > 0 {
                    "Profile saved"
                } else {
                    "Profile loaded"
                }),
                profile
                    .path()
                    .map_or(String::new(), |p| p.display().to_string())
            )
        } else if let Some(label) = label {
            match &label.0 {
                Setting::Loadout(id) => view.loadouts.get(id).map_or_else(String::new, |d| {
                    format!(
                        "{} {}{}",
                        if &view.selected == id { "(*)" } else { "( )" },
                        d.name,
                        if d.unlocked {
                            String::new()
                        } else {
                            format!(" [{}]", requirement_label(&d.requirement))
                        }
                    )
                }),
                Setting::Upgrade(id) => view.upgrades.get(id).map_or_else(String::new, |u| {
                    format!(
                        "{} {} / {}  {}",
                        u.name,
                        u.rank,
                        u.max_rank,
                        if !u.unlocked {
                            "LOCKED".into()
                        } else {
                            u.next_cost.map_or("MAX".into(), |cost| {
                                format!(
                                    "[{cost}]{}",
                                    if u.affordable { "" } else { " - need credits" }
                                )
                            })
                        }
                    )
                }),
                Setting::Claim(id) => config
                    .quests
                    .quests
                    .iter()
                    .find(|q| &q.id == id)
                    .map_or_else(String::new, |quest| {
                        use survivors_gameplay::quests::QuestState;
                        let stages = quest.resolved_stages();
                        let done = data.quests.completed_stages(quest) as usize;
                        let status = match data.quests.state(quest, &data.progress) {
                            QuestState::Active => "IN PROGRESS",
                            QuestState::Ready => "CLAIM",
                            QuestState::Claimed => "CLAIMED",
                        };
                        let current = stages.get(done).or_else(|| stages.last());
                        let credits = current.map(|s| s.credits).unwrap_or(quest.credits);
                        let progress = current
                            .map(|stage| match &stage.requirement {
                                Requirement::Counter { id, at_least } => format!(
                                    "{} / {}",
                                    data.progress.counter(id.as_str()).min(*at_least),
                                    at_least
                                ),
                                _ => String::new(),
                            })
                            .unwrap_or_default();
                        let stage = if stages.len() > 1 {
                            format!("  {}/{}", done.min(stages.len()), stages.len())
                        } else {
                            String::new()
                        };
                        format!(
                            "{}{stage}   +{credits} credits   [{}]\n{}   {}",
                            quest.name, status, quest.description, progress
                        )
                    }),
                Setting::Sound => format!("[{}] Sound", if data.sound { "x" } else { " " }),
                Setting::Bind(action) => {
                    let keys = data
                        .bindings
                        .bindings
                        .iter()
                        .find(|b| b.action == *action)
                        .map(|b| {
                            b.keys
                                .iter()
                                .map(|key| format!("{key:?}"))
                                .collect::<Vec<_>>()
                                .join(" / ")
                        })
                        .unwrap_or_else(|| "Unbound".into());
                    if editing.0 == Some(*action) {
                        format!("{action:?}: ...")
                    } else {
                        format!("{action:?}: {keys}")
                    }
                }
                _ => continue,
            }
        } else {
            continue;
        };
        if text.0 != value {
            text.0 = value;
        }
    }
}

fn requirement_label(requirement: &Requirement) -> String {
    match requirement {
        Requirement::Always => String::new(),
        Requirement::Counter { id, at_least } => format!("{id} {at_least}"),
        Requirement::Rank { id, at_least } => format!("{id} rank {at_least}"),
        Requirement::All(items) => items
            .iter()
            .map(requirement_label)
            .collect::<Vec<_>>()
            .join(" + "),
        Requirement::Any(items) => items
            .iter()
            .map(requirement_label)
            .collect::<Vec<_>>()
            .join(" / "),
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn handle(
    interactions: Query<(&Interaction, &Setting), Changed<Interaction>>,
    mut open: ResMut<SettingsOpen>,
    mut requests: MessageWriter<MetaRequest>,
    mut preferences: MessageWriter<PreferenceRequest>,
    mut quests: MessageWriter<survivors_gameplay::quests::ClaimQuest>,
    mut tab: ResMut<CampTab>,
    mut editing: ResMut<InputEditing>,
    keys: Res<ButtonInput<KeyCode>>,
    state: Res<State<GameState>>,
) {
    if !state.get().permits_profile_changes() {
        return;
    }
    if keys.just_pressed(KeyCode::F2) && editing.0.is_none() {
        open.0 = !open.0;
    }
    if open.0 && editing.0.is_none() && keys.just_pressed(KeyCode::Escape) {
        open.0 = false;
    }
    if open.0 && editing.0.is_none() && keys.just_pressed(KeyCode::Tab) {
        *tab = match *tab {
            CampTab::Training => CampTab::Missions,
            CampTab::Missions => CampTab::Settings,
            CampTab::Settings => CampTab::Training,
        };
    }
    if open.0
        && let Some(action) = editing.0
    {
        if keys.just_pressed(KeyCode::Escape) {
            editing.0 = None;
        } else if let Some(key) = keys.get_just_pressed().min().copied() {
            preferences.write(PreferenceRequest::Rebind(action, key));
            editing.0 = None;
        }
    }
    for (interaction, action) in &interactions {
        if *interaction != Interaction::Pressed {
            continue;
        }
        if !open.0 && !matches!(action, Setting::Open) {
            continue;
        }
        match action {
            Setting::Tab(next) => {
                *tab = *next;
                editing.0 = None;
            }
            Setting::Open => {
                open.0 = true;
            }
            Setting::Close => {
                open.0 = false;
                editing.0 = None;
            }
            Setting::Bind(action) => {
                editing.0 = Some(*action);
            }
            Setting::Reset => {
                preferences.write(PreferenceRequest::ResetBindings);
                editing.0 = None;
            }
            Setting::Sound => {
                preferences.write(PreferenceRequest::ToggleSound);
            }
            Setting::Save => {
                preferences.write(PreferenceRequest::Save);
            }
            Setting::Claim(id) => {
                quests.write(survivors_gameplay::quests::ClaimQuest(id.clone()));
            }
            Setting::Loadout(id) => {
                requests.write(MetaRequest::Select(id.clone()));
            }
            Setting::Upgrade(id) => {
                requests.write(MetaRequest::Purchase(id.clone()));
            }
        }
    }
}
