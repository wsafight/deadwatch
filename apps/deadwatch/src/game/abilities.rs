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
