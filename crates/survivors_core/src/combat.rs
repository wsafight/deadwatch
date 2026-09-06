use bevy::prelude::*;

use crate::Health;

#[derive(Message, Debug, Clone, Copy)]
pub struct DamageRequest<S: Send + Sync + 'static> {
    pub target: Entity,
    pub amount: f32,
    pub source: S,
}

/// Emitted once per effective hit; a fatal hit is reported only on the living-to-dead edge.
#[derive(Message, Debug, Clone, Copy)]
pub struct DamageApplied<S: Send + Sync + 'static> {
    pub target: Entity,
    pub amount: f32,
    pub source: S,
    pub fatal: bool,
}

/// Register both message types and schedule after collision/target authorization systems.
/// Faction checks, invulnerability and damage modifiers belong before this system.
pub fn apply_damage<S: Copy + Send + Sync + 'static>(
    mut requests: MessageReader<DamageRequest<S>>,
    mut applied: MessageWriter<DamageApplied<S>>,
    mut health_query: Query<&mut Health>,
) {
    for request in requests.read() {
        if !request.amount.is_finite() || request.amount <= 0.0 {
            continue;
        }
        let Ok(mut health) = health_query.get_mut(request.target) else {
            continue;
        };
        if health.current <= 0.0 {
            continue;
        }
        let amount = health.damage(request.amount);
        if amount > 0.0 {
            applied.write(DamageApplied {
                target: request.target,
                amount,
                source: request.source,
                fatal: health.current <= 0.0,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_effective_damage_and_only_one_fatal_hit() {
        let mut app = App::new();
        app.add_message::<DamageRequest<u8>>()
            .add_message::<DamageApplied<u8>>()
            .add_systems(Update, apply_damage::<u8>);
        let target = app.world_mut().spawn(Health::new(12.0)).id();
        for amount in [f32::NAN, f32::INFINITY, -5.0, 0.0, 7.0, 99.0, 3.0] {
            app.world_mut()
                .resource_mut::<Messages<DamageRequest<u8>>>()
                .write(DamageRequest {
                    target,
                    amount,
                    source: 4,
                });
        }
        app.update();

        let applied: Vec<_> = app
            .world_mut()
            .resource_mut::<Messages<DamageApplied<u8>>>()
            .drain()
            .collect();
        assert_eq!(applied.len(), 2);
        assert_eq!(applied[0].amount, 7.0);
        assert!(!applied[0].fatal);
        assert_eq!(applied[1].amount, 5.0);
        assert!(applied[1].fatal);
        assert_eq!(applied[1].target, target);
        assert_eq!(applied[1].source, 4);
        assert_eq!(app.world().get::<Health>(target).unwrap().current, 0.0);
    }

    #[test]
    fn missing_or_dead_targets_do_not_emit_applied_damage() {
        let mut app = App::new();
        app.add_message::<DamageRequest<()>>()
            .add_message::<DamageApplied<()>>()
            .add_systems(Update, apply_damage::<()>);
        let dead = app.world_mut().spawn(Health::new(0.0)).id();
        let missing = app.world_mut().spawn_empty().id();
        app.world_mut().despawn(missing);
        for target in [dead, missing] {
            app.world_mut()
                .resource_mut::<Messages<DamageRequest<()>>>()
                .write(DamageRequest {
                    target,
                    amount: 10.0,
                    source: (),
                });
        }
        app.update();
        assert!(
            app.world()
                .resource::<Messages<DamageApplied<()>>>()
                .is_empty()
        );
    }
}
