use super::*;
use survivors_gameplay::{attacks::*, targeting::*};

#[allow(clippy::type_complexity)]
pub(super) fn fire(
    mut commands: Commands,
    time: Res<Time<Fixed>>,
    mut session: ResMut<Session>,
    players: Query<(&WorldPosition, &Allegiance), With<Player>>,
    targets: Query<(&WorldPosition, &Health, &Allegiance, &SimId), With<Target>>,
    index: Res<Targets>,
    inactive: Query<Entity, With<InactiveProjectile>>,
    active: Query<(), With<Projectile>>,
) {
    session.shot_cooldown -= time.delta_secs();
    if session.shot_cooldown > 0.0 {
        return;
    }
    let Ok((player, allegiance)) = players.single() else {
        return;
    };
    let query = TargetQuery {
        origin: player.0,
        range: 500.0,
        allegiance: Some(*allegiance),
        priority: TargetPriority::Nearest,
    };
    let target = select_target(
        &query,
        index.0.nearby(player.0, query.range).filter_map(|entity| {
            let (position, health, allegiance, id) = targets.get(entity).ok()?;
            Some(TargetCandidate {
                id: entity,
                stable_id: id.0,
                position: position.0,
                health: health.current,
                allegiance: Some(*allegiance),
            })
        }),
        |_, _| true,
    );
    let Some(target) = target else {
        return;
    };
    let definition = ProjectileDefinition {
        pattern: ShotPattern::Aimed,
        radius: 4.0,
        speed: 400.0,
        lifetime: 2.0,
        range: 500.0,
        spread: 0.0,
    };
    if spawn_volley(
        &mut commands,
        &mut inactive.iter(),
        &mut 64usize.saturating_sub(active.iter().len()),
        ProjectileVolley {
            definition: &definition,
            origin: player.0,
            base_angle: (target.position - player.0).to_angle(),
            weapon: 0,
            count: 1,
            damage: 10.0,
            pierce: 0,
        },
    ) {
        session.shot_cooldown = 0.25;
    }
}
pub(super) fn bind_attacks(
    mut commands: Commands,
    players: Query<(Entity, &Allegiance), With<Player>>,
    projectiles: Query<Entity, Added<Projectile>>,
) {
    let Ok((owner, allegiance)) = players.single() else {
        return;
    };
    for entity in &projectiles {
        commands.entity(entity).insert((
            AttackSource {
                owner,
                allegiance: *allegiance,
            },
            TargetFilter::default(),
            HitLedger::new(HitPolicy {
                max_hits: 2,
                max_tracked_targets: 2,
                ..default()
            })
            .unwrap(),
        ));
    }
}
#[allow(clippy::type_complexity)]
pub(super) fn hit(
    mut commands: Commands,
    session: Res<Session>,
    mut impacts: MessageWriter<WeaponImpact>,
    mut projectiles: Query<(
        Entity,
        &Projectile,
        &WorldPosition,
        Option<&PreviousPosition>,
        &Collider,
        &AttackSource,
        &TargetFilter,
        &mut HitLedger,
    )>,
    targets: Query<(Entity, &WorldPosition, &Collider, &Health, &Allegiance), With<Target>>,
    mut scratch: Local<Vec<SweptCircleHit<Entity>>>,
) {
    for (entity, shot, position, previous, radius, source, filter, mut ledger) in &mut projectiles {
        collect_swept_circle_hits(
            previous.map_or(position.0, |p| p.0),
            position.0,
            radius.radius,
            targets
                .iter()
                .filter(|(target, _, _, health, allegiance)| {
                    health.current > 0.0 && filter.allows(*source, *target, Some(**allegiance))
                })
                .map(|(target, destination, collider, _, _)| SweptCircleTarget {
                    target,
                    stable_id: target.to_bits(),
                    start: destination.0,
                    end: destination.0,
                    radius: collider.radius,
                }),
            None,
            &mut scratch,
        );
        for hit in scratch.iter() {
            if ledger.try_hit(hit.target, f64::from(session.seconds)) {
                impacts.write(WeaponImpact {
                    target: hit.target,
                    amount: shot.damage,
                    weapon: shot.weapon,
                    orbital: false,
                });
            }
        }
        if ledger.exhausted() {
            release_projectile(&mut commands, entity);
        }
    }
}

pub(super) fn apply_impacts(
    mut impacts: MessageReader<WeaponImpact>,
    mut damage: MessageWriter<DamageRequest<()>>,
) {
    for impact in impacts.read() {
        damage.write(DamageRequest {
            target: impact.target,
            amount: impact.amount,
            source: (),
        });
    }
}
pub(super) fn drop_experience(
    mut commands: Commands,
    mut deaths: MessageReader<DamageApplied<()>>,
    mut targets: Query<(&WorldPosition, &mut Health), With<Target>>,
) {
    for hit in deaths.read().filter(|hit| hit.fatal) {
        if let Ok((position, mut health)) = targets.get_mut(hit.target) {
            commands.spawn((
                RunEntity,
                ExperienceGem { value: 10 },
                PickupAge::default(),
                WorldPosition(position.0),
            ));
            *health = Health::new(40.0);
        }
    }
}
