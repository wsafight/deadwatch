mod layout;
#[cfg(test)]
mod tests;
use super::i18n::{UiText, t};
use super::settings::{CampTab, SettingsOpen};
use super::theme;
use crate::{
    app_state::GameState,
    game::{
        framework::FrameworkConfig,
        input::InputSuppressed,
        profile::{
            Profile,
            slots::{ProfileSelection, ProfileSlotRequest},
        },
    },
};
use bevy::prelude::*;
use survivors_gameplay::{
    metagame::SlotStatus,
    session::{SessionCommand, SessionRequest},
};

pub(super) struct MenuPlugin;
impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<MenuView>()
            .add_systems(Startup, layout::setup)
            .add_systems(
                Update,
                (handle, update).chain().before(super::settings::handle),
            )
            .add_systems(PostUpdate, input_focus);
    }
}

#[derive(Resource, Default)]
struct MenuView {
    slots: bool,
    confirm: bool,
    focus: usize,
}
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
enum MenuAction {
    Start,
    Slots,
    Settings,
    Camp,
    Exit,
    Slot(usize),
    Back,
    Return,
    Confirm,
    Cancel,
}
#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum Screen {
    Home,
    Slots,
    Confirm,
}
#[derive(Component)]
struct ScreenRoot(Screen);
#[derive(Component)]
struct MenuButton {
    action: MenuAction,
    screen: Screen,
    order: usize,
}
#[derive(Component)]
struct SlotLabel(usize);
#[derive(Component)]
struct ActiveProfile;
#[derive(Component)]
struct MenuError;
#[derive(Component)]
struct MenuButtonLabel(MenuAction);
#[derive(Component)]
struct MenuHeading(Screen);
#[derive(Component)]
struct MenuEyebrow;
#[derive(Component)]
struct MenuTagline;
#[derive(Component)]
struct ConfirmBody;

pub(super) fn return_launcher(parent: &mut ChildSpawnerCommands) {
    layout::button(
        parent,
        MenuAction::Return,
        Screen::Home,
        0,
        "Main Menu",
        false,
    );
}

