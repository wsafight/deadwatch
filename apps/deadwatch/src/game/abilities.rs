use super::*;
use bevy::prelude::*;
use survivors_gameplay::abilities::{AbilityClock, AbilityHealing, AbilityPulse, AbilityStats};

pub fn configure(
    mut commands: Commands,
    build: Res<PlayerBuild>,
    mut players: Query<(Entity, &mut battle::Combatant, Option<&mut AbilityStats>), With<Player>>,
) {
    for (entity, mut combat, previous) in &mut players {
        if !build.is_changed() && previous.is_some() {
            continue;
        }
        let stats = AbilityStats {
            regeneration: build.value("regeneration").unwrap_or(0.0),
            armor: build.value("armor").unwrap_or(0.0),
            lifesteal: build.value("lifesteal").unwrap_or(0.0),
            pulse_damage: build.value("pulse").unwrap_or(0.0),
            pulse_radius: 150.0,
            pulse_period: 3.0,
        };
        combat.defense.armor = stats.armor;
        if let Some(mut previous) = previous {
            *previous = stats;
        } else {
            commands
                .entity(entity)
                .insert((stats, AbilityClock::default()));
        }
    }
}
pub fn pulse_hits(
    mut pulses: MessageReader<AbilityPulse>,
    mut damage: MessageWriter<DamageMessage>,
    enemies: Query<(Entity, &WorldPosition, &Collider, &Health), With<Enemy>>,
) {
    for pulse in pulses.read() {
        for (target, position, collider, health) in &enemies {
            if health.current > 0.0
                && position.0.distance_squared(pulse.position)
                    <= (pulse.radius + collider.radius).powi(2)
            {
                damage.write(DamageMessage {
                    target,
                    amount: pulse.damage,
                    source: DamageSource::Ability,
                });
            }
        }
    }
}
pub fn lifesteal(
    mut hits: MessageReader<DamageApplied>,
    mut players: Query<(Entity, &mut Health, &AbilityStats), With<Player>>,
    mut feedback: MessageWriter<AbilityHealing>,
) {
    let Ok((actor, mut health, abilities)) = players.single_mut() else {
        return;
    };
    for hit in hits.read() {
        if !matches!(hit.source, DamageSource::Weapon { .. }) {
            continue;
        }
        let amount = abilities.steal(&mut health, hit.amount);
        if amount > 0.0 {
            feedback.write(AbilityHealing { actor, amount });
        }
    }
}
pub fn record_healing(
    mut healing: MessageReader<AbilityHealing>,
    mut stats: ResMut<RunStats>,
    mut overdrive: ResMut<survivors_gameplay::skills::Overdrive>,
    mut players: Query<&mut Health, With<Player>>,
) {
    for healed in healing.read() {
        stats.healing_received += healed.amount;
    }
    if overdrive.pending_heal > 0.0
        && let Ok(mut health) = players.single_mut()
    {
        stats.healing_received += health.heal(overdrive.pending_heal);
        overdrive.pending_heal = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use survivors_gameplay::abilities::{AbilityHealing, AbilityPulse};
    use survivors_gameplay::skills::Overdrive;

    fn pulse_app() -> App {
        let mut app = App::new();
        app.add_message::<AbilityPulse>()
            .add_message::<DamageMessage>()
            .add_systems(Update, pulse_hits);
        app
    }

    fn enemy(app: &mut App, pos: Vec2, radius: f32, current: f32) -> Entity {
        app.world_mut()
            .spawn((
                Enemy {
                    speed: 1.0,
                    contact_damage: 1.0,
                    experience: 1,
                    kind: EnemyKind::Walker,
                },
                WorldPosition(pos),
                Collider { radius },
                Health {
                    current,
                    max: 100.0,
                },
            ))
            .id()
    }

    #[test]
    fn pulse_hits_enemies_within_radius_plus_collider() {
        let mut app = pulse_app();
        let inside = enemy(&mut app, Vec2::new(120.0, 0.0), 40.0, 100.0);
        // Distance 160 vs radius 150 + collider 40 = 190: inside only thanks to the collider.
        let edge = enemy(&mut app, Vec2::new(160.0, 0.0), 40.0, 100.0);
        let outside = enemy(&mut app, Vec2::new(500.0, 0.0), 40.0, 100.0);
        app.world_mut().write_message(AbilityPulse {
            actor: Entity::PLACEHOLDER,
            position: Vec2::ZERO,
            radius: 150.0,
            damage: 25.0,
        });
        app.update();
        let hits: Vec<_> = app
            .world_mut()
            .resource_mut::<Messages<DamageMessage>>()
            .drain()
            .collect();
        assert_eq!(hits.len(), 2);
        let targets: Vec<_> = hits.iter().map(|h| h.target).collect();
        assert!(targets.contains(&inside));
        assert!(targets.contains(&edge));
        assert!(!targets.contains(&outside));
        assert!(hits.iter().all(|h| h.amount == 25.0));
    }

    #[test]
    fn pulse_skips_dead_enemies() {
        let mut app = pulse_app();
        enemy(&mut app, Vec2::ZERO, 40.0, 0.0);
        app.world_mut().write_message(AbilityPulse {
            actor: Entity::PLACEHOLDER,
            position: Vec2::ZERO,
            radius: 150.0,
            damage: 25.0,
        });
        app.update();
        assert!(app.world().resource::<Messages<DamageMessage>>().is_empty());
    }

    fn heal_app() -> App {
        let mut app = App::new();
        app.add_message::<AbilityHealing>()
            .init_resource::<RunStats>()
            .insert_resource(Overdrive::default())
            .add_systems(Update, record_healing);
        app
    }

    #[test]
    fn recorded_healing_accumulates_in_run_stats() {
        let mut app = heal_app();
        let actor = app.world_mut().spawn((Player, Health::new(100.0))).id();
        app.world_mut().write_message(AbilityHealing { actor, amount: 7.5 });
        app.update();
        assert_eq!(app.world().resource::<RunStats>().healing_received, 7.5);
    }

    #[test]
    fn overdrive_pending_heal_applies_once_and_clears() {
        let mut app = heal_app();
        let player = app
            .world_mut()
            .spawn((
                Player,
                Health {
                    current: 40.0,
                    max: 100.0,
                },
            ))
            .id();
        app.world_mut().resource_mut::<Overdrive>().pending_heal = 30.0;
        app.update();
        assert_eq!(app.world().get::<Health>(player).unwrap().current, 70.0);
        assert_eq!(app.world().resource::<Overdrive>().pending_heal, 0.0);
        assert_eq!(app.world().resource::<RunStats>().healing_received, 30.0);
        // A second tick must not re-apply the heal.
        app.update();
        assert_eq!(app.world().get::<Health>(player).unwrap().current, 70.0);
    }

    #[test]
    fn overdrive_pending_heal_is_capped_by_max_health() {
        let mut app = heal_app();
        let player = app
            .world_mut()
            .spawn((
                Player,
                Health {
                    current: 99.0,
                    max: 100.0,
                },
            ))
            .id();
        app.world_mut().resource_mut::<Overdrive>().pending_heal = 50.0;
        app.update();
        assert_eq!(app.world().get::<Health>(player).unwrap().current, 100.0);
        assert_eq!(app.world().resource::<RunStats>().healing_received, 1.0);
    }

    #[test]
    fn lifesteal_only_procs_on_weapon_damage() {
        let mut app = App::new();
        app.add_message::<DamageApplied>()
            .add_message::<AbilityHealing>()
            .add_systems(Update, lifesteal);
        let player = app
            .world_mut()
            .spawn((
                Player,
                Health {
                    current: 50.0,
                    max: 100.0,
                },
                AbilityStats {
                    regeneration: 0.0,
                    armor: 0.0,
                    lifesteal: 0.5,
                    pulse_damage: 0.0,
                    pulse_radius: 150.0,
                    pulse_period: 3.0,
                },
            ))
            .id();
        let enemy = app.world_mut().spawn_empty().id();
        app.world_mut().write_message(DamageApplied {
            target: enemy,
            amount: 20.0,
            source: DamageSource::Weapon {
                index: 0,
                orbital: false,
            },
            fatal: false,
        });
        app.world_mut().write_message(DamageApplied {
            target: enemy,
            amount: 20.0,
            source: DamageSource::Ability,
            fatal: false,
        });
        app.update();
        let healed = app
            .world_mut()
            .resource_mut::<Messages<AbilityHealing>>()
            .drain()
            .collect::<Vec<_>>();
        assert_eq!(healed.len(), 1, "ability damage must not lifesteal");
        assert_eq!(healed[0].actor, player);
        assert!(healed[0].amount > 0.0);
    }
}
