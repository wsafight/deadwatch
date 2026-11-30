mod layout;

use bevy::prelude::*;
use survivors_gameplay::{
    content::ContentId,
    metagame::{MetaRequest, MetaView, Requirement},
    quests::{ClaimQuest, QuestState},
};

use super::{
    heroes,
    i18n::{UiText, t},
    settings::{CampTab, SettingsOpen},
    theme,
};
use crate::{
    app_state::GameState,
    game::{
        curse::{CurseTier, RunCurse},
        framework::FrameworkConfig,
        profile::{Language, Profile, slots::ProfileSlotRequest},
    },
};

#[derive(Resource, Default)]
pub(crate) struct CampHallOpen(pub bool);

#[derive(Resource, Default, Clone, Copy, PartialEq, Eq)]
pub(super) enum HallTab {
    #[default]
    Forge,
    Contracts,
    Bounties,
}

#[derive(Component)]
pub(super) struct CampHallRoot;
#[derive(Component)]
pub(super) struct HallTitleText;
#[derive(Component)]
pub(super) struct HallEconomyText;
#[derive(Component)]
pub(super) struct HallShowcasePortrait;
#[derive(Component)]
pub(super) struct HallShowcaseWeapon;
#[derive(Component)]
pub(super) struct HallShowcaseName;
#[derive(Component)]
pub(super) struct HallShowcaseMeta;
#[derive(Component)]
pub(super) struct HallFooterSummary;
#[derive(Component)]
pub(super) struct HallTabBody(pub HallTab);

#[derive(Component, Clone)]
pub(super) enum HallAction {
    StartRun,
    Back,
    OpenSettings,
    Tab(HallTab),
    Hero(ContentId),
    Upgrade(ContentId),
    Curse(CurseTier),
    Claim(ContentId),
}

#[derive(Component)]
pub(super) struct HallLabel(pub HallAction);

#[derive(Component)]
struct PostRunCampButton;
#[derive(Component)]
struct PostRunCampLabel;

pub(crate) fn post_run_camp_launcher(parent: &mut ChildSpawnerCommands) {
    parent
        .spawn((
            Button, PostRunCampButton,
            Node {
                min_width: px(190), padding: UiRect::axes(px(22), px(12)),
                display: Display::None, justify_content: JustifyContent::Center,
                align_items: AlignItems::Center, border: UiRect::all(px(1.5)),
                border_radius: theme::radius(), ..default()
            },
            BackgroundColor(Color::srgb(0.42, 0.24, 0.08)),
            BorderColor::all(Color::srgba(1.0, 0.80, 0.36, 0.92)),
        ))
        .with_child((PostRunCampLabel, Text::new("营地强化"), TextFont::from_font_size(16.0), TextColor(Color::srgb(1.0, 0.94, 0.80))));
}

#[allow(clippy::type_complexity)]
fn handle_post_run_camp(
    state: Res<State<GameState>>,
    profile: Res<Profile>,
    mut open: ResMut<CampHallOpen>,
    mut session: MessageWriter<survivors_gameplay::session::SessionRequest>,
    mut buttons: Query<(&Interaction, &mut Node), With<PostRunCampButton>>,
    mut labels: Query<&mut Text, With<PostRunCampLabel>>,
) {
    let terminal = matches!(state.get(), GameState::GameOver | GameState::Victory);
    let label = if profile.data().language == Language::Chinese { "前往营地强化" } else { "CAMP FORGE" };
    for mut text in &mut labels {
        theme::sync_text(&mut text, label);
    }
    for (interaction, mut node) in &mut buttons {
        let next = if terminal { Display::Flex } else { Display::None };
        if node.display != next { node.display = next; }
        if terminal && *interaction == Interaction::Pressed {
            open.0 = true;
            session.write(survivors_gameplay::session::SessionRequest(
                survivors_gameplay::session::SessionCommand::ReturnToMenu,
            ));
        }
    }
}

