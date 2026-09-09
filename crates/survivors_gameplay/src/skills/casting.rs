use super::{
    SkillDamage, SkillEffect, SkillKind, SkillStatus, SkillTargeting, SkillTargets,
    select_skill_targets,
};
use crate::targeting::TargetCandidate;
use bevy::prelude::*;
use survivors_core::Allegiance;

pub struct CastOrigin {
    pub actor: Entity,
    pub position: Vec2,
    pub allegiance: Allegiance,
}
#[derive(Debug, Clone, Copy)]
pub struct SkillHit {
    pub target: Entity,
    pub position: Vec2,
    pub stable_id: u64,
    pub damage: f32,
    /// Presentation preset only. Do not derive damage or status semantics from it.
    pub kind: SkillKind,
    pub duration: f32,
    pub damage_kind: SkillDamage,
    pub status: Option<SkillStatus>,
    pub lifesteal: f32,
}
#[derive(Message, Debug, Clone, Copy)]
pub struct SkillFeedback {
    pub actor: Entity,
    pub kind: SkillKind,
    pub from: Vec2,
    pub to: Vec2,
    pub radius: f32,
}

/// Compatibility entry point with stack scratch. Outputs are cleared even on rejection.
/// Target selection is independent of payload and visual style; no health mutation occurs.
pub fn cast(
    origin: &CastOrigin,
    effect: SkillEffect,
    candidates: &[TargetCandidate<Entity>],
    hits: &mut Vec<SkillHit>,
    visuals: &mut Vec<SkillFeedback>,
) -> bool {
    cast_with_targets(
        origin,
        effect,
        candidates,
        &mut SkillTargets::default(),
        hits,
        visuals,
    )
}

/// Reuses bounded selection scratch. Areas hit at most 64 actors; chains at most 8.
/// One hit per entity per cast, no chained recasts or per-target heap allocation.
pub fn cast_with_targets(
    origin: &CastOrigin,
    effect: SkillEffect,
    candidates: &[TargetCandidate<Entity>],
    targets: &mut SkillTargets,
    hits: &mut Vec<SkillHit>,
    visuals: &mut Vec<SkillFeedback>,
) -> bool {
    hits.clear();
    visuals.clear();
    targets.clear();
    if !effect.validate() {
        return false;
    }
    let (Some(pattern), Some(payload)) = (effect.targeting(), effect.payload()) else {
        return false;
    };
    select_skill_targets(origin, pattern, candidates, targets);
    let mut damage = payload.damage;
    for target in targets.iter() {
        hits.push(SkillHit {
            target: target.entity,
            position: target.position,
            stable_id: target.stable_id,
            damage,
            kind: effect.kind(),
            duration: payload.duration,
            damage_kind: payload.damage_kind,
            status: payload.status,
            lifesteal: payload.lifesteal,
        });
        if let SkillTargeting::Chain { falloff, .. } = pattern {
            // Keep successive multiplication identical to the legacy lightning calculation.
            damage *= falloff;
        }
        if pattern.area_radius().is_none() {
            visuals.push(SkillFeedback {
                actor: origin.actor,
                kind: effect.kind(),
                from: target.from,
                to: target.position,
                radius: 0.0,
            });
        }
    }
    if !hits.is_empty()
        && let (Some(radius), Some(center)) = (pattern.area_radius(), targets.center())
    {
        visuals.push(SkillFeedback {
            actor: origin.actor,
            kind: effect.kind(),
            from: origin.position,
            to: center,
            radius,
        });
    }
    !hits.is_empty()
}
