//! Optional actor abilities. Hosts translate pulse messages into their damage pipeline.
use bevy::prelude::*;
use survivors_core::{Health, WorldPosition};

#[derive(Component, Debug, Clone, Copy, Default)]
pub struct AbilityStats {
    pub regeneration: f32,
    pub armor: f32,
    pub lifesteal: f32,
    pub pulse_damage: f32,
    pub pulse_radius: f32,
    pub pulse_period: f32,
}
impl AbilityStats {
    pub fn validate(&self) -> bool {
        [
            self.regeneration,
            self.armor,
            self.lifesteal,
            self.pulse_damage,
            self.pulse_radius,
            self.pulse_period,
        ]
        .into_iter()
        .all(|v| v.is_finite() && v >= 0.0)
            && self.lifesteal <= 1.0
            && (self.pulse_damage == 0.0 || (self.pulse_period >= 0.1 && self.pulse_radius > 0.0))
    }
    pub fn steal(&self, health: &mut Health, damage: f32) -> f32 {
        if !self.validate()
            || !health.current.is_finite()
            || health.current <= 0.0
            || !damage.is_finite()
            || damage <= 0.0
        {
            return 0.0;
        }
        health.heal(damage * self.lifesteal)
    }
}
#[derive(Component, Default)]
pub struct AbilityClock {
    pulse: f32,
}
impl AbilityClock {
    pub fn pulse_remaining(&self) -> f32 {
        self.pulse
    }
}
#[derive(Message, Debug, Clone, Copy)]
pub struct AbilityPulse {
    pub actor: Entity,
    pub position: Vec2,
    pub radius: f32,
    pub damage: f32,
}
#[derive(Message, Debug, Clone, Copy)]
pub struct AbilityHealing {
    pub actor: Entity,
    pub amount: f32,
}

pub struct AbilityPlugin;
impl Plugin for AbilityPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<AbilityPulse>()
            .add_message::<AbilityHealing>();
    }
}
/// Schedule on the host's fixed, playing-only simulation stage.
pub fn tick_abilities(
    time: Res<Time<Fixed>>,
    mut actors: Query<(
        Entity,
        &WorldPosition,
        &mut Health,
        &AbilityStats,
        &mut AbilityClock,
    )>,
    mut pulses: MessageWriter<AbilityPulse>,
    mut healing: MessageWriter<AbilityHealing>,
) {
    let dt = time.delta_secs();
    if !dt.is_finite() || dt <= 0.0 {
        return;
    }
    for (actor, position, mut health, stats, mut clock) in &mut actors {
        if !health.current.is_finite() || health.current <= 0.0 || !stats.validate() {
            continue;
        }
        let amount = health.heal(stats.regeneration * dt);
        if amount > 0.0 {
            healing.write(AbilityHealing { actor, amount });
        }
        if stats.pulse_damage <= 0.0 {
            clock.pulse = 0.0;
            continue;
        }
        clock.pulse = (clock.pulse - dt).max(0.0);
        if clock.pulse == 0.0 {
            clock.pulse = stats.pulse_period;
            pulses.write(AbilityPulse {
                actor,
                position: position.0,
                radius: stats.pulse_radius,
                damage: stats.pulse_damage,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lifesteal_cannot_revive_and_is_capped_by_missing_health() {
        let stats = AbilityStats {
            lifesteal: 0.1,
            ..default()
        };
        let mut health = Health {
            current: 99.0,
            max: 100.0,
        };
        assert_eq!(stats.steal(&mut health, 50.0), 1.0);
        health.current = 0.0;
        assert_eq!(stats.steal(&mut health, 50.0), 0.0);
    }
    #[test]
    fn invalid_ability_rates_are_rejected() {
        assert!(
            !AbilityStats {
                regeneration: f32::NAN,
                ..default()
            }
            .validate()
        );
        assert!(
            !AbilityStats {
                pulse_damage: 1.0,
                ..default()
            }
            .validate()
        );
        assert!(AbilityStats::default().validate());
    }
    #[test]
    fn pulses_and_regeneration_respect_fixed_time_and_death() {
        let mut app = App::new();
        app.add_plugins(AbilityPlugin)
            .init_resource::<Time<Fixed>>()
            .add_systems(FixedUpdate, tick_abilities);
        let actor = app
            .world_mut()
            .spawn((
                WorldPosition::default(),
                Health {
                    current: 50.0,
                    max: 100.0,
                },
                AbilityStats {
                    regeneration: 2.0,
                    pulse_damage: 16.0,
                    pulse_radius: 150.0,
                    pulse_period: 3.0,
                    ..default()
                },
                AbilityClock::default(),
            ))
            .id();
        app.world_mut()
            .resource_mut::<Time<Fixed>>()
            .advance_by(std::time::Duration::from_secs_f32(0.5));
        app.world_mut().run_schedule(FixedUpdate);
        assert_eq!(app.world().get::<Health>(actor).unwrap().current, 51.0);
        assert_eq!(app.world().resource::<Messages<AbilityPulse>>().len(), 1);
        app.world_mut().run_schedule(FixedUpdate);
        assert_eq!(app.world().resource::<Messages<AbilityPulse>>().len(), 1);
        app.world_mut().get_mut::<Health>(actor).unwrap().current = 0.0;
        app.world_mut().run_schedule(FixedUpdate);
        assert_eq!(app.world().get::<Health>(actor).unwrap().current, 0.0);
    }
}
