//! Configurable automatic skills. Hosts supply spatial candidates and resolve damage/statuses.
mod casting;
mod catalog;
#[cfg(test)]
mod composition_tests;
mod evolution;
mod overdrive;
mod pattern;
mod payload;
mod resolve;
mod runtime;
mod selection;
mod state;
#[cfg(test)]
mod tests;

pub use crate::combat::Barrier;
pub use casting::{CastOrigin, SkillFeedback, SkillHit, cast, cast_with_targets};
pub use catalog::{
    SkillCatalog, SkillDefinition, SkillEffect, SkillKind, SkillLevel, SkillRole, SkillTrigger,
};
pub use evolution::{SkillEvolution, SkillEvolutionCatalog, evolved_skill};
pub use overdrive::Overdrive;
pub use pattern::{MAX_AREA_TARGETS, MAX_CHAIN_TARGETS, SkillTargeting};
pub use payload::{SkillDamage, SkillPayload, SkillStatus};
pub use resolve::{ResolvedSkill, SkillAugment, apply_augment, resolve_skill_level};
pub use runtime::{
    OnHitPending, SkillCastHit, SkillPlugin, SkillSet, SkillSpatialIndex, SkillWork, tick_skills,
};
pub use selection::{SkillTarget, SkillTargets, select_skill_targets};
pub use state::{SkillBook, SkillSlot};
