use super::super::theme;
use super::OverlayButton;
use crate::app_state::GameState;
use bevy::prelude::*;
use survivors_gameplay::session::{SessionCommand, SessionRequest};

#[allow(clippy::type_complexity)]
pub(super) fn handle_button(
    mut interactions: Query<
        (&Interaction, &mut BackgroundColor),
        (Changed<Interaction>, With<OverlayButton>),
    >,
    state: Res<State<GameState>>,
    mut requests: MessageWriter<SessionRequest>,
) {
    for (interaction, mut color) in &mut interactions {
        match *interaction {
            Interaction::Pressed => {
                *color = BackgroundColor(theme::accent_soft());
                match state.get() {
                    GameState::Paused => {
                        requests.write(SessionRequest(SessionCommand::Resume));
                    }
                    GameState::GameOver | GameState::Victory => {
                        requests.write(SessionRequest(SessionCommand::Restart));
                    }
                    GameState::Menu
                    | GameState::Playing
                    | GameState::LevelUp
                    | GameState::ChestOpen
                    | GameState::MapView => {}
                }
            }
            Interaction::Hovered => *color = BackgroundColor(theme::accent()),
            Interaction::None => *color = BackgroundColor(theme::accent_strong()),
        }
    }
}
