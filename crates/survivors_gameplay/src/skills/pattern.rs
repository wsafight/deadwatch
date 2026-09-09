use super::payload::positive;
use serde::{Deserialize, Serialize};

pub const MAX_AREA_TARGETS: usize = 64;
pub const MAX_CHAIN_TARGETS: usize = 8;

/// Target centers, hostile actors only. A cast can hit each entity at most once.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum SkillTargeting {
    Single {
        range: f32,
    },
    Area {
        radius: f32,
        targets: u8,
    },
    TargetArea {
        range: f32,
        radius: f32,
        targets: u8,
    },
    Chain {
        range: f32,
        jump_range: f32,
        targets: u8,
        falloff: f32,
    },
}
impl SkillTargeting {
    /// Broad-phase lookup radius from the caster, including all possible chain jumps.
    pub fn reach(self) -> f32 {
        match self {
            Self::Single { range } => range,
            Self::Area { radius, .. } => radius,
            Self::TargetArea { range, radius, .. } => range + radius,
            Self::Chain {
                range,
                jump_range,
                targets,
                ..
            } => range + jump_range * f32::from(targets.saturating_sub(1)),
        }
    }
    pub fn validate(self) -> bool {
        let area = |radius, targets: u8| {
            positive(radius, 1000.0) && (1..=MAX_AREA_TARGETS).contains(&usize::from(targets))
        };
        match self {
            Self::Single { range } => positive(range, 2000.0),
            Self::Area { radius, targets } => area(radius, targets),
            Self::TargetArea {
                range,
                radius,
                targets,
            } => positive(range, 2000.0) && area(radius, targets),
            Self::Chain {
                range,
                jump_range,
                targets,
                falloff,
            } => {
                positive(range, 2000.0)
                    && positive(jump_range, 500.0)
                    && (1..=MAX_CHAIN_TARGETS).contains(&usize::from(targets))
                    && positive(falloff, 1.0)
            }
        }
    }
    pub fn maximum_targets(self) -> usize {
        match self {
            Self::Single { .. } => 1,
            Self::Area { targets, .. }
            | Self::TargetArea { targets, .. }
            | Self::Chain { targets, .. } => usize::from(targets),
        }
    }
    pub fn scale_range(self, multiplier: f32) -> Self {
        if !multiplier.is_finite() || multiplier <= 0.0 {
            return self;
        }
        match self {
            Self::Single { range } => Self::Single {
                range: range * multiplier,
            },
            Self::Area { radius, targets } => Self::Area {
                radius: radius * multiplier,
                targets,
            },
            Self::TargetArea {
                range,
                radius,
                targets,
            } => Self::TargetArea {
                range: range * multiplier,
                radius,
                targets,
            },
            Self::Chain {
                range,
                jump_range,
                targets,
                falloff,
            } => Self::Chain {
                range: range * multiplier,
                jump_range,
                targets,
                falloff,
            },
        }
    }
    pub fn scale_width(self, multiplier: f32) -> Self {
        if !multiplier.is_finite() || multiplier <= 0.0 {
            return self;
        }
        match self {
            Self::Single { range } => Self::Single {
                range: range * multiplier,
            },
            Self::Area { radius, targets } => Self::Area {
                radius: radius * multiplier,
                targets,
            },
            Self::TargetArea {
                range,
                radius,
                targets,
            } => Self::TargetArea {
                range,
                radius: radius * multiplier,
                targets,
            },
            Self::Chain {
                range,
                jump_range,
                targets,
                falloff,
            } => Self::Chain {
                range: range * multiplier,
                jump_range,
                targets,
                falloff,
            },
        }
    }
    pub fn add_targets(self, extra: i32) -> Self {
        let clamp = |targets: u8, max: usize| {
            i32::from(targets)
                .saturating_add(extra)
                .clamp(1, max as i32) as u8
        };
        match self {
            Self::Single { range } => Self::Single { range },
            Self::Area { radius, targets } => Self::Area {
                radius,
                targets: clamp(targets, MAX_AREA_TARGETS),
            },
            Self::TargetArea {
                range,
                radius,
                targets,
            } => Self::TargetArea {
                range,
                radius,
                targets: clamp(targets, MAX_AREA_TARGETS),
            },
            Self::Chain {
                range,
                jump_range,
                targets,
                falloff,
            } => Self::Chain {
                range,
                jump_range,
                targets: clamp(targets, MAX_CHAIN_TARGETS),
                falloff,
            },
        }
    }
    pub fn area_radius(self) -> Option<f32> {
        match self {
            Self::Area { radius, .. } | Self::TargetArea { radius, .. } => Some(radius),
            _ => None,
        }
    }
}
