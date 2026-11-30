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
