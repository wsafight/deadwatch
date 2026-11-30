use super::profile::Profile;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use survivors_core::{ActionBinding, ActionMap};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Action {
    Up,
    Down,
    Left,
    Right,
    Pause,
    Restart,
    Dodge,
    Overdrive,
}
pub fn default_bindings() -> ActionMap<Action> {
    ActionMap {
        deadzone: 0.18,
        bindings: vec![
            ActionBinding {
                action: Action::Up,
                keys: vec![KeyCode::KeyW, KeyCode::ArrowUp],
                buttons: vec![GamepadButton::DPadUp],
            },
            ActionBinding {
                action: Action::Down,
                keys: vec![KeyCode::KeyS, KeyCode::ArrowDown],
                buttons: vec![GamepadButton::DPadDown],
            },
            ActionBinding {
                action: Action::Left,
                keys: vec![KeyCode::KeyA, KeyCode::ArrowLeft],
                buttons: vec![GamepadButton::DPadLeft],
            },
            ActionBinding {
                action: Action::Right,
                keys: vec![KeyCode::KeyD, KeyCode::ArrowRight],
                buttons: vec![GamepadButton::DPadRight],
            },
            ActionBinding {
                action: Action::Pause,
                keys: vec![KeyCode::Escape],
                buttons: vec![GamepadButton::Start],
            },
            ActionBinding {
                action: Action::Restart,
                keys: vec![KeyCode::KeyR],
                buttons: vec![GamepadButton::South],
            },
            ActionBinding {
                action: Action::Dodge,
                keys: vec![KeyCode::Space],
                buttons: vec![GamepadButton::East],
            },
            ActionBinding {
                action: Action::Overdrive,
                keys: vec![KeyCode::KeyQ],
                buttons: vec![GamepadButton::West],
            },
        ],
    }
}

#[derive(Resource, Default)]
pub struct InputFrame {
    pub movement: Vec2,
    pub pause: bool,
    pub restart: bool,
    pub dodge: bool,
    pub overdrive: bool,
}
#[derive(Resource, Default)]
pub struct InputEditing(pub Option<Action>);
#[derive(Resource, Default)]
pub struct InputSuppressed(pub bool);

pub fn sample_input(
    keys: Res<ButtonInput<KeyCode>>,
    pads: Query<&Gamepad>,
    profile: Res<Profile>,
    editing: Res<InputEditing>,
    suppressed: Res<InputSuppressed>,
    mut frame: ResMut<InputFrame>,
) {
    if editing.0.is_some() || suppressed.0 {
        *frame = InputFrame::default();
        return;
    }
    let pad = pads.iter().next();
    let map = &profile.data().bindings;
    let axis = |negative, positive| {
        u8::from(map.pressed(&positive, &keys, pad)) as f32
            - u8::from(map.pressed(&negative, &keys, pad)) as f32
    };
    let movement = Vec2::new(
        axis(Action::Left, Action::Right),
        axis(Action::Down, Action::Up),
    ) + map.stick(pad);
    frame.movement = movement.clamp_length_max(1.0);
    frame.pause = map.just_pressed(&Action::Pause, &keys, pad);
    frame.restart = map.just_pressed(&Action::Restart, &keys, pad);
    // Latch FixedUpdate edge actions so high-FPS render frames never drop Space / Q presses.
    frame.dodge |=
        map.just_pressed(&Action::Dodge, &keys, pad) || keys.just_pressed(KeyCode::Space);
    frame.overdrive |=
        map.just_pressed(&Action::Overdrive, &keys, pad) || keys.just_pressed(KeyCode::KeyQ);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::profile::{Profile, ProfileData};

    fn harness() -> App {
        // No InputPlugin: tests drive ButtonInput manually and call `clear`
        // to simulate the per-frame just_pressed reset the plugin performs.
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<InputFrame>()
            .init_resource::<InputEditing>()
            .init_resource::<InputSuppressed>()
            .insert_resource(Profile::memory(ProfileData::default()))
            .add_systems(Update, sample_input);
        app
    }

    #[test]
    fn default_bindings_are_valid_and_cover_every_action() {
        let map = default_bindings();
        map.validate().unwrap();
        for action in [
            Action::Up,
            Action::Down,
            Action::Left,
            Action::Right,
            Action::Pause,
            Action::Restart,
            Action::Dodge,
            Action::Overdrive,
        ] {
            assert!(
                map.bindings.iter().any(|b| b.action == action),
                "{action:?} must be bound"
            );
        }
    }

    #[test]
    fn opposing_directions_cancel_and_diagonals_stay_unit_length() {
        let mut app = harness();
        {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.press(KeyCode::KeyW);
            keys.press(KeyCode::KeyS);
        }
        app.update();
        assert_eq!(app.world().resource::<InputFrame>().movement, Vec2::ZERO);

        {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.release(KeyCode::KeyS);
            keys.press(KeyCode::KeyD);
        }
        app.update();
        let movement = app.world().resource::<InputFrame>().movement;
        assert!(movement.length() <= 1.0 + 1e-6);
        assert!(movement.x > 0.0 && movement.y > 0.0);
    }

    #[test]
    fn editing_or_suppressed_input_zeroes_the_frame() {
        for (editing, suppressed) in [(Some(Action::Dodge), false), (None, true)] {
            let mut app = harness();
            app.world_mut().resource_mut::<InputEditing>().0 = editing;
            app.world_mut().resource_mut::<InputSuppressed>().0 = suppressed;
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(KeyCode::KeyW);
            app.update();
            let frame = app.world().resource::<InputFrame>();
            assert_eq!(frame.movement, Vec2::ZERO);
            assert!(!frame.pause && !frame.dodge && !frame.overdrive);
        }
    }

    #[test]
    fn edge_actions_latch_until_consumed() {
        let mut app = harness();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Space);
        app.update();
        assert!(app.world().resource::<InputFrame>().dodge);
        // The latched flag survives frames where nothing new is pressed.
        {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.release(KeyCode::Space);
            keys.clear();
        }
        app.update();
        assert!(app.world().resource::<InputFrame>().dodge);
        // Clearing it manually (as the fixed-update consumer does) resets the latch.
        app.world_mut().resource_mut::<InputFrame>().dodge = false;
        app.update();
        assert!(!app.world().resource::<InputFrame>().dodge);
    }
}
