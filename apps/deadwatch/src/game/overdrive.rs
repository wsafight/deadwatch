use super::{
    DamageApplied, DamageSource, EnemySpatialIndex, Health, Player, PlayerBuild, RunKit,
    WorldPosition, identity,
};
use bevy::prelude::*;
use survivors_gameplay::skills::{
    CastOrigin, Overdrive, SkillCastHit, SkillFeedback, SkillTargets, cast_with_targets,
};

pub fn charge_overdrive(
    mut defeated: MessageReader<survivors_gameplay::ActorDefeated>,
    mut applied: MessageReader<DamageApplied>,
    kit: Res<RunKit>,
    build: Res<PlayerBuild>,
    mut overdrive: ResMut<Overdrive>,
) {
    let rate = build.value("overdrive_charge").unwrap_or(1.0).max(0.1);
    let firing = overdrive.busy > 0.0;
    for event in defeated.read() {
        let amount = match event.importance {
            2 => 0.20,
            1 => 0.08,
            _ => 0.04,
        };
        overdrive.charge(amount * rate, kit.cascade, firing);
    }
    for hit in applied.read() {
        if matches!(
            hit.source,
            DamageSource::EnemyContact | DamageSource::Burning
        ) {
            continue;
        }
        if hit.amount >= 40.0 {
            overdrive.charge(0.01 * rate, kit.cascade, firing);
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn tick_overdrive(
    time: Res<Time<Fixed>>,
    index: Res<EnemySpatialIndex>,
    mut overdrive: ResMut<Overdrive>,
    mut actors: Query<
        (
            Entity,
            &WorldPosition,
            &Health,
            &survivors_core::Allegiance,
            &mut survivors_gameplay::combat::Barrier,
        ),
        With<Player>,
    >,
    targets: Query<(
        &WorldPosition,
        &Health,
        &survivors_core::Allegiance,
        &identity::SimId,
    )>,
    mut damage: MessageWriter<SkillCastHit>,
    mut feedback: MessageWriter<SkillFeedback>,
) {
    overdrive.tick(time.delta_secs());
    if !overdrive.ready() {
        return;
    }
    let Ok((actor, position, health, allegiance, mut barrier)) = actors.single_mut() else {
        return;
    };
    if health.current <= 0.0 {
        return;
    }
    let Some(level) = overdrive.fire() else {
        return;
    };
    if let survivors_gameplay::skills::SkillEffect::Barrier { capacity } = level.effect {
        let current = barrier.capacity();
        barrier.configure(capacity.max(current));
        barrier.refill();
        return;
    }
    let candidates: Vec<_> = index
        .nearby(position.0, level.effect.reach())
        .filter_map(|entity| {
            let (pos, hp, all, id) = targets.get(entity).ok()?;
            Some(survivors_gameplay::targeting::TargetCandidate {
                id: entity,
                stable_id: id.0,
                position: pos.0,
                health: hp.current,
                allegiance: Some(*all),
            })
        })
        .collect();
    let origin = CastOrigin {
        actor,
        position: position.0,
        allegiance: *allegiance,
    };
    let mut hits = Vec::new();
    let mut visuals = Vec::new();
    let mut selection = SkillTargets::default();
    cast_with_targets(
        &origin,
        level.effect,
        &candidates,
        &mut selection,
        &mut hits,
        &mut visuals,
    );
    damage.write_batch(hits.iter().map(|hit| SkillCastHit {
        actor,
        skill: 0,
        allegiance: *allegiance,
        hit: *hit,
    }));
    feedback.write_batch(visuals.iter().copied());
}
