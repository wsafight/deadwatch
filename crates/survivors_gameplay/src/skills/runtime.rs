use super::*;
use crate::{SimId, targeting::TargetCandidate};
use bevy::prelude::*;
use std::marker::PhantomData;
use survivors_core::{Allegiance, Health, SimulationStage, WorldPosition};
#[cfg(test)]
mod tests;

/// Host-owned spatial lookup. Only query the index when a skill is ready to cast.
/// Candidates must have WorldPosition, Health, Allegiance and a unique, stable SimId.
pub trait SkillSpatialIndex: Resource {
    fn candidates(&self, origin: Vec2, range: f32) -> impl Iterator<Item = Entity>;
}
#[derive(Resource, Debug, Default)]
pub struct OnHitPending {
    actors: Vec<Entity>,
}
impl OnHitPending {
    pub fn notify(&mut self, actor: Entity) {
        if !self.actors.contains(&actor) {
            self.actors.push(actor);
        }
    }
}

#[derive(Message, Debug, Clone, Copy)]
pub struct SkillCastHit {
    pub actor: Entity,
    /// Index into the caster's synchronized catalog, not its compact learned slots.
    pub skill: usize,
    pub allegiance: Allegiance,
    pub hit: SkillHit,
}
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SkillSet {
    Cast,
}
/// Install once per world. The host inserts its index and gates SkillSet::Cast or
/// SimulationStage::Attack with its own session condition. Does not own game state.
pub struct SkillPlugin<I: SkillSpatialIndex>(PhantomData<fn() -> I>);
impl<I: SkillSpatialIndex> Default for SkillPlugin<I> {
    fn default() -> Self {
        Self(PhantomData)
    }
}
impl<I: SkillSpatialIndex> Plugin for SkillPlugin<I> {
    fn build(&self, app: &mut App) {
        app.init_resource::<OnHitPending>()
            .add_message::<SkillCastHit>()
            .add_message::<SkillFeedback>()
            .configure_sets(FixedUpdate, SkillSet::Cast.in_set(SimulationStage::Attack))
            .add_systems(FixedUpdate, tick_skills::<I>.in_set(SkillSet::Cast));
    }
}

#[derive(Default)]
pub struct SkillWork {
    actors: Vec<(u64, Entity)>,
    candidates: Vec<TargetCandidate<Entity>>,
    targets: SkillTargets,
    hits: Vec<SkillHit>,
    visuals: Vec<SkillFeedback>,
}
#[allow(clippy::type_complexity)]
pub fn tick_skills<I: SkillSpatialIndex>(
    time: Res<Time<Fixed>>,
    index: Res<I>,
    mut pending: ResMut<OnHitPending>,
    mut actors: Query<(
        Entity,
        &WorldPosition,
        &Health,
        &Allegiance,
        &SimId,
        &mut SkillBook,
        &mut Barrier,
    )>,
    targets: Query<(&WorldPosition, &Health, &Allegiance, &SimId)>,
    mut damage: MessageWriter<SkillCastHit>,
    mut feedback: MessageWriter<SkillFeedback>,
    mut scratch: Local<SkillWork>,
) {
    let dt = time.delta_secs();
    if !dt.is_finite() || dt <= 0.0 {
        return;
    }
    let SkillWork {
        actors: ordered,
        candidates,
        targets: selection,
        hits,
        visuals,
    } = &mut *scratch;
    let on_hit = std::mem::take(&mut pending.actors);
    ordered.clear();
    ordered.extend(actors.iter().map(|actor| (actor.4.0, actor.0)));
    ordered.sort_unstable();
    for &(_, actor) in ordered.iter() {
        let Ok((_, position, health, allegiance, _, mut book, mut barrier)) = actors.get_mut(actor)
        else {
            continue;
        };
        if !health.current.is_finite() || health.current <= 0.0 || !position.0.is_finite() {
            continue;
        }
        let capacity = book.barrier_capacity();
        if barrier.capacity() != capacity {
            barrier.configure(capacity);
        }
        for slot in book.slots_mut() {
            slot.tick(dt);
            if !slot.ready() {
                continue;
            }
            let on_hit_ready =
                slot.trigger == SkillTrigger::OnHit && on_hit.iter().any(|id| *id == actor);
            if slot.trigger != SkillTrigger::Auto && !on_hit_ready {
                continue;
            }
            if let SkillEffect::Barrier { .. } = slot.level.effect {
                if barrier.refill() {
                    feedback.write(SkillFeedback {
                        actor,
                        kind: SkillKind::Barrier,
                        from: position.0,
                        to: position.0,
                        radius: 32.0,
                    });
                }
                slot.trigger(true);
                continue;
            }
            candidates.clear();
            candidates.extend(
                index
                    .candidates(position.0, slot.level.effect.reach())
                    .filter_map(|entity| {
                        let (position, health, allegiance, id) = targets.get(entity).ok()?;
                        Some(TargetCandidate {
                            id: entity,
                            stable_id: id.0,
                            position: position.0,
                            health: health.current,
                            allegiance: Some(*allegiance),
                        })
                    }),
            );
            let origin = CastOrigin {
                actor,
                position: position.0,
                allegiance: *allegiance,
            };
            slot.trigger(cast_with_targets(
                &origin,
                slot.level.effect,
                candidates,
                selection,
                hits,
                visuals,
            ));
            damage.write_batch(hits.iter().map(|hit| SkillCastHit {
                actor,
                skill: slot.catalog_index,
                allegiance: *allegiance,
                hit: *hit,
            }));
            feedback.write_batch(visuals.iter().copied());
        }
    }
}