pub(super) struct CampHallPlugin;

impl Plugin for CampHallPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CampHallOpen>()
            .init_resource::<HallTab>()
            .add_systems(Startup, layout::setup)
            .add_systems(
                Update,
                (
                    handle_post_run_camp,
                    handle_actions,
                    update_visibility_and_tabs,
                    update_showcase,
                    update_labels,
                    style_buttons,
                )
                    .chain(),
            );
    }
}

#[allow(clippy::too_many_arguments)]
fn handle_actions(
    keys: Res<ButtonInput<KeyCode>>,
    state: Res<State<GameState>>,
    profile: Res<Profile>,
    mut open: ResMut<CampHallOpen>,
    mut settings_open: ResMut<SettingsOpen>,
    mut settings_tab: ResMut<CampTab>,
    mut tab: ResMut<HallTab>,
    mut curse: ResMut<RunCurse>,
    mut meta: MessageWriter<MetaRequest>,
    mut claims: MessageWriter<ClaimQuest>,
    mut slots: MessageWriter<ProfileSlotRequest>,
    buttons: Query<(&Interaction, &HallAction), Changed<Interaction>>,
) {
    if *state.get() != GameState::Menu {
        open.0 = false;
        return;
    }
    if !open.0 || settings_open.0 {
        return;
    }
    if keys.just_pressed(KeyCode::Escape) {
        open.0 = false;
        return;
    }
    for (interaction, action) in &buttons {
        if *interaction != Interaction::Pressed {
            continue;
        }
        match action {
            HallAction::Back => open.0 = false,
            HallAction::OpenSettings => {
                *settings_tab = CampTab::Settings;
                settings_open.0 = true;
            }
            HallAction::StartRun if profile.writable() => {
                open.0 = false;
                slots.write(ProfileSlotRequest::Start);
            }
            HallAction::Tab(next) => *tab = *next,
            HallAction::Hero(id) => {
                meta.write(MetaRequest::Select(id.clone()));
            }
            HallAction::Upgrade(id) => {
                meta.write(MetaRequest::Purchase(id.clone()));
            }
            HallAction::Curse(tier) => {
                curse.tier = *tier;
            }
            HallAction::Claim(id) => {
                claims.write(ClaimQuest(id.clone()));
            }
            HallAction::StartRun => {}
        }
    }
}

