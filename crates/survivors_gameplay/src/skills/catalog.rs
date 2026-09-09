use super::{SkillDamage, SkillPayload, SkillStatus, SkillTargeting};
use crate::content::ContentId;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SkillKind {
    Lightning,
    Frost,
    Meteor,
    Barrier,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum SkillEffect {
    Lightning {
        damage: f32,
        range: f32,
        jump_range: f32,
        targets: u8,
        falloff: f32,
    },
    Frost {
        damage: f32,
        radius: f32,
        duration: f32,
    },
    Meteor {
        damage: f32,
        range: f32,
        radius: f32,
        burn: f32,
    },
    Barrier {
        capacity: f32,
    },
    Composed {
        targeting: SkillTargeting,
        payload: SkillPayload,
        visual: SkillKind,
    },
}
impl SkillEffect {
    pub fn kind(self) -> SkillKind {
        match self {
            Self::Lightning { .. } => SkillKind::Lightning,
            Self::Frost { .. } => SkillKind::Frost,
            Self::Meteor { .. } => SkillKind::Meteor,
            Self::Barrier { .. } => SkillKind::Barrier,
            Self::Composed { visual, .. } => visual,
        }
    }
    pub fn reach(self) -> f32 {
        self.targeting().map_or(0.0, SkillTargeting::reach)
    }
    pub fn is_offensive(self) -> bool {
        !self.is_barrier()
    }
    pub fn targeting(self) -> Option<SkillTargeting> {
        Some(match self {
            Self::Lightning {
                range,
                jump_range,
                targets,
                falloff,
                ..
            } => SkillTargeting::Chain {
                range,
                jump_range,
                targets,
                falloff,
            },
            Self::Frost { radius, .. } => SkillTargeting::Area {
                radius,
                targets: 64,
            },
            Self::Meteor { range, radius, .. } => SkillTargeting::TargetArea {
                range,
                radius,
                targets: 64,
            },
            Self::Barrier { .. } => return None,
            Self::Composed { targeting, .. } => targeting,
        })
    }
    pub fn payload(self) -> Option<SkillPayload> {
        Some(match self {
            Self::Lightning { damage, .. } => SkillPayload::physical(damage),
            Self::Frost {
                damage, duration, ..
            } => SkillPayload {
                status: Some(SkillStatus::Chilled),
                duration,
                ..SkillPayload::physical(damage)
            },
            Self::Meteor { damage, burn, .. } => SkillPayload {
                damage,
                damage_kind: SkillDamage::Fire,
                status: Some(SkillStatus::Burning),
                duration: burn,
                lifesteal: 0.0,
            },
            Self::Barrier { .. } => return None,
            Self::Composed { payload, .. } => payload,
        })
    }
    pub fn scale_range(self, multiplier: f32) -> Self {
        if !multiplier.is_finite() || (multiplier - 1.0).abs() < f32::EPSILON {
            return self;
        }
        match self {
            Self::Lightning {
                damage,
                range,
                jump_range,
                targets,
                falloff,
            } => Self::Lightning {
                damage,
                range: range * multiplier,
                jump_range,
                targets,
                falloff,
            },
            Self::Frost {
                damage,
                radius,
                duration,
            } => Self::Frost {
                damage,
                radius: radius * multiplier,
                duration,
            },
            Self::Meteor {
                damage,
                range,
                radius,
                burn,
            } => Self::Meteor {
                damage,
                range: range * multiplier,
                radius,
                burn,
            },
            Self::Barrier { .. } => self,
            Self::Composed {
                targeting,
                payload,
                visual,
            } => Self::Composed {
                targeting: targeting.scale_range(multiplier),
                payload,
                visual,
            },
        }
    }
    pub fn is_barrier(self) -> bool {
        matches!(self, Self::Barrier { .. })
            || matches!(self, Self::Composed { visual, .. } if visual == SkillKind::Barrier)
    }
    pub fn barrier_capacity(self) -> Option<f32> {
        match self {
            Self::Barrier { capacity } => Some(capacity),
            Self::Composed {
                visual: SkillKind::Barrier,
                payload,
                ..
            } => Some(payload.damage),
            _ => None,
        }
    }
    pub fn scale_damage(self, multiplier: f32) -> Self {
        if !multiplier.is_finite() || (multiplier - 1.0).abs() < f32::EPSILON {
            return self;
        }
        match self {
            Self::Lightning {
                damage,
                range,
                jump_range,
                targets,
                falloff,
            } => Self::Lightning {
                damage: damage * multiplier,
                range,
                jump_range,
                targets,
                falloff,
            },
            Self::Frost {
                damage,
                radius,
                duration,
            } => Self::Frost {
                damage: damage * multiplier,
                radius,
                duration,
            },
            Self::Meteor {
                damage,
                range,
                radius,
                burn,
            } => Self::Meteor {
                damage: damage * multiplier,
                range,
                radius,
                burn,
            },
            Self::Barrier { capacity } => Self::Barrier {
                capacity: capacity * multiplier,
            },
            Self::Composed {
                targeting,
                mut payload,
                visual,
            } => {
                payload.damage *= multiplier;
                Self::Composed {
                    targeting,
                    payload,
                    visual,
                }
            }
        }
    }
    pub fn scale_width(self, multiplier: f32) -> Self {
        if !multiplier.is_finite() || (multiplier - 1.0).abs() < f32::EPSILON {
            return self;
        }
        match self {
            Self::Lightning {
                damage,
                range,
                jump_range,
                targets,
                falloff,
            } => Self::Lightning {
                damage,
                range: range * multiplier,
                jump_range,
                targets,
                falloff,
            },
            Self::Frost {
                damage,
                radius,
                duration,
            } => Self::Frost {
                damage,
                radius: radius * multiplier,
                duration,
            },
            Self::Meteor {
                damage,
                range,
                radius,
                burn,
            } => Self::Meteor {
                damage,
                range,
                radius: radius * multiplier,
                burn,
            },
            Self::Barrier { .. } => self,
            Self::Composed {
                targeting,
                payload,
                visual,
            } => Self::Composed {
                targeting: targeting.scale_width(multiplier),
                payload,
                visual,
            },
        }
    }
    pub fn add_targets(self, extra: i32) -> Self {
        if extra == 0 {
            return self;
        }
        match self {
            Self::Lightning {
                damage,
                range,
                jump_range,
                targets,
                falloff,
            } => Self::Lightning {
                damage,
                range,
                jump_range,
                targets: i32::from(targets)
                    .saturating_add(extra)
                    .clamp(1, super::MAX_CHAIN_TARGETS as i32) as u8,
                falloff,
            },
            Self::Frost { .. } | Self::Meteor { .. } | Self::Barrier { .. } => self,
            Self::Composed {
                targeting,
                payload,
                visual,
            } => Self::Composed {
                targeting: targeting.add_targets(extra),
                payload,
                visual,
            },
        }
    }
    pub fn with_lifesteal(self, lifesteal: f32) -> Self {
        self.map_payload(|mut payload| {
            payload.lifesteal = (payload.lifesteal + lifesteal).clamp(0.0, 1.0);
            payload
        })
    }
    pub fn with_pure(self) -> Self {
        self.map_payload(|mut payload| {
            payload.damage_kind = SkillDamage::Pure;
            payload
        })
    }
    pub fn with_status(self, status: SkillStatus, extra: f32) -> Self {
        if extra <= 0.0 || !extra.is_finite() {
            return self;
        }
        self.map_payload(|mut payload| {
            match payload.status {
                Some(current) if current == status => {
                    payload.duration = (payload.duration + extra).min(10.0);
                }
                None => {
                    payload.status = Some(status);
                    payload.duration = extra.min(10.0);
                }
                Some(_) => {}
            }
            payload
        })
    }
    fn map_payload(self, map: impl FnOnce(SkillPayload) -> SkillPayload) -> Self {
        if self.is_barrier() {
            return self;
        }
        Self::Composed {
            targeting: self
                .targeting()
                .unwrap_or(SkillTargeting::Single { range: 1.0 }),
            payload: map(self
                .payload()
                .unwrap_or_else(|| SkillPayload::physical(1.0))),
            visual: self.kind(),
        }
    }
    pub fn validate(self) -> bool {
        if let Self::Barrier { capacity } = self {
            super::payload::positive(capacity, 10000.0)
        } else {
            self.kind() != SkillKind::Barrier
                && self.targeting().is_some_and(SkillTargeting::validate)
                && self.payload().is_some_and(SkillPayload::validate)
        }
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkillRole {
    #[default]
    Active,
    Overdrive,
    Unique,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkillTrigger {
    #[default]
    Auto,
    OnHit,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SkillLevel {
    pub cooldown: f32,
    pub effect: SkillEffect,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SkillDefinition {
    pub id: ContentId,
    pub name: String,
    pub levels: Vec<SkillLevel>,
    #[serde(default)]
    pub role: SkillRole,
    #[serde(default)]
    pub trigger: SkillTrigger,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SkillCatalog {
    pub skills: Vec<SkillDefinition>,
}
impl SkillCatalog {
    pub fn validate(&self) -> Result<(), String> {
        if self.skills.len() > 32 {
            return Err("skill catalog exceeds 32 entries".into());
        }
        let mut ids = BTreeSet::new();
        for skill in &self.skills {
            if !ids.insert(&skill.id)
                || skill.name.trim().is_empty()
                || skill.name.len() > 48
                || skill.levels.is_empty()
                || skill.levels.len() > 10
            {
                return Err(format!("invalid skill definition: {}", skill.id.as_str()));
            }
            let kind = skill.levels[0].effect.kind();
            if skill.levels.iter().any(|level| {
                !level.effect.validate()
                    || level.effect.kind() != kind
                    || !level.cooldown.is_finite()
                    || !(0.25..=60.0).contains(&level.cooldown)
            }) {
                return Err(format!("invalid skill level: {}", skill.id.as_str()));
            }
        }
        Ok(())
    }
}
