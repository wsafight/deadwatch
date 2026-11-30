use super::*;
use bevy::prelude::*;
use survivors_core::{Allegiance, Defense};
use survivors_gameplay::combat::{HitSource, HitTarget, resolve_hit};
use survivors_gameplay::skills::{Barrier, SkillFeedback, SkillKind};
mod rules;

pub const FRIEND: Allegiance = Allegiance {
    team: 1,
    hostile_to: 2,
};
pub const HOSTILE: Allegiance = Allegiance {
    team: 2,
    hostile_to: 1,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Burning,
    Chilled,
    Shocked,
    Marked,
    Fragile,
}

pub type Combatant = survivors_gameplay::combat::Combatant<Status>;

pub use survivors_gameplay::HitFeedback;

#[allow(clippy::type_complexity)]
pub fn attach_combatants(
    mut commands: Commands,
    actors: Query<
        (
            Entity,
            Option<&Player>,
            Option<&Enemy>,
            Option<&Elite>,
            Option<&Boss>,
            Option<&super::EliteAffix>,
        ),
        Or<(Added<Player>, Added<Enemy>)>,
    >,
    config: Res<GameplayConfig>,
) {
    for (entity, player, enemy, elite, boss, affix) in &actors {
        let armored = matches!(affix, Some(super::EliteAffix::Armored));
        let armor = if boss.is_some() {
            config.boss.armor
        } else if armored {
            40.0
        } else if elite.is_some() {
            25.0
        } else if enemy.is_some_and(|e| matches!(e.kind, EnemyKind::Brute)) {
            15.0
        } else {
            0.0
        };
        commands.entity(entity).insert((
            if player.is_some() { FRIEND } else { HOSTILE },
            Combatant {
                defense: Defense {
                    armor,
                    fire_resistance: 0.0,
                },
                ..default()
            },
        ));
    }
}

pub fn tick_effects(
    time: Res<Time<Fixed>>,
    mut actors: Query<(Entity, &mut Combatant, &Health)>,
    mut damage: MessageWriter<DamageMessage>,
    mut pulses: Local<Vec<survivors_core::EffectPulse<Status>>>,
) {
    for (entity, mut actor, health) in &mut actors {
        actor.effects.tick(time.delta_secs(), &mut pulses);
        if health.current <= 0.0 {
            continue;
        }
        for pulse in pulses.iter() {
            if pulse.kind == Status::Burning {
                damage.write(DamageMessage {
                    target: entity,
                    amount: 4.0 * pulse.count as f32 * pulse.stacks as f32,
                    source: DamageSource::Burning,
                });
            }
        }
    }
}

