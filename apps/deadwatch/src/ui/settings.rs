use super::i18n::{UiText, language_name, t};
use super::theme;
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
    Language,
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
                    40
                }),
                width: percent(100),
                padding: UiRect::axes(px(14), px(8)),
                align_items: AlignItems::Center,
                border: UiRect::all(px(1)),
                border_radius: theme::radius(),
                ..default()
            },
            BackgroundColor(theme::surface()),
            BorderColor::all(theme::border()),
        ))
        .with_child((
            Text::new(text),
            TextFont {
                font_size: FontSize::Px(14.0),
                ..default()
            },
            TextColor(theme::ink()),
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
    let language = data.language;
    for (mut text, label, summary) in &mut labels {
        let value = if summary.is_some() {
            let status = if profile.writable() {
                profile
                    .error()
                    .unwrap_or(if profile.saves() > 0 {
                        t(language, UiText::ProfileSaved)
                    } else {
                        t(language, UiText::ProfileLoaded)
                    })
                    .to_owned()
            } else {
                format!(
                    "{}: {}",
                    t(language, UiText::ReadOnly),
                    profile.error().unwrap_or(t(language, UiText::Unavailable))
                )
            };
            let location = profile.path().map_or_else(
                || t(language, UiText::BrowserStorage).to_owned(),
                |path| path.display().to_string(),
            );
            format!(
                "{} {}   |   {} {}   |   {} {}\n{}\n{}",
                view.credits,
                t(language, UiText::Credits),
                view.counters
                    .get(&config.metagame.rewards.run_counter)
                    .copied()
                    .unwrap_or(0),
                t(language, UiText::Runs),
                view.counters
                    .get(&config.metagame.rewards.victory_counter)
                    .copied()
                    .unwrap_or(0),
                t(language, UiText::Wins),
                status,
                location,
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
                            t(language, UiText::Locked).into()
                        } else {
                            u.next_cost.map_or(t(language, UiText::Max).into(), |cost| {
                                format!(
                                    "[{cost}] {}",
                                    if u.affordable {
                                        ""
                                    } else {
                                        t(language, UiText::NeedCredits)
                                    }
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
                            QuestState::Active => t(language, UiText::InProgress),
                            QuestState::Ready => t(language, UiText::Claim),
                            QuestState::Claimed => t(language, UiText::Claimed),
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
                            "{}{stage}   +{credits} {}   [{}]\n{}   {}",
                            quest.name,
                            t(language, UiText::Credits),
                            status,
                            quest.description,
                            progress
                        )
                    }),
                Setting::Open => t(language, UiText::CampProfile).into(),
                Setting::Close => t(language, UiText::Back).into(),
                Setting::Save => t(language, UiText::SaveProfile).into(),
                Setting::Reset => t(language, UiText::ResetBindings).into(),
                Setting::Tab(CampTab::Training) => t(language, UiText::Training).into(),
                Setting::Tab(CampTab::Missions) => t(language, UiText::Missions).into(),
                Setting::Tab(CampTab::Settings) => t(language, UiText::Settings).into(),
                Setting::Sound => format!(
                    "{}   {}",
                    t(language, UiText::Sound),
                    t(language, if data.sound { UiText::On } else { UiText::Off })
                ),
                Setting::Language => format!(
                    "{}   {}",
                    t(language, UiText::Language),
                    language_name(language)
                ),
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
                    let action_name = action_name(language, *action);
                    if editing.0 == Some(*action) {
                        format!("{action_name}: ...")
                    } else {
                        format!("{action_name}: {keys}")
                    }
                }
            }
        } else {
            continue;
        };
        if text.0 != value {
            text.0 = value;
        }
    }
}

fn action_name(language: crate::game::profile::Language, action: Action) -> &'static str {
    use crate::game::profile::Language;
    match (language, action) {
        (Language::English, Action::Up) => "Move up",
        (Language::Chinese, Action::Up) => "向上移动",
        (Language::English, Action::Down) => "Move down",
        (Language::Chinese, Action::Down) => "向下移动",
        (Language::English, Action::Left) => "Move left",
        (Language::Chinese, Action::Left) => "向左移动",
        (Language::English, Action::Right) => "Move right",
        (Language::Chinese, Action::Right) => "向右移动",
        (Language::English, Action::Pause) => "Pause",
        (Language::Chinese, Action::Pause) => "暂停",
        (Language::English, Action::Restart) => "Restart",
        (Language::Chinese, Action::Restart) => "重新开始",
    }
}

pub(super) fn style(
    selected: Res<CampTab>,
    mut buttons: Query<(
        &Setting,
        &Interaction,
        &mut BackgroundColor,
        &mut BorderColor,
    )>,
) {
    for (setting, interaction, mut background, mut border) in &mut buttons {
        let active = matches!(setting, Setting::Tab(tab) if *tab == *selected);
        *background = BackgroundColor(if *interaction == Interaction::Pressed {
            theme::accent_strong()
        } else if active {
            theme::accent_soft()
        } else if *interaction == Interaction::Hovered {
            theme::surface_hover()
        } else {
            theme::surface()
        });
        *border = BorderColor::all(if active || *interaction == Interaction::Hovered {
            theme::border_active()
        } else {
            theme::border()
        });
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
            Setting::Language => {
                preferences.write(PreferenceRequest::ToggleLanguage);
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
