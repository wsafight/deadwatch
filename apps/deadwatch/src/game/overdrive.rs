use super::{
    DamageApplied, DamageSource, EnemySpatialIndex, GameplayConfig, Health, Player, PlayerBuild,
    RunKit, RunStats, WorldPosition, identity, input::InputFrame, profile::Profile,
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
    config: Res<GameplayConfig>,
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
        if hit.amount >= config.player.overdrive_hit_threshold {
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

#[cfg(test)]
mod tests {
    use super::*;
    use survivors_gameplay::ActorDefeated;

    fn charge_app() -> App {
        let mut app = App::new();
        app.init_resource::<RunKit>()
            .init_resource::<PlayerBuild>()
            .init_resource::<GameplayConfig>()
            .init_resource::<Overdrive>()
            .add_message::<ActorDefeated>()
            .add_message::<DamageApplied>()
            .add_systems(Update, charge_overdrive);
        app
    }

    fn defeat(app: &mut App, importance: u8) {
        app.world_mut().write_message(ActorDefeated {
            position: Vec2::ZERO,
            importance,
        });
    }

    #[test]
    fn kills_charge_the_meter_by_importance() {
        let mut app = charge_app();
        defeat(&mut app, 0);
        app.update();
        let energy = app.world().resource::<Overdrive>().energy;
        assert!((energy - 0.04).abs() < 0.0001);
        defeat(&mut app, 1);
        defeat(&mut app, 2);
        app.update();
        let energy = app.world().resource::<Overdrive>().energy;
        assert!((energy - 0.32).abs() < 0.0001);
    }

    #[test]
    fn stored_charges_bank_when_energy_fills() {
        let mut app = charge_app();
        for _ in 0..25 {
            defeat(&mut app, 0);
        }
        app.update();
        let overdrive = app.world().resource::<Overdrive>();
        assert_eq!(overdrive.stored, 1, "25 x 0.04 = 1.0 banks one charge");
    }

    #[test]
    fn enemy_contact_and_burning_damage_never_charge() {
        let mut app = charge_app();
        for source in [DamageSource::EnemyContact, DamageSource::Burning] {
            app.world_mut().write_message(DamageApplied {
                target: Entity::PLACEHOLDER,
                amount: 1000.0,
                source,
                fatal: true,
            });
        }
        app.update();
        assert_eq!(app.world().resource::<Overdrive>().energy, 0.0);
        assert_eq!(app.world().resource::<Overdrive>().stored, 0);
    }

    #[test]
    fn large_player_hits_charge_but_small_hits_do_not() {
        let mut app = charge_app();
        app.world_mut().write_message(DamageApplied {
            target: Entity::PLACEHOLDER,
            amount: 39.9,
            source: DamageSource::Weapon {
                index: 0,
                orbital: false,
            },
            fatal: false,
        });
        app.update();
        assert_eq!(app.world().resource::<Overdrive>().energy, 0.0);
        app.world_mut().write_message(DamageApplied {
            target: Entity::PLACEHOLDER,
            amount: 40.0,
            source: DamageSource::Weapon {
                index: 0,
                orbital: false,
            },
            fatal: false,
        });
        app.update();
        assert!((app.world().resource::<Overdrive>().energy - 0.01).abs() < 0.0001);
    }

    #[test]
    fn firing_without_cascade_blocks_charge_gain() {
        let mut app = charge_app();
        app.world_mut().resource_mut::<Overdrive>().busy = 2.0;
        defeat(&mut app, 2);
        app.update();
        assert_eq!(app.world().resource::<Overdrive>().energy, 0.0);
        // Cascade relics allow charging while the overdrive is firing.
        app.world_mut().resource_mut::<RunKit>().cascade = 3;
        defeat(&mut app, 2);
        app.update();
        assert!(app.world().resource::<Overdrive>().energy > 0.0);
    }

    #[test]
    fn overdrive_tick_ignores_nonpositive_or_nonfinite_deltas() {
        let mut overdrive = Overdrive {
            busy: 2.0,
            whiteout: 1.0,
            bulwark: 1.0,
            ..Default::default()
        };
        overdrive.tick(f32::NAN);
        overdrive.tick(-1.0);
        assert_eq!(overdrive.busy, 2.0);
        overdrive.tick(1.5);
        assert!((overdrive.busy - 0.5).abs() < 0.0001);
    }

    #[test]
    fn charge_rejects_nonfinite_or_negative_amounts() {
        let mut overdrive = Overdrive::default();
        overdrive.charge(f32::NAN, 0, false);
        overdrive.charge(-5.0, 0, false);
        assert_eq!(overdrive.energy, 0.0);
        assert_eq!(overdrive.stored, 0);
    }

    #[test]
    fn stored_capacity_scales_with_cascade_relics() {
        assert_eq!(Overdrive::capacity(0), 1);
        assert_eq!(Overdrive::capacity(2), 1);
        assert_eq!(Overdrive::capacity(3), 2);
        assert_eq!(Overdrive::capacity(5), 3);
    }
}
