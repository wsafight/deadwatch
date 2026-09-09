use super::{Enemy, ExperienceGem, Health, Player, Projectile, Velocity, WorldPosition};
use bevy::prelude::*;

pub use survivors_gameplay::{RunIds, SimId};

#[allow(clippy::type_complexity)]
pub fn assign_ids(
    mut commands: Commands,
    mut ids: ResMut<RunIds>,
    actors: Query<
        (
            Entity,
            &WorldPosition,
            Option<&Velocity>,
            Option<&Health>,
            Option<&Player>,
            Option<&Enemy>,
            Option<&Projectile>,
            Option<&ExperienceGem>,
        ),
        Without<SimId>,
    >,
) {
    let mut pending: Vec<_> = actors
        .iter()
        .map(|(entity, p, v, h, player, enemy, projectile, gem)| {
            let kind = if player.is_some() {
                0
            } else if enemy.is_some() {
                1
            } else if projectile.is_some() {
                2
            } else if gem.is_some() {
                3
            } else {
                4
            };
            (
                entity,
                kind,
                [
                    p.0.x,
                    p.0.y,
                    v.map_or(0.0, |v| v.0.x),
                    v.map_or(0.0, |v| v.0.y),
                    h.map_or(0.0, |h| h.max),
                ],
            )
        })
        .collect();
    pending.sort_by(|a, b| {
        a.1.cmp(&b.1).then_with(|| {
            a.2.iter()
                .zip(b.2)
                .map(|(a, b)| a.total_cmp(&b))
                .find(|c| !c.is_eq())
                .unwrap_or(std::cmp::Ordering::Equal)
        })
    });
    for (entity, _, _) in pending {
        commands
            .entity(entity)
            .insert(ids.allocate().expect("bounded run entity count"));
    }
}