fn update_visibility_and_tabs(
    state: Res<State<GameState>>,
    open: Res<CampHallOpen>,
    settings_open: Res<SettingsOpen>,
    tab: Res<HallTab>,
    mut roots: Query<&mut Node, With<CampHallRoot>>,
    mut bodies: Query<(&HallTabBody, &mut Node), Without<CampHallRoot>>,
) {
    let visible = *state.get() == GameState::Menu && open.0 && !settings_open.0;
    for mut node in &mut roots {
        node.display = if visible { Display::Flex } else { Display::None };
    }
    if !visible {
        return;
    }
    for (body, mut node) in &mut bodies {
        let next = if body.0 == *tab {
            if body.0 == HallTab::Forge {
                Display::Grid
            } else {
                Display::Flex
            }
        } else {
            Display::None
        };
        if node.display != next {
            node.display = next;
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn update_showcase(
    open: Res<CampHallOpen>,
    server: Res<AssetServer>,
    profile: Res<Profile>,
    config: Res<FrameworkConfig>,
    view: Res<MetaView>,
    curse: Res<RunCurse>,
    mut last_hero: Local<String>,
    mut portraits: Query<&mut ImageNode, With<HallShowcasePortrait>>,
    mut weapons: Query<&mut ImageNode, (With<HallShowcaseWeapon>, Without<HallShowcasePortrait>)>,
    mut texts: Query<(
        &mut Text,
        Option<&HallTitleText>,
        Option<&HallEconomyText>,
        Option<&HallShowcaseName>,
        Option<&HallShowcaseMeta>,
        Option<&HallFooterSummary>,
    )>,
) {
    if !open.0 {
        return;
    }
    let language = profile.data().language;
    let hero_id = view.selected.as_str();
    if last_hero.as_str() != hero_id {
        *last_hero = hero_id.to_owned();
        let portrait_path = hero_portrait_path(hero_id);
        let weapon_path = hero_weapon_icon_path(hero_id);
        for mut img in &mut portraits {
            img.image = server.load(portrait_path);
        }
        for mut img in &mut weapons {
            img.image = server.load(weapon_path);
        }
    }
    let mastery = profile.data().progress.mastery(hero_id);
    let runs = view
        .counters
        .get(&config.metagame.rewards.run_counter)
        .copied()
        .unwrap_or(0);
    let wins = view
        .counters
        .get(&config.metagame.rewards.victory_counter)
        .copied()
        .unwrap_or(0);

    for (mut text, title, economy, name, meta, footer) in &mut texts {
        if title.is_some() {
            let next = match language {
                Language::Chinese => "DEADWATCH  ·  守夜人营地",
                Language::English => "DEADWATCH  ·  SANCTUARY CAMP",
            };
            theme::sync_text(&mut text, next);
        } else if economy.is_some() {
            let next = format!(
                "{} {}   ·   {} {}   ·   {} {}",
                view.credits,
                t(language, UiText::Credits),
                runs,
                t(language, UiText::Runs),
                wins,
                t(language, UiText::Wins),
            );
            theme::sync_text(&mut text, next);
        } else if name.is_some() {
            let next = format!(
                "{}  [{}]",
                heroes::hero_name(language, hero_id),
                heroes::hero_role(language, hero_id)
            );
            theme::sync_text(&mut text, next);
        } else if meta.is_some() {
            let next = format!(
                "{}\nLv.{} · {}",
                heroes::hero_blurb(language, hero_id),
                mastery,
                heroes::mastery_line(language, mastery)
            );
            theme::sync_text(&mut text, next);
        } else if footer.is_some() {
            let next = match language {
                Language::Chinese => format!(
                    "当前出征：{}  ·  {} ({})",
                    heroes::hero_name(language, hero_id),
                    curse.tier.label(language),
                    curse.tier.description(language),
                ),
                Language::English => format!(
                    "EXPEDITION: {}  ·  {} ({})",
                    heroes::hero_name(language, hero_id),
                    curse.tier.label(language),
                    curse.tier.description(language),
                ),
            };
            theme::sync_text(&mut text, next);
        }
    }
}

fn update_labels(
    open: Res<CampHallOpen>,
    profile: Res<Profile>,
    config: Res<FrameworkConfig>,
    view: Res<MetaView>,
    mut labels: Query<(&HallLabel, &mut Text)>,
) {
    if !open.0 {
        return;
    }
    let data = profile.data();
    let language = data.language;
    for (label, mut text) in &mut labels {
        let value = match &label.0 {
            HallAction::StartRun => match language {
                Language::Chinese => "踏入地牢 · 开始守夜".into(),
                Language::English => "ENTER DUNGEON · START RUN".into(),
            },
            HallAction::Back => t(language, UiText::Back).into(),
            HallAction::OpenSettings => t(language, UiText::Settings).into(),
            HallAction::Tab(HallTab::Forge) => match language {
                Language::Chinese => "暗黑铁砧 · 永久强化".into(),
                Language::English => "FORGE · UPGRADES".into(),
            },
            HallAction::Tab(HallTab::Contracts) => match language {
                Language::Chinese => "血月契约 · 难度词条".into(),
                Language::English => "CONTRACTS · DIFFICULTY".into(),
            },
            HallAction::Tab(HallTab::Bounties) => match language {
                Language::Chinese => "悬赏告示 · 任务领奖".into(),
                Language::English => "BOUNTIES · MISSIONS".into(),
            },
            HallAction::Hero(id) => view.loadouts.get(id).map_or_else(String::new, |entry| {
                let name = heroes::hero_name(language, id.as_str());
                if !entry.unlocked {
                    format!("{name}\n[{}]", t(language, UiText::Locked))
                } else if &view.selected == id {
                    format!("{name}\n[{}]", t(language, UiText::Active))
                } else {
                    format!("{name}\n{}", heroes::hero_role(language, id.as_str()))
                }
            }),
            HallAction::Upgrade(id) => view.upgrades.get(id).map_or_else(String::new, |u| {
                let name = heroes::camp_upgrade_name(language, id.as_str(), &u.name);
                let tail = if !u.unlocked {
                    t(language, UiText::Locked).to_owned()
                } else if let Some(cost) = u.next_cost {
                    if u.affordable {
                        format!("{cost} {}", t(language, UiText::Credits))
                    } else {
                        format!("{cost} ({})", t(language, UiText::NeedCredits))
                    }
                } else {
                    t(language, UiText::Max).to_owned()
                };
                format!("{name}  {}/{}\n{tail}", u.rank, u.max_rank)
            }),
            HallAction::Curse(tier) => format!(
                "{}\n{}",
                tier.label(language),
                tier.description(language)
            ),
            HallAction::Claim(id) => config
                .quests
                .quests
                .iter()
                .find(|q| &q.id == id)
                .map_or_else(String::new, |quest| {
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
                    let (q_name, q_desc) =
                        heroes::quest_text(language, id.as_str(), &quest.name, &quest.description);
                    format!(
                        "{q_name}   +{credits} {}   [{status}]\n{q_desc}   {progress}",
                        t(language, UiText::Credits),
                    )
                }),
        };
        if text.0 != value {
            text.0 = value;
        }
    }
}

fn style_buttons(
    tab: Res<HallTab>,
    view: Res<MetaView>,
    curse: Res<RunCurse>,
    mut buttons: Query<(
        &HallAction,
        &Interaction,
        &mut BackgroundColor,
        &mut BorderColor,
    )>,
) {
    for (action, interaction, mut bg, mut border) in &mut buttons {
        if matches!(action, HallAction::StartRun) {
            survivors_ui::widgets::style_primary_cta(&mut bg, &mut border, *interaction);
            continue;
        }
        let active = match action {
            HallAction::Tab(t) => *t == *tab,
            HallAction::Hero(id) => &view.selected == id,
            HallAction::Curse(tier) => *tier == curse.tier,
            HallAction::Upgrade(id) => view.upgrades.get(id).is_some_and(|u| u.affordable),
            _ => false,
        };
        survivors_ui::widgets::style_selectable_card(
            &mut bg,
            &mut border,
            *interaction,
            active,
            Color::srgba(0.95, 0.74, 0.38, 0.85),
        );
    }
}

pub(super) fn hero_portrait_path(id: &str) -> &'static str {
    match id {
        "runner" => "textures/portraits/runner.png",
        "medic" => "textures/portraits/medic.png",
        "breaker" => "textures/portraits/breaker.png",
        "warden" => "textures/portraits/warden.png",
        "ghost" => "textures/portraits/ghost.png",
        "necromancer" => "textures/portraits/necromancer.png",
        "artificer" => "textures/portraits/artificer.png",
        _ => "textures/portraits/survivor.png",
    }
}

pub(super) fn hero_weapon_icon_path(id: &str) -> &'static str {
    match id {
        "runner" => "textures/icons/weapons/sword.png",
        "medic" | "necromancer" => "textures/icons/weapons/nova.png",
        "breaker" => "textures/icons/weapons/scattergun.png",
        "warden" => "textures/icons/weapons/axe.png",
        "ghost" => "textures/icons/weapons/blades.png",
        _ => "textures/icons/weapons/pistol.png",
    }
}
