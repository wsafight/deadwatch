use serde::{Deserialize, Serialize};
use survivors_core::DamageKind;

/// Serializable damage semantics, independent of the presentation preset.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SkillDamage {
    #[default]
    Physical,
    Fire,
    Pure,
}
impl From<SkillDamage> for DamageKind {
    fn from(value: SkillDamage) -> Self {
        match value {
            SkillDamage::Physical => Self::Physical,
            SkillDamage::Fire => Self::Fire,
            SkillDamage::Pure => Self::Pure,
        }
    }
}

/// Built-in status intents. Hosts decide periodic damage, movement and stacking policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SkillStatus {
    Burning,
    Chilled,
    Shocked,
    Marked,
    Fragile,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SkillPayload {
    pub damage: f32,
    #[serde(default)]
    pub damage_kind: SkillDamage,
    #[serde(default)]
    pub status: Option<SkillStatus>,
    #[serde(default)]
    pub duration: f32,
    #[serde(default)]
    pub lifesteal: f32,
}
impl SkillPayload {
    pub fn physical(damage: f32) -> Self {
        Self {
            damage,
            damage_kind: SkillDamage::Physical,
            status: None,
            duration: 0.0,
            lifesteal: 0.0,
        }
    }
    pub fn validate(self) -> bool {
        positive(self.damage, 10000.0)
            && self.lifesteal.is_finite()
            && (0.0..=1.0).contains(&self.lifesteal)
            && if self.status.is_some() {
                positive(self.duration, 10.0)
            } else {
                self.duration == 0.0
            }
    }
}

pub(super) fn positive(value: f32, maximum: f32) -> bool {
    value.is_finite() && value > 0.0 && value <= maximum
}
