//! Opt-in run-state ownership. Low-level gameplay systems still work without this plugin.
use crate::RunEntity;
use bevy::prelude::*;

#[derive(States, Debug, Clone, Copy, Default, Eq, PartialEq, Hash)]
pub enum RunState {
    /// Hosts opt in with `App::insert_state`; headless hosts still start playing.
    Menu,
    #[default]
    Playing,
    LevelUp,
    ChestOpen,
    MapView,
    Paused,
    GameOver,
    Victory,
}
impl RunState {
    pub fn terminal(self) -> bool {
        matches!(self, Self::GameOver | Self::Victory)
    }
    pub fn permits_profile_changes(self) -> bool {
        matches!(self, Self::Menu | Self::Paused) || self.terminal()
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionCommand {
    Start,
    Pause,
    Resume,
    Restart,
    ReturnToMenu,
}
#[derive(Message, Debug, Clone, Copy)]
pub struct SessionRequest(pub SessionCommand);
#[derive(Message, Debug, Clone)]
pub struct SessionResponse {
    pub command: SessionCommand,
    pub result: Result<RunState, &'static str>,
}
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SessionSet {
    Input,
    Control,
}

pub struct SessionPlugin;
impl Plugin for SessionPlugin {
    fn build(&self, app: &mut App) {
        if !app.world().contains_resource::<State<RunState>>() {
            app.init_state::<RunState>();
        }
        app.add_message::<SessionRequest>()
            .add_message::<SessionResponse>()
            .configure_sets(PreUpdate, (SessionSet::Input, SessionSet::Control).chain())
            .add_systems(
                PreUpdate,
                apply_session_requests.in_set(SessionSet::Control),
            );
    }
}
pub fn simulation_running(state: Res<State<RunState>>, next: Res<NextState<RunState>>) -> bool {
    *state.get() == RunState::Playing
        && matches!(
            *next,
            NextState::Unchanged
                | NextState::Pending(RunState::Playing)
                | NextState::PendingIfNeq(RunState::Playing)
        )
}
fn apply_session_requests(
    mut commands: Commands,
    mut requests: MessageReader<SessionRequest>,
    mut responses: MessageWriter<SessionResponse>,
    state: Res<State<RunState>>,
    mut next: ResMut<NextState<RunState>>,
    entities: Query<Entity, With<RunEntity>>,
) {
    let mut changed = !matches!(*next, NextState::Unchanged);
    for request in requests.read() {
        let target = match request.0 {
            SessionCommand::Start if *state.get() == RunState::Menu => Some(RunState::Playing),
            SessionCommand::Pause if *state.get() == RunState::Playing => Some(RunState::Paused),
            SessionCommand::Resume if *state.get() == RunState::Paused => Some(RunState::Playing),
            SessionCommand::Restart if state.get().terminal() => Some(RunState::Playing),
            SessionCommand::ReturnToMenu
                if *state.get() == RunState::Paused || state.get().terminal() =>
            {
                Some(RunState::Menu)
            }
            _ => None,
        };
        let result = if let Some(target) = target.filter(|_| !changed) {
            if matches!(
                request.0,
                SessionCommand::Restart | SessionCommand::ReturnToMenu
            ) {
                for entity in &entities {
                    commands.entity(entity).try_despawn();
                }
            }
            next.set(target);
            debug!("Session {:?}: {:?} -> {:?}", request.0, state.get(), target);
            changed = true;
            Ok(target)
        } else {
            Err("command is unavailable in the current run state")
        };
        responses.write(SessionResponse {
            command: request.0,
            result,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::state::app::StatesPlugin;
    #[test]
    fn host_menu_state_is_preserved_when_installed_before_plugin() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .insert_state(RunState::Menu)
            .add_plugins(SessionPlugin);
        app.update();
        assert_eq!(
            *app.world().resource::<State<RunState>>().get(),
            RunState::Menu
        );
    }
    #[test]
    fn menu_is_opt_in_and_return_cleans_nested_run_entities() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, SessionPlugin))
            .insert_state(RunState::Menu);
        app.update();
        assert_eq!(
            *app.world().resource::<State<RunState>>().get(),
            RunState::Menu
        );
        app.world_mut()
            .write_message(SessionRequest(SessionCommand::Resume));
        app.update();
        assert_eq!(
            *app.world().resource::<State<RunState>>().get(),
            RunState::Menu
        );
        app.world_mut()
            .write_message(SessionRequest(SessionCommand::Start));
        app.update();
        let parent = app.world_mut().spawn(RunEntity).id();
        let child = app.world_mut().spawn((RunEntity, ChildOf(parent))).id();
        let persistent = app.world_mut().spawn_empty().id();
        app.world_mut()
            .write_message(SessionRequest(SessionCommand::ReturnToMenu));
        app.update();
        assert!(app.world().get_entity(parent).is_ok());
        app.world_mut()
            .write_message(SessionRequest(SessionCommand::Pause));
        app.update();
        app.world_mut()
            .write_message(SessionRequest(SessionCommand::ReturnToMenu));
        app.update();
        assert_eq!(
            *app.world().resource::<State<RunState>>().get(),
            RunState::Menu
        );
        assert!(app.world().get_entity(parent).is_err());
        assert!(app.world().get_entity(child).is_err());
        assert!(app.world().get_entity(persistent).is_ok());
    }
    #[test]
    fn invalid_restart_does_not_remove_live_actors() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, SessionPlugin));
        let entity = app.world_mut().spawn(RunEntity).id();
        app.world_mut()
            .write_message(SessionRequest(SessionCommand::Restart));
        app.update();
        assert!(app.world().get_entity(entity).is_ok());
    }
    #[test]
    fn pause_and_resume_preserve_run_entities() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, SessionPlugin));
        app.update();
        let entity = app.world_mut().spawn(RunEntity).id();
        app.world_mut()
            .write_message(SessionRequest(SessionCommand::Pause));
        app.update();
        assert_eq!(
            *app.world().resource::<State<RunState>>().get(),
            RunState::Paused
        );
        app.world_mut()
            .write_message(SessionRequest(SessionCommand::Resume));
        app.update();
        assert_eq!(
            *app.world().resource::<State<RunState>>().get(),
            RunState::Playing
        );
        assert!(app.world().get_entity(entity).is_ok());
    }
    #[test]
    fn terminal_restart_cleans_only_run_entities_and_ignores_duplicate_commands() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, SessionPlugin));
        app.update();
        let actor = app.world_mut().spawn(RunEntity).id();
        let persistent = app.world_mut().spawn_empty().id();
        app.world_mut()
            .resource_mut::<NextState<RunState>>()
            .set(RunState::GameOver);
        app.update();
        app.world_mut()
            .write_message(SessionRequest(SessionCommand::Restart));
        app.world_mut()
            .write_message(SessionRequest(SessionCommand::Restart));
        app.update();
        assert_eq!(
            *app.world().resource::<State<RunState>>().get(),
            RunState::Playing
        );
        assert!(app.world().get_entity(actor).is_err());
        assert!(app.world().get_entity(persistent).is_ok());
    }
}
