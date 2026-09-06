use bevy::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActionBinding<A> {
    pub action: A,
    pub keys: Vec<KeyCode>,
    pub buttons: Vec<GamepadButton>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActionMap<A> {
    pub bindings: Vec<ActionBinding<A>>,
    pub deadzone: f32,
}

impl<A: PartialEq> ActionMap<A> {
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.bindings.is_empty()
            || self.bindings.len() > 256
            || !self.deadzone.is_finite()
            || !(0.0..1.0).contains(&self.deadzone)
        {
            return Err("invalid action map bounds");
        }
        for (index, binding) in self.bindings.iter().enumerate() {
            if binding.keys.len() > 16
                || binding.buttons.len() > 16
                || (binding.keys.is_empty() && binding.buttons.is_empty())
                || self.bindings[..index].iter().any(|other| {
                    other.action == binding.action
                        || binding.keys.iter().any(|k| other.keys.contains(k))
                        || binding.buttons.iter().any(|b| other.buttons.contains(b))
                })
            {
                return Err("duplicate, empty or conflicting action binding");
            }
        }
        Ok(())
    }
    pub fn pressed(&self, action: &A, keys: &ButtonInput<KeyCode>, pad: Option<&Gamepad>) -> bool {
        self.bindings
            .iter()
            .filter(|b| &b.action == action)
            .any(|b| {
                b.keys.iter().any(|k| keys.pressed(*k))
                    || pad.is_some_and(|p| b.buttons.iter().any(|key| p.pressed(*key)))
            })
    }
    pub fn just_pressed(
        &self,
        action: &A,
        keys: &ButtonInput<KeyCode>,
        pad: Option<&Gamepad>,
    ) -> bool {
        self.bindings
            .iter()
            .filter(|b| &b.action == action)
            .any(|b| {
                b.keys.iter().any(|k| keys.just_pressed(*k))
                    || pad.is_some_and(|p| b.buttons.iter().any(|key| p.just_pressed(*key)))
            })
    }
    pub fn rebind(&mut self, action: &A, key: KeyCode) -> Result<(), &'static str> {
        if self
            .bindings
            .iter()
            .any(|b| &b.action != action && b.keys.contains(&key))
        {
            return Err("key already bound");
        }
        let binding = self
            .bindings
            .iter_mut()
            .find(|b| &b.action == action)
            .ok_or("unknown action")?;
        binding.keys.clear();
        binding.keys.push(key);
        Ok(())
    }
    pub fn stick(&self, pad: Option<&Gamepad>) -> Vec2 {
        let stick = pad.map_or(Vec2::ZERO, Gamepad::left_stick);
        let length = stick.length();
        let deadzone = if self.deadzone.is_finite() {
            self.deadzone.clamp(0.0, 0.95)
        } else {
            0.18
        };
        if !length.is_finite() || length <= deadzone {
            Vec2::ZERO
        } else {
            stick / length * ((length - deadzone) / (1.0 - deadzone)).min(1.0)
        }
    }
}
