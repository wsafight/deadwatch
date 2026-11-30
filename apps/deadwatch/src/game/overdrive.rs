use super::{
    DamageApplied, DamageSource, EnemySpatialIndex, Health, Player, PlayerBuild, RunKit, RunStats,
    WorldPosition, identity, input::InputFrame, profile::Profile,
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
    profile: Res<Profile>,
    mut input: ResMut<InputFrame>,
    mut overdrive: ResMut<Overdrive>,
    mut stats: ResMut<RunStats>,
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
    let pressed = std::mem::take(&mut input.overdrive);
    if !overdrive.ready() {
        return;
    }
    let auto = profile.data().overdrive_auto;
    if !auto && !pressed {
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
    match overdrive.id.as_ref().map(|id| id.as_str()) {
        Some("whiteout") => overdrive.whiteout = 3.0,
        Some("bulwark") => overdrive.bulwark = 3.0,
        _ => {}
    }
    if let survivors_gameplay::skills::SkillEffect::Barrier { capacity } = level.effect {
        let current = barrier.capacity();
        barrier.configure(capacity.max(current));
        barrier.refill();
        if overdrive
            .id
            .as_ref()
            .is_some_and(|id| id.as_str() == "bastion")
        {
            overdrive.pending_heal += 24.0;
            stats.unique_healing += 24.0;
        }
        return;
    }
    let mut candidates: Vec<_> = index
        .nearby(position.0, level.effect.reach())
        .filter_map(|entity| {
            let (pos, hp, all, id) = targets.get(entity).ok()?;
            Some(survivors_gameplay::targeting::TargetCandidate {
                id: entity,
                stable_id: id.0,
                position: pos.0,
                health: if overdrive
                    .id
                    .as_ref()
                    .is_some_and(|id| id.as_str() == "execute")
                {
                    if hp.max > 0.0 {
                        hp.current / hp.max
                    } else {
                        1.0
                    }
                } else {
                    hp.current
                },
                allegiance: Some(*all),
            })
        })
        .collect();
    if overdrive
        .id
        .as_ref()
        .is_some_and(|id| id.as_str() == "execute")
        && let Some(weakest) = candidates
            .iter()
            .min_by(|a, b| {
                a.health
                    .total_cmp(&b.health)
                    .then(a.stable_id.cmp(&b.stable_id))
            })
            .cloned()
    {
        candidates.retain(|c| c.id == weakest.id);
    }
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
    stats.overdrive_damage += hits.iter().map(|hit| hit.damage).sum::<f32>();
    damage.write_batch(hits.iter().map(|hit| SkillCastHit {
        actor,
        skill: 0,
        allegiance: *allegiance,
        hit: *hit,
    }));
    feedback.write_batch(visuals.iter().copied());
}
