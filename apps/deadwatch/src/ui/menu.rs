mod layout;
#[cfg(test)]
mod tests;
use super::settings::{CampTab, SettingsOpen};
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
    if settings.0 {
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
        if keys.just_pressed(KeyCode::ArrowDown) || keys.just_pressed(KeyCode::Tab) {
            view.focus = (view.focus + 1) % actions.len();
        } else if keys.just_pressed(KeyCode::ArrowUp) {
            view.focus = (view.focus + actions.len() - 1) % actions.len();
        }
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
        Some(MenuAction::Settings | MenuAction::Camp) if menu => {
            settings.0 = true;
            *tab = if action == Some(MenuAction::Settings) {
                CampTab::Settings
            } else {
                CampTab::Training
            };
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
    profile: Res<Profile>,
    selection: Res<ProfileSelection>,
    config: Res<FrameworkConfig>,
    mut roots: Query<(&ScreenRoot, &mut Node)>,
    mut hud: Query<
        &mut Node,
        (
            Or<(With<super::HudRoot>, With<super::weapons::WeaponHud>)>,
            Without<ScreenRoot>,
        ),
    >,
    mut labels: Query<(
        &mut Text,
        Option<&SlotLabel>,
        Option<&ActiveProfile>,
        Option<&MenuError>,
    )>,
    mut buttons: Query<(
        &MenuButton,
        &Interaction,
        &mut BackgroundColor,
        &mut BorderColor,
    )>,
) {
    let menu = *state.get() == GameState::Menu;
    for (root, mut node) in &mut roots {
        let visible = !settings.0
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
    for (mut text, slot, active, error) in &mut labels {
        let value = if let Some(slot) = slot {
            let Some(entry) = selection.entries.get(slot.0) else {
                continue;
            };
            let status = match entry.status {
                SlotStatus::Empty => "NEW PROFILE",
                SlotStatus::Ready => "SAVED",
                SlotStatus::Recovered => "BACKUP RECOVERED",
                SlotStatus::Blocked => "UNAVAILABLE",
            };
            let details = entry
                .data
                .as_ref()
                .filter(|_| entry.status != SlotStatus::Blocked)
                .map_or(String::new(), |data| {
                    format!(
                        "\n{} credits   |   {} runs   |   {} wins",
                        data.progress.credits(),
                        data.progress
                            .counter(config.metagame.rewards.run_counter.as_str()),
                        data.progress
                            .counter(config.metagame.rewards.victory_counter.as_str())
                    )
                });
            format!(
                "SLOT {}   {}{}{}",
                slot.0 + 1,
                status,
                if selection.selected == slot.0 {
                    "   [ACTIVE]"
                } else {
                    ""
                },
                details
            )
        } else if active.is_some() {
            let progress = &profile.data().progress;
            format!(
                "SLOT {}   /   {} credits   /   {} runs",
                selection.selected + 1,
                progress.credits(),
                progress.counter(config.metagame.rewards.run_counter.as_str())
            )
        } else if error.is_some() {
            selection
                .error
                .as_deref()
                .or(profile.error())
                .unwrap_or("")
                .to_owned()
        } else {
            continue;
        };
        text.0 = value;
    }
    for (button, interaction, mut color, mut border) in &mut buttons {
        let disabled = button.action == MenuAction::Start && !profile.writable();
        let focused = view.focus == button.order || *interaction == Interaction::Hovered;
        let selected =
            matches!(button.action, MenuAction::Slot(index) if index == selection.selected);
        *color = BackgroundColor(if disabled {
            Color::srgb(0.12, 0.13, 0.13)
        } else if button.action == MenuAction::Start {
            Color::srgb(0.13, 0.58, 0.43)
        } else if selected || focused {
            Color::srgb(0.15, 0.22, 0.22)
        } else {
            Color::srgba(0.06, 0.08, 0.09, 0.92)
        });
        *border = BorderColor::all(if focused && !disabled {
            Color::srgb(0.5, 0.79, 0.69)
        } else {
            Color::srgba(0.4, 0.5, 0.5, 0.22)
        });
    }
}

fn input_focus(
    settings: Res<SettingsOpen>,
    view: Res<MenuView>,
    mut suppressed: ResMut<InputSuppressed>,
) {
    suppressed.0 = settings.0 || view.confirm;
}