#[allow(clippy::too_many_arguments)]
fn handle(
    interactions: Query<(&Interaction, &MenuButton), Changed<Interaction>>,
    keys: Res<ButtonInput<KeyCode>>,
    state: Res<State<GameState>>,
    mut view: ResMut<MenuView>,
    mut settings: ResMut<SettingsOpen>,
    mut tab: ResMut<CampTab>,
    mut camp: Option<ResMut<super::camp_hall::CampHallOpen>>,
    selection: Res<ProfileSelection>,
    profile: Res<Profile>,
    mut slots: MessageWriter<ProfileSlotRequest>,
    mut session: MessageWriter<SessionRequest>,
    mut exit: MessageWriter<AppExit>,
) {
    if state.is_changed() {
        *view = MenuView::default();
        // Discard the click/key that focused the new window or left the previous screen.
        return;
    }
    if settings.0 || camp.as_deref().is_some_and(|c| c.0) {
        return;
    }
    let menu = *state.get() == GameState::Menu;
    let screen = if view.confirm {
        Screen::Confirm
    } else if view.slots {
        Screen::Slots
    } else {
        Screen::Home
    };
    let mut action = None;
    let actions = match screen {
        Screen::Home => vec![
            MenuAction::Start,
            MenuAction::Slots,
            MenuAction::Settings,
            MenuAction::Camp,
            MenuAction::Exit,
        ],
        Screen::Slots => (0..selection.entries.len())
            .map(MenuAction::Slot)
            .chain([MenuAction::Back])
            .collect(),
        Screen::Confirm => vec![MenuAction::Cancel, MenuAction::Confirm],
    };
    if menu || view.confirm {
        view.focus = survivors_ui::widgets::step_focus(
            view.focus,
            actions.len(),
            keys.just_pressed(KeyCode::ArrowDown) || keys.just_pressed(KeyCode::Tab),
            keys.just_pressed(KeyCode::ArrowUp),
        );
        if keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::Space) {
            action = actions.get(view.focus).copied();
        }
        if keys.just_pressed(KeyCode::Escape) {
            action = Some(if view.confirm {
                MenuAction::Cancel
            } else {
                MenuAction::Back
            });
        }
    }
    for (interaction, button) in &interactions {
        let available = if button.action == MenuAction::Return {
            !view.confirm && (*state.get() == GameState::Paused || state.get().terminal())
        } else {
            (menu || view.confirm) && button.screen == screen
        };
        if !available {
            continue;
        }
        if *interaction == Interaction::Hovered {
            view.focus = button.order;
        }
        if *interaction == Interaction::Pressed {
            action = Some(button.action);
        }
    }
    if let Some(action) = action {
        debug!("Menu action: {action:?}");
    }
    match action {
        Some(MenuAction::Start) if menu && profile.writable() => {
            slots.write(ProfileSlotRequest::Start);
        }
        Some(MenuAction::Slots) if menu => {
            view.slots = true;
            view.focus = selection.selected;
            slots.write(ProfileSlotRequest::Refresh);
        }
        Some(MenuAction::Slot(index)) if menu => {
            slots.write(ProfileSlotRequest::Select(index));
        }
        Some(MenuAction::Settings) if menu => {
            settings.0 = true;
            *tab = CampTab::Settings;
        }
        Some(MenuAction::Camp) if menu => {
            if let Some(camp) = camp.as_deref_mut() {
                camp.0 = true;
            } else {
                settings.0 = true;
                *tab = CampTab::Training;
            }
        }
        Some(MenuAction::Exit) if menu => {
            exit.write(AppExit::Success);
        }
        Some(MenuAction::Back) => {
            view.slots = false;
            view.focus = 0;
        }
        Some(MenuAction::Return) => {
            if state.get().terminal() {
                session.write(SessionRequest(SessionCommand::ReturnToMenu));
            } else if *state.get() == GameState::Paused {
                view.confirm = true;
                view.focus = 0;
            }
        }
        Some(MenuAction::Confirm) if view.confirm => {
            session.write(SessionRequest(SessionCommand::ReturnToMenu));
            view.confirm = false;
        }
        Some(MenuAction::Cancel) => {
            view.confirm = false;
        }
        _ => {}
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn update(
    state: Res<State<GameState>>,
    view: Res<MenuView>,
    settings: Res<SettingsOpen>,
    camp: Option<Res<super::camp_hall::CampHallOpen>>,
    profile: Res<Profile>,
    selection: Res<ProfileSelection>,
    config: Res<FrameworkConfig>,
    mut roots: Query<(&ScreenRoot, &mut Node)>,
    mut hud: Query<
        &mut Node,
        (
            Or<(With<super::hud::HudRoot>, With<super::weapons::WeaponHud>)>,
            Without<ScreenRoot>,
        ),
    >,
    mut labels: Query<(
        &mut Text,
        Option<&SlotLabel>,
        Option<&ActiveProfile>,
        Option<&MenuError>,
        Option<&MenuButtonLabel>,
        Option<&MenuHeading>,
        Option<&MenuEyebrow>,
        Option<&MenuTagline>,
        Option<&ConfirmBody>,
    )>,
    mut buttons: Query<(
        &MenuButton,
        &Interaction,
        &mut BackgroundColor,
        &mut BorderColor,
    )>,
) {
    let menu = *state.get() == GameState::Menu;
    let in_camp = camp.as_deref().is_some_and(|c| c.0);
    for (root, mut node) in &mut roots {
        let visible = !settings.0
            && !in_camp
            && match root.0 {
                Screen::Home => menu && !view.slots,
                Screen::Slots => menu && view.slots,
                Screen::Confirm => view.confirm && *state.get() == GameState::Paused,
            };
        node.display = if visible {
            Display::Flex
        } else {
            Display::None
        };
    }
    for mut node in &mut hud {
        node.display = if menu { Display::None } else { Display::Flex };
    }
    if !menu && !view.confirm {
        return;
    }
    let language = profile.data().language;
    for (mut text, slot, active, error, button_label, heading, eyebrow, tagline, confirm_body) in
        &mut labels
    {
        let value = if let Some(slot) = slot {
            let Some(entry) = selection.entries.get(slot.0) else {
                continue;
            };
            let status = match entry.status {
                SlotStatus::Empty => t(language, UiText::NewProfile),
                SlotStatus::Ready => t(language, UiText::Saved),
                SlotStatus::Recovered => t(language, UiText::BackupRecovered),
                SlotStatus::Blocked => t(language, UiText::Unavailable),
            };
            let details = entry
                .data
                .as_ref()
                .filter(|_| entry.status != SlotStatus::Blocked)
                .map_or(String::new(), |data| {
                    format!(
                        "\n{} {}   |   {} {}   |   {} {}",
                        data.progress.credits(),
                        t(language, UiText::Credits),
                        data.progress
                            .counter(config.metagame.rewards.run_counter.as_str()),
                        t(language, UiText::Runs),
                        data.progress
                            .counter(config.metagame.rewards.victory_counter.as_str()),
                        t(language, UiText::Wins),
                    )
                });
            format!(
                "SLOT {}   {}{}{}",
                slot.0 + 1,
                status,
                if selection.selected == slot.0 {
                    format!("   [{}]", t(language, UiText::Active))
                } else {
                    String::new()
                },
                details
            )
        } else if active.is_some() {
            let progress = &profile.data().progress;
            format!(
                "SLOT {}   /   {} {}   /   {} {}",
                selection.selected + 1,
                progress.credits(),
                t(language, UiText::Credits),
                progress.counter(config.metagame.rewards.run_counter.as_str()),
                t(language, UiText::Runs),
            )
        } else if error.is_some() {
            selection
                .error
                .as_deref()
                .or(profile.error())
                .unwrap_or("")
                .to_owned()
        } else if let Some(label) = button_label {
            let progress = &profile.data().progress;
            let has_progress = progress.credits() > 0
                || progress.counter(config.metagame.rewards.run_counter.as_str()) > 0;
            match label.0 {
                MenuAction::Start if has_progress => {
                    let hero = super::heroes::hero_name(language, progress.selected().as_str());
                    if hero.is_empty() {
                        t(language, UiText::ContinueGame).into()
                    } else {
                        format!("{} · {hero}", t(language, UiText::ContinueGame))
                    }
                }
                MenuAction::Camp => t(language, UiText::CampSelect).into(),
                other => menu_action_text(language, other).into(),
            }
        } else if let Some(heading) = heading {
            match heading.0 {
                Screen::Home => "DEADWATCH",
                Screen::Slots => t(language, UiText::SaveSlots),
                Screen::Confirm => t(language, UiText::LeaveRunTitle),
            }
            .into()
        } else if eyebrow.is_some() {
            t(language, UiText::SurviveTheNight).into()
        } else if tagline.is_some() {
            t(language, UiText::Tagline).into()
        } else if confirm_body.is_some() {
            t(language, UiText::LeaveRunBody).into()
        } else {
            continue;
        };
        theme::sync_text(&mut text, value);
    }
    for (button, interaction, mut color, mut border) in &mut buttons {
        let disabled = button.action == MenuAction::Start && !profile.writable();
        let focused = view.focus == button.order || *interaction == Interaction::Hovered;
        let selected =
            matches!(button.action, MenuAction::Slot(index) if index == selection.selected);
        *color = BackgroundColor(if disabled {
            theme::track()
        } else if button.action == MenuAction::Start {
            if focused {
                theme::accent()
            } else {
                theme::accent_strong()
            }
        } else if selected || focused {
            theme::surface_hover()
        } else {
            theme::surface()
        });
        *border = BorderColor::all(if focused && !disabled {
            theme::border_active()
        } else {
            theme::border()
        });
    }
}

fn menu_action_text(language: crate::game::profile::Language, action: MenuAction) -> &'static str {
    let key = match action {
        MenuAction::Start => UiText::StartGame,
        MenuAction::Slots => UiText::SaveSlots,
        MenuAction::Settings => UiText::Settings,
        MenuAction::Camp => UiText::Camp,
        MenuAction::Exit => UiText::Exit,
        MenuAction::Back => UiText::Back,
        MenuAction::Return => UiText::MainMenu,
        MenuAction::Confirm => UiText::LeaveRun,
        MenuAction::Cancel => UiText::Cancel,
        MenuAction::Slot(_) => return "",
    };
    t(language, key)
}

fn input_focus(
    settings: Res<SettingsOpen>,
    view: Res<MenuView>,
    mut suppressed: ResMut<InputSuppressed>,
) {
    suppressed.0 = settings.0 || view.confirm;
}