pub fn apply_status_motion(
    time: Res<Time<Fixed>>,
    mut actors: Query<(&mut Combatant, &mut Velocity)>,
) {
    for (mut actor, mut velocity) in &mut actors {
        if actor.effects.get(Status::Chilled).is_some() {
            velocity.0 *= 0.6;
        }
        velocity.0 += actor.impulse;
        actor.impulse *= (-12.0 * time.delta_secs()).exp();
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn resolve_damage(
    mut damage: MessageReader<DamageMessage>,
    mut applied: MessageWriter<DamageApplied>,
    mut feedback: MessageWriter<HitFeedback>,
    mut skill_feedback: MessageWriter<SkillFeedback>,
    mut actors: Query<(
        Entity,
        &mut Health,
        &mut Combatant,
        &Allegiance,
        &WorldPosition,
        &super::identity::SimId,
        Option<&mut Barrier>,
    )>,
    players: Query<&WorldPosition, With<Player>>,
    mut uniques: Query<&mut super::unique::UniqueState, With<Player>>,
    mut rng: ResMut<RunRng>,
    catalog: Res<WeaponCatalog>,
    build: Res<PlayerBuild>,
    arsenal: Res<Arsenal>,
    mut pending: ResMut<survivors_gameplay::skills::OnHitPending>,
    mut stats: ResMut<super::RunStats>,
    overdrive: Res<survivors_gameplay::skills::Overdrive>,
    inventory: Option<Res<survivors_gameplay::metagame::ItemInventory>>,
    mut ordered: Local<Vec<(u64, DamageMessage)>>,
) {
    let origin = players.single().map_or(Vec2::ZERO, |p| p.0);
    let elemental_loop = inventory
        .as_deref()
        .is_some_and(|inv| inv.rank("elemental_loop") > 0);
    ordered.clear();
    ordered.extend(damage.read().map(|hit| {
        (
            actors.get(hit.target).map_or(u64::MAX, |actor| actor.5.0),
            *hit,
        )
    }));
    ordered.sort_unstable_by(|(a_id, a), (b_id, b)| {
        (a_id, a.source)
            .cmp(&(b_id, b.source))
            .then(a.amount.total_cmp(&b.amount))
    });
    for (_, hit) in ordered.drain(..) {
        let Ok((entity, mut health, mut actor, allegiance, position, _, barrier)) =
            actors.get_mut(hit.target)
        else {
            continue;
        };
        let player = hit.source == DamageSource::EnemyContact;
        if health.current <= 0.0 || !(if player { HOSTILE } else { FRIEND }).can_damage(*allegiance)
        {
            continue;
        }
        let (mut impact, reaction) = rules::impact(
            &hit,
            &actor,
            position.0 - origin,
            &catalog,
            &build,
            &arsenal,
        );
        if !player {
            let ratio = if health.max > 0.0 {
                health.current / health.max
            } else {
                1.0
            };
            impact.damage.amount *= super::unique::weakness_multiplier(&build, ratio);
            if let Ok(mut unique) = uniques.single_mut() {
                let area = matches!(
                    hit.source,
                    DamageSource::Skill { .. } | DamageSource::Weapon { .. }
                ) && rules::is_area(&hit, &build, &catalog);
                if area {
                    let bonus = super::unique::gale_area_bonus(&build, &unique);
                    impact.damage.amount *= bonus;
                    if bonus > 1.0 {
                        unique.gale_ready = false;
                    }
                }
            }
        }
        if player && let Ok(mut unique) = uniques.single_mut() {
            let rank = build.rank("iron_wall");
            if rank > 0 && unique.unhurt >= 3.0 {
                let before = impact.damage.amount;
                impact.damage.amount *= 1.0 - super::unique::iron_reduction(rank);
                stats.unique_mitigated += (before - impact.damage.amount).max(0.0);
                if rank >= 3 {
                    unique.reflect = 1.2;
                }
            }
            if overdrive.bulwark > 0.0 {
                impact.damage.amount *= 0.7;
            }
            unique.unhurt = 0.0;
        }
        let barrier_before = barrier.as_ref().map_or(0.0, |b| b.current());
        let mut barrier = barrier;
        let result = resolve_hit(
            HitTarget {
                entity,
                allegiance: *allegiance,
                health: &mut health,
                combatant: &mut actor,
                barrier: if player { barrier.as_deref_mut() } else { None },
            },
            HitSource {
                owner: None,
                allegiance: if player { HOSTILE } else { FRIEND },
                tag: hit.source,
            },
            impact,
            rng.range_f32(0.0, 1.0),
        );
        let Ok(Some(outcome)) = result else {
            continue;
        };
        if player {
            pending.notify(entity);
            if build.rank("first_aid") > 0
                && let Ok(mut unique) = uniques.single_mut()
                && unique.first_aid <= 0.0
                && barrier_before > 0.0
                && barrier.as_ref().is_none_or(|b| b.current() <= 0.0)
            {
                let (heal, cooldown) = super::unique::first_aid_heal(build.rank("first_aid"));
                let healed = health.heal(heal);
                unique.first_aid = cooldown;
                stats.unique_healing += healed;
                stats.healing_received += healed;
            }
        }
        if let Some(id) = reaction {
            stats.last_reaction = id;
            stats.reaction_damage += outcome.amount * 0.2;
            if elemental_loop && let Ok(mut unique) = uniques.single_mut() {
                unique.dodge_recharge = (unique.dodge_recharge - 0.45).max(0.0);
            }
            match id {
                "MELT" => stats.melt += 1,
                "SHATTER" => stats.shatter += 1,
                "OVERLOAD" => stats.overload += 1,
                "RUPTURE" => stats.rupture += 1,
                "FRAGILE" => stats.fragile += 1,
                _ => {}
            }
        }
        if outcome.absorbed > 0.0 {
            stats.absorbed += outcome.absorbed;
            skill_feedback.write(SkillFeedback {
                actor: entity,
                kind: SkillKind::Barrier,
                from: position.0,
                to: position.0,
                radius: 32.0,
            });
        }
        let amount = outcome.amount;
        if amount <= 0.0 {
            continue;
        }
        applied.write(DamageApplied {
            target: hit.target,
            amount,
            source: hit.source,
            fatal: outcome.fatal,
        });
        feedback.write(HitFeedback {
            position: position.0,
            amount,
            critical: outcome.critical,
            player,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use survivors_gameplay::skills::Overdrive;
    use std::time::Duration;

    fn enemy_entity(app: &mut App, health: f32) -> Entity {
        app.world_mut()
            .spawn((
                Health::new(health),
                Combatant::default(),
                HOSTILE,
                WorldPosition::default(),
                identity::SimId(1),
            ))
            .id()
    }

    fn player_entity(app: &mut App, health: f32) -> Entity {
        app.world_mut()
            .spawn((
                Player,
                Health::new(health),
                Combatant::default(),
                FRIEND,
                WorldPosition::default(),
                identity::SimId(2),
            ))
            .id()
    }

    fn damage_app() -> App {
        let mut app = App::new();
        app.init_resource::<RunRng>()
            .init_resource::<WeaponCatalog>()
            .init_resource::<PlayerBuild>()
            .init_resource::<Arsenal>()
            .init_resource::<survivors_gameplay::skills::OnHitPending>()
            .init_resource::<RunStats>()
            .init_resource::<Overdrive>()
            .init_resource::<Time<Fixed>>()
            .add_message::<DamageMessage>()
            .add_message::<DamageApplied>()
            .add_message::<HitFeedback>()
            .add_message::<survivors_gameplay::skills::SkillFeedback>()
            .add_systems(Update, resolve_damage);
        app
    }

    fn write_damage(app: &mut App, target: Entity, amount: f32, source: DamageSource) {
        app.world_mut()
            .resource_mut::<Messages<DamageMessage>>()
            .write(DamageMessage {
                target,
                amount,
                source,
            });
    }

    #[test]
    fn weapon_damage_hurts_enemies_and_reports_feedback() {
        let mut app = damage_app();
        let enemy = enemy_entity(&mut app, 100.0);
        write_damage(
            &mut app,
            enemy,
            30.0,
            DamageSource::Weapon {
                index: 0,
                orbital: false,
            },
        );
        app.update();
        let health = app.world().get::<Health>(enemy).unwrap();
        assert!(
            health.current < 100.0 && health.current > 0.0,
            "damage applied but not fatal: {}",
            health.current
        );
        let applied: Vec<_> = app
            .world_mut()
            .resource_mut::<Messages<DamageApplied>>()
            .drain()
            .collect();
        assert_eq!(applied.len(), 1);
        assert!(!applied[0].fatal);
        let feedback: Vec<_> = app
            .world_mut()
            .resource_mut::<Messages<HitFeedback>>()
            .drain()
            .collect();
        assert_eq!(feedback.len(), 1);
        assert!(!feedback[0].player);
    }

    #[test]
    fn fatal_damage_is_reported_exactly_once() {
        let mut app = damage_app();
        let enemy = enemy_entity(&mut app, 10.0);
        for _ in 0..2 {
            write_damage(
                &mut app,
                enemy,
                50.0,
                DamageSource::Weapon {
                    index: 0,
                    orbital: false,
                },
            );
        }
        app.update();
        assert_eq!(app.world().get::<Health>(enemy).unwrap().current, 0.0);
        let applied: Vec<_> = app
            .world_mut()
            .resource_mut::<Messages<DamageApplied>>()
            .drain()
            .collect();
        assert_eq!(
            applied.iter().filter(|a| a.fatal).count(),
            1,
            "the killing blow is fatal exactly once"
        );
        // Further damage on the corpse is ignored.
        write_damage(
            &mut app,
            enemy,
            50.0,
            DamageSource::Weapon {
                index: 0,
                orbital: false,
            },
        );
        app.update();
        assert!(
            app.world()
                .resource::<Messages<DamageApplied>>()
                .is_empty()
        );
    }

    #[test]
    fn armor_mitigates_physical_damage() {
        let mut app = damage_app();
        let mut armored_combatant = Combatant::default();
        armored_combatant.defense.armor = 100.0;
        let armored = app
            .world_mut()
            .spawn((
                Health::new(100.0),
                armored_combatant,
                HOSTILE,
                WorldPosition::default(),
                identity::SimId(3),
            ))
            .id();
        let plain = enemy_entity(&mut app, 100.0);
        for target in [armored, plain] {
            write_damage(&mut app, target, 40.0, DamageSource::Ability);
        }
        app.update();
        let armored_taken = 100.0 - app.world().get::<Health>(armored).unwrap().current;
        let plain_taken = 100.0 - app.world().get::<Health>(plain).unwrap().current;
        assert!(
            (plain_taken - 40.0).abs() < 1e-3,
            "unarmored takes full damage: {plain_taken}"
        );
        assert!(
            armored_taken < plain_taken * 0.6,
            "100 armor roughly halves physical damage: {armored_taken}"
        );
    }

    #[test]
    fn contact_damage_only_flows_into_the_player() {
        let mut app = damage_app();
        let player = player_entity(&mut app, 100.0);
        let enemy = enemy_entity(&mut app, 100.0);
        // Enemy contact hurts the player...
        write_damage(&mut app, player, 25.0, DamageSource::EnemyContact);
        // ...but a contact-tagged hit on an enemy is a no-op: hostile allegiance
        // cannot damage hostile targets.
        write_damage(&mut app, enemy, 25.0, DamageSource::EnemyContact);
        app.update();
        assert_eq!(app.world().get::<Health>(player).unwrap().current, 75.0);
        assert_eq!(app.world().get::<Health>(enemy).unwrap().current, 100.0);
        // And weapons never hurt the player.
        write_damage(
            &mut app,
            player,
            25.0,
            DamageSource::Weapon {
                index: 0,
                orbital: false,
            },
        );
        app.update();
        assert_eq!(app.world().get::<Health>(player).unwrap().current, 75.0);
    }

    #[test]
    fn despawned_targets_and_nan_damage_are_ignored() {
        let mut app = damage_app();
        let enemy = enemy_entity(&mut app, 100.0);
        let ghost = app.world_mut().spawn_empty().id();
        app.world_mut().despawn(ghost);
        write_damage(&mut app, ghost, 10.0, DamageSource::Ability);
        write_damage(&mut app, enemy, f32::NAN, DamageSource::Ability);
        write_damage(&mut app, enemy, -5.0, DamageSource::Ability);
        app.update();
        assert_eq!(app.world().get::<Health>(enemy).unwrap().current, 100.0);
        assert!(
            app.world()
                .resource::<Messages<DamageApplied>>()
                .is_empty()
        );
    }

    #[test]
    fn burning_ticks_damage_over_time_until_expiry() {
        let mut app = App::new();
        app.init_resource::<Time<Fixed>>()
            .add_message::<DamageMessage>()
            .add_systems(Update, tick_effects);
        let mut combatant = Combatant::default();
        combatant
            .effects
            .apply(survivors_core::EffectSpec {
                kind: Status::Burning,
                duration: 1.1,
                period: Some(0.5),
                maximum_stacks: 3,
                policy: survivors_core::StackPolicy::Stack,
            })
            .unwrap();
        let enemy = app
            .world_mut()
            .spawn((Health::new(1000.0), combatant))
            .id();
        let advance = |app: &mut App, frames: usize| {
            for _ in 0..frames {
                app.world_mut()
                    .resource_mut::<Time<Fixed>>()
                    .advance_by(Duration::from_secs_f32(0.25));
                app.update();
                app.world_mut()
                    .resource_mut::<Messages<DamageMessage>>()
                    .clear();
            }
        };
        // First pulse at 0.5s.
        app.world_mut()
            .resource_mut::<Time<Fixed>>()
            .advance_by(Duration::from_secs_f32(0.5));
        app.update();
        let pulses: Vec<_> = app
            .world_mut()
            .resource_mut::<Messages<DamageMessage>>()
            .drain()
            .collect();
        assert_eq!(pulses.len(), 1, "one burn pulse after 0.5s");
        assert_eq!(pulses[0].target, enemy);
        assert!((pulses[0].amount - 4.0).abs() < 1e-4);
        assert_eq!(pulses[0].source, DamageSource::Burning);
        // Burn expires after 1.1s total: no more pulses.
        advance(&mut app, 4);
        assert!(
            app.world()
                .resource::<Messages<DamageMessage>>()
                .is_empty()
        );
    }

    #[test]
    fn burning_never_ticks_on_dead_actors() {
        let mut app = App::new();
        app.init_resource::<Time<Fixed>>()
            .add_message::<DamageMessage>()
            .add_systems(Update, tick_effects);
        let mut combatant = Combatant::default();
        combatant
            .effects
            .apply(survivors_core::EffectSpec {
                kind: Status::Burning,
                duration: 5.0,
                period: Some(0.5),
                maximum_stacks: 3,
                policy: survivors_core::StackPolicy::Stack,
            })
            .unwrap();
        app.world_mut().spawn((
            Health {
                current: 0.0,
                max: 100.0,
            },
            combatant,
        ));
        app.world_mut()
            .resource_mut::<Time<Fixed>>()
            .advance_by(Duration::from_secs_f32(0.6));
        app.update();
        assert!(
            app.world()
                .resource::<Messages<DamageMessage>>()
                .is_empty()
        );
    }

    #[test]
    fn chilled_slows_movement_and_impulse_decays() {
        let mut app = App::new();
        app.init_resource::<Time<Fixed>>()
            .add_systems(Update, apply_status_motion);
        let mut chilled_combatant = Combatant::default();
        chilled_combatant
            .effects
            .apply(survivors_core::EffectSpec {
                kind: Status::Chilled,
                duration: 5.0,
                period: None,
                maximum_stacks: 1,
                policy: survivors_core::StackPolicy::Refresh,
            })
            .unwrap();
        let chilled = app
            .world_mut()
            .spawn((chilled_combatant, Velocity(Vec2::new(10.0, 0.0))))
            .id();
        let unaffected = app
            .world_mut()
            .spawn((Combatant::default(), Velocity(Vec2::new(10.0, 0.0))))
            .id();
        let pushed = Combatant {
            impulse: Vec2::X * 100.0,
            ..Default::default()
        };
        let pushed = app
            .world_mut()
            .spawn((pushed, Velocity(Vec2::ZERO)))
            .id();
        app.world_mut()
            .resource_mut::<Time<Fixed>>()
            .advance_by(Duration::from_secs_f32(1.0 / 60.0));
        app.update();
        let chilled_velocity = app.world().get::<Velocity>(chilled).unwrap().0;
        let normal_velocity = app.world().get::<Velocity>(unaffected).unwrap().0;
        assert!(
            chilled_velocity.x < normal_velocity.x * 0.7,
            "chill applies the 0.6 slow: {chilled_velocity:?} vs {normal_velocity:?}"
        );
        assert_eq!(normal_velocity.x, 10.0, "unaffected actors keep velocity");
        let impulse = app.world().get::<Combatant>(pushed).unwrap().impulse;
        assert!(
            impulse.x < 100.0 && impulse.x > 0.0,
            "impulse decays exponentially: {impulse:?}"
        );
    }

    #[test]
    fn attach_combatants_assigns_allegiance_and_armor_by_rank() {
        let mut app = App::new();
        app.init_resource::<GameplayConfig>()
            .add_systems(Update, attach_combatants);
        let player = app.world_mut().spawn(Player).id();
        let walker = app
            .world_mut()
            .spawn(Enemy {
                speed: 1.0,
                contact_damage: 1.0,
                experience: 1,
                kind: EnemyKind::Walker,
            })
            .id();
        let brute = app
            .world_mut()
            .spawn(Enemy {
                speed: 1.0,
                contact_damage: 1.0,
                experience: 1,
                kind: EnemyKind::Brute,
            })
            .id();
        app.update();
        assert_eq!(
            app.world().get::<Allegiance>(player).unwrap().team,
            FRIEND.team
        );
        assert_eq!(
            app.world().get::<Allegiance>(walker).unwrap().team,
            HOSTILE.team
        );
        assert_eq!(
            app.world().get::<Combatant>(walker).unwrap().defense.armor,
            0.0
        );
        assert_eq!(
            app.world().get::<Combatant>(brute).unwrap().defense.armor,
            15.0
        );
    }
}
