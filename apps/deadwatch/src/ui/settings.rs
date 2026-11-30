use super::heroes;
use super::i18n::{UiText, t};
use super::theme;
use crate::{
    app_state::GameState,
    game::{
        framework::FrameworkConfig,
        input::{Action, InputEditing},
        profile::{
            Language, PreferenceRequest, Profile,
            slots::{ProfileSelection, ProfileSlotRequest},
        },
    },
};
use bevy::prelude::*;
use survivors_gameplay::{
    content::ContentId,
    metagame::{MetaRequest, MetaView, Requirement, SlotStatus},
};
mod layout;
pub(super) use layout::{setup, tabs};
#[derive(Resource, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CampTab {
    #[default]
    Roster,
    Training,
    Missions,
    Settings,
}

#[derive(Resource, Default)]
pub(crate) struct SettingsOpen(pub bool);
#[derive(Component)]
pub(super) struct SettingsPanel;
#[derive(Component, Clone)]
pub(super) enum Setting {
    Open,
    Close,
    Sound,
    English,
    Chinese,
    Save,
    Slot(usize),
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
                    64
                } else {
                    44
                }),
                width: percent(100),
                padding: UiRect::axes(px(16), px(10)),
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
    selection: Res<ProfileSelection>,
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
    let data = profile.data();
    let language = data.language;
    if !open.0 {
        for (mut text, label, _) in &mut labels {
            if matches!(label.map(|l| &l.0), Some(Setting::Open)) {
                theme::sync_text(&mut text, t(language, UiText::CampProfile));
            }
        }
        return;
    }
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
                    heroes::hero_card(
                        language,
                        id.as_str(),
                        &d.name,
                        config.metagame.loadout(id.as_str()),
                        d.unlocked,
                        &view.selected == id,
                        data.progress.mastery(id.as_str()),
                        &d.requirement,
                    )
                }),
                Setting::Upgrade(id) => view.upgrades.get(id).map_or_else(String::new, |u| {
                    format!(
                        "{} {} / {}  {}",
                        heroes::camp_upgrade_name(language, id.as_str(), &u.name),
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
                        let (q_name, q_desc) = heroes::quest_text(
                            language,
                            id.as_str(),
                            &quest.name,
                            &quest.description,
                        );
                        format!(
                            "{q_name}{stage}   +{credits} {}   [{status}]\n{q_desc}   {progress}",
                            t(language, UiText::Credits),
                        )
                    }),
                Setting::Open => t(language, UiText::CampProfile).into(),
                Setting::Close => t(language, UiText::Back).into(),
                Setting::Save => t(language, UiText::SaveProfile).into(),
                Setting::Reset => t(language, UiText::ResetBindings).into(),
                Setting::Tab(CampTab::Roster) => t(language, UiText::Roster).into(),
                Setting::Tab(CampTab::Training) => t(language, UiText::Training).into(),
                Setting::Tab(CampTab::Missions) => t(language, UiText::Missions).into(),
                Setting::Tab(CampTab::Settings) => t(language, UiText::Settings).into(),
                Setting::Sound => format!(
                    "{}   {}",
                    t(language, UiText::Sound),
                    t(language, if data.sound { UiText::On } else { UiText::Off })
                ),
                Setting::English => "English".into(),
                Setting::Chinese => "中文".into(),
                Setting::Slot(index) => {
                    let Some(entry) = selection.entries.get(*index) else {
                        continue;
                    };
                    let status = match entry.status {
                        SlotStatus::Empty => t(language, UiText::NewProfile),
                        SlotStatus::Ready => t(language, UiText::Saved),
                        SlotStatus::Recovered => t(language, UiText::BackupRecovered),
                        SlotStatus::Blocked => t(language, UiText::Unavailable),
                    };
                    format!(
                        "{} {}   {}{}",
                        t(language, UiText::Slot),
                        index + 1,
                        status,
                        if selection.selected == *index {
                            format!("   [{}]", t(language, UiText::Active))
                        } else {
                            String::new()
                        }
                    )
                }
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
                        .unwrap_or_else(|| t(language, UiText::Unbound).into());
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
        (Language::English, Action::Dodge) => "Dodge",
        (Language::Chinese, Action::Dodge) => "闪",
        (Language::English, Action::Overdrive) => "Overdrive",
        (Language::Chinese, Action::Overdrive) => "过载",
    }
}

pub(super) fn style(
    selected: Res<CampTab>,
    profile: Res<Profile>,
    selection: Res<ProfileSelection>,
    view: Res<MetaView>,
    mut buttons: Query<(
        &Setting,
        &Interaction,
        &mut BackgroundColor,
        &mut BorderColor,
    )>,
) {
    let language = profile.data().language;
    for (setting, interaction, mut background, mut border) in &mut buttons {
        let active = match setting {
            Setting::Tab(tab) => *tab == *selected,
            Setting::English => language == Language::English,
            Setting::Chinese => language == Language::Chinese,
            Setting::Slot(index) => selection.selected == *index,
            Setting::Loadout(id) => &view.selected == id,
            _ => false,
        };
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

#[allow(clippy::too_many_arguments)]
pub(super) fn handle(
    interactions: Query<(&Interaction, &Setting), Changed<Interaction>>,
    mut open: ResMut<SettingsOpen>,
    view: Res<MetaView>,
    mut requests: MessageWriter<MetaRequest>,
    mut preferences: MessageWriter<PreferenceRequest>,
    mut quests: MessageWriter<survivors_gameplay::quests::ClaimQuest>,
    mut tab: ResMut<CampTab>,
    mut editing: ResMut<InputEditing>,
    mut slots: MessageWriter<ProfileSlotRequest>,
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
            CampTab::Roster => CampTab::Training,
            CampTab::Training => CampTab::Missions,
            CampTab::Missions => CampTab::Settings,
            CampTab::Settings => CampTab::Roster,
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
            Setting::English => {
                preferences.write(PreferenceRequest::SetLanguage(Language::English));
            }
            Setting::Chinese => {
                preferences.write(PreferenceRequest::SetLanguage(Language::Chinese));
            }
            Setting::Slot(index) => {
                slots.write(ProfileSlotRequest::Select(*index));
            }
            Setting::Save => {
                preferences.write(PreferenceRequest::Save);
            }
            Setting::Claim(id) => {
                quests.write(survivors_gameplay::quests::ClaimQuest(id.clone()));
            }
            Setting::Loadout(id) => {
                if view.loadouts.get(id).is_some_and(|d| d.unlocked) {
                    requests.write(MetaRequest::Select(id.clone()));
                }
            }
            Setting::Upgrade(id) => {
                requests.write(MetaRequest::Purchase(id.clone()));
            }
        }
    }
}
