use bevy::prelude::*;
use std::f32::consts::TAU;
use survivors_gameplay::{
    ActorDefeated,
    summons::{AutoTurret, HomingMinion, MinionStep, TurretStep},
};

use super::{
    DamageMessage, DamageSource, Enemy, EnemySpatialIndex, Health, RunEntity, WorldPosition,
    hero_arts::ArtVfxEvent, identity::SimId,
};


// Necromancer soul-harvest tuning.
const NECRO_DETONATE_BASE_DAMAGE: f32 = 58.0;
const NECRO_DETONATE_RANK_DAMAGE: f32 = 14.0;
const NECRO_BLAST_RADIUS: f32 = 155.0;
const NECRO_RESUMMON_COUNT: usize = 3;
const NECRO_RESUMMON_RING_RADIUS: f32 = 44.0;
const NECRO_WRAITH_BASE_DAMAGE: f32 = 44.0;
const NECRO_WRAITH_RANK_DAMAGE: f32 = 10.0;
// Artificer overclock tuning.
const ARTIFICER_TURRET_BASE_CAP: usize = 3;
const ARTIFICER_TURRET_BASE_DAMAGE: f32 = 26.0;
const ARTIFICER_TURRET_RANK_DAMAGE: f32 = 6.0;
const ARTIFICER_ZAP_DAMAGE: f32 = 46.0;
const ARTIFICER_ZAP_RADIUS_PADDING: f32 = 32.0;
const ARTIFICER_ZAP_RADIUS_MAX: f32 = 280.0;

pub type SoulWraith = HomingMinion;
pub type RuneTurret = AutoTurret;

pub fn spawn_soul_wraith(commands: &mut Commands, origin: Vec2, damage: f32) {
    commands.spawn((
        SoulWraith {
            remaining: 8.5,
            speed: 225.0,
            seek_radius: 440.0,
            contact_radius: 28.0,
            blast_radius: 108.0,
            blast_damage: damage,
        },
        RunEntity,
        WorldPosition(origin),
    ));
}

pub fn spawn_rune_turret(commands: &mut Commands, origin: Vec2, damage: f32) {
    commands.spawn((
        RuneTurret {
            remaining: 18.0,
            fire_timer: 0.25,
            fire_interval: 0.58,
            overclock: 0.0,
            range: 360.0,
            damage,
        },
        RunEntity,
        WorldPosition(origin),
    ));
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn tick_soul_wraiths(
    mut commands: Commands,
    time: Res<Time<Fixed>>,
    spatial: Res<EnemySpatialIndex>,
    mut damage: MessageWriter<DamageMessage>,
    mut defeated: MessageWriter<ActorDefeated>,
    mut vfx: MessageWriter<ArtVfxEvent>,
    players: Query<&WorldPosition, (With<super::Player>, Without<SoulWraith>, Without<Enemy>)>,
    enemies: Query<(Entity, &WorldPosition, &Health, Option<&SimId>), (With<Enemy>, Without<SoulWraith>)>,
    mut wraiths: Query<(Entity, &mut WorldPosition, &mut SoulWraith)>,
) {
    let dt = time.delta_secs();
    let player_pos = players.single().ok().map(|p| p.0);
    for (entity, mut pos, mut wraith) in &mut wraiths {
        let nearest = spatial
            .nearby(pos.0, wraith.seek_radius)
            .filter_map(|e| {
                let (_, epos, hp, id) = enemies.get(e).ok()?;
                (hp.current > 0.0).then_some((
                    epos.0,
                    epos.0.distance_squared(pos.0),
                    id.map_or(e.to_bits(), |s| s.0),
                ))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1).then(a.2.cmp(&b.2)))
            .map(|(p, _, _)| p);

        // Brief 0.45s emergence grace so newly raised wraiths are always clearly visible
        // before detonating inside dense enemy packs.
        let emerging = wraith.remaining > 8.05;
        let step_target = if emerging { None } else { nearest };
        match wraith.step(pos.0, step_target, dt) {
            MinionStep::Move(delta) => {
                if delta.length_squared() > 0.01 {
                    pos.0 += delta;
                } else if let Some(anchor) = player_pos {
                    let to_player = anchor - pos.0;
                    if to_player.length_squared() > 75.0 * 75.0 {
                        pos.0 += to_player.normalize_or_zero() * (wraith.speed * 0.85 * dt);
                    }
                }
            }
            MinionStep::Detonate => detonate_wraith(
                &mut commands,
                entity,
                pos.0,
                wraith.blast_radius,
                wraith.blast_damage,
                &spatial,
                &enemies,
                &mut damage,
                &mut defeated,
                &mut vfx,
            ),
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn detonate_wraith(
    commands: &mut Commands,
    entity: Entity,
    origin: Vec2,
    radius: f32,
    blast_damage: f32,
    spatial: &EnemySpatialIndex,
    enemies: &Query<(Entity, &WorldPosition, &Health, Option<&SimId>), (With<Enemy>, Without<SoulWraith>)>,
    damage: &mut MessageWriter<DamageMessage>,
    defeated: &mut MessageWriter<ActorDefeated>,
    vfx: &mut MessageWriter<ArtVfxEvent>,
) {
    commands.entity(entity).try_despawn();
    vfx.write(ArtVfxEvent::WraithBlast { pos: origin, radius });
    defeated.write(ActorDefeated {
        position: origin,
        importance: 1,
    });
    for e in spatial.nearby(origin, radius) {
        if enemies.get(e).is_ok_and(|(_, _, hp, _)| hp.current > 0.0) {
            damage.write(DamageMessage {
                target: e,
                amount: blast_damage,
                source: DamageSource::Ability,
            });
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn tick_rune_turrets(
    mut commands: Commands,
    time: Res<Time<Fixed>>,
    spatial: Res<EnemySpatialIndex>,
    mut damage: MessageWriter<DamageMessage>,
    mut vfx: MessageWriter<ArtVfxEvent>,
    enemies: Query<(Entity, &WorldPosition, &Health, Option<&SimId>), (With<Enemy>, Without<RuneTurret>)>,
    mut turrets: Query<(Entity, &WorldPosition, &mut RuneTurret)>,
) {
    let dt = time.delta_secs();
    for (entity, pos, mut turret) in &mut turrets {
        let TurretStep::ReadyToFire { damage: dmg } = turret.step(dt) else {
            if turret.remaining <= 0.0 {
                commands.entity(entity).try_despawn();
            }
            continue;
        };
        let target = spatial
            .nearby(pos.0, turret.range)
            .filter_map(|e| {
                let (ent, epos, hp, id) = enemies.get(e).ok()?;
                (hp.current > 0.0).then_some((
                    ent,
                    epos.0,
                    epos.0.distance_squared(pos.0),
                    id.map_or(ent.to_bits(), |s| s.0),
                ))
            })
            .min_by(|a, b| a.2.total_cmp(&b.2).then(a.3.cmp(&b.3)));
        let Some((target_ent, target_pos, _, _)) = target else {
            turret.retry_soon();
            continue;
        };
        turret.consume_shot();
        damage.write(DamageMessage {
            target: target_ent,
            amount: dmg,
            source: DamageSource::Ability,
        });
        vfx.write(ArtVfxEvent::TurretZap {
            from: pos.0,
            to: target_pos,
        });
    }
}

#[allow(clippy::too_many_arguments)]
pub fn trigger_necromancer_detonation(
    commands: &mut Commands,
    destination: Vec2,
    harvest_rank: f32,
    power: f32,
    wraith_positions: &[(Entity, Vec2)],
    spatial: &EnemySpatialIndex,
    is_alive: impl Fn(Entity) -> bool,
    damage: &mut MessageWriter<DamageMessage>,
    defeated: &mut MessageWriter<ActorDefeated>,
    art_vfx: &mut MessageWriter<ArtVfxEvent>,
) {
    let blast_dmg = (NECRO_DETONATE_BASE_DAMAGE + harvest_rank * NECRO_DETONATE_RANK_DAMAGE) * power;
    for &(wraith_ent, wpos) in wraith_positions {
        commands.entity(wraith_ent).try_despawn();
        art_vfx.write(ArtVfxEvent::WraithBlast {
            pos: wpos,
            radius: NECRO_BLAST_RADIUS,
        });
        defeated.write(ActorDefeated {
            position: wpos,
            importance: 1,
        });
        for e in spatial.nearby(wpos, NECRO_BLAST_RADIUS) {
            if is_alive(e) {
                damage.write(DamageMessage {
                    target: e,
                    amount: blast_dmg,
                    source: DamageSource::Ability,
                });
            }
        }
    }
    for idx in 0..NECRO_RESUMMON_COUNT {
        let angle = idx as f32 * (TAU / NECRO_RESUMMON_COUNT as f32);
        let pos = destination + Vec2::from_angle(angle) * NECRO_RESUMMON_RING_RADIUS;
        spawn_soul_wraith(commands, pos, (NECRO_WRAITH_BASE_DAMAGE + harvest_rank * NECRO_WRAITH_RANK_DAMAGE) * power);
    }
}

#[allow(clippy::too_many_arguments)]
pub fn trigger_artificer_overclock(
    commands: &mut Commands,
    destination: Vec2,
    oc_rank: u32,
    power: f32,
    positions: &mut Vec<Vec2>,
    spatial: &EnemySpatialIndex,
    is_alive: impl Fn(Entity) -> bool,
    damage: &mut MessageWriter<DamageMessage>,
    art_vfx: &mut MessageWriter<ArtVfxEvent>,
) {
    let cap = ARTIFICER_TURRET_BASE_CAP + oc_rank as usize;
    if positions.len() < cap {
        spawn_rune_turret(
            commands,
            destination,
            (ARTIFICER_TURRET_BASE_DAMAGE + oc_rank as f32 * ARTIFICER_TURRET_RANK_DAMAGE) * power,
        );
        positions.push(destination);
    }
    for pair in positions.windows(2) {
        art_vfx.write(ArtVfxEvent::TurretZap {
            from: pair[0],
            to: pair[1],
        });
        let mid = pair[0].lerp(pair[1], 0.5);
        let half = pair[0].distance(pair[1]) * 0.5 + ARTIFICER_ZAP_RADIUS_PADDING;
        for e in spatial.nearby(mid, half.min(ARTIFICER_ZAP_RADIUS_MAX)) {
            if is_alive(e) {
                damage.write(DamageMessage {
                    target: e,
                    amount: ARTIFICER_ZAP_DAMAGE * power,
                    source: DamageSource::Ability,
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn spawned_wraith_and_turret_have_positive_combat_stats() {
        let mut app = App::new();
        app.add_systems(Update, |mut commands: Commands| {
            spawn_soul_wraith(&mut commands, Vec2::ZERO, 40.0);
            spawn_rune_turret(&mut commands, Vec2::ZERO, 26.0);
        });
        app.update();
        let wraith = app
            .world_mut()
            .query::<&SoulWraith>()
            .single(app.world())
            .unwrap();
        assert!(wraith.remaining > 0.0);
        assert!(wraith.speed > 0.0);
        assert!(wraith.contact_radius < wraith.blast_radius);
        assert_eq!(wraith.blast_damage, 40.0);
        let turret = app
            .world_mut()
            .query::<&RuneTurret>()
            .single(app.world())
            .unwrap();
        assert!(turret.remaining > 0.0);
        assert!(turret.fire_interval > 0.0);
        assert!(turret.range > 0.0);
        assert_eq!(turret.damage, 26.0);
    }

    fn enemy(app: &mut App, pos: Vec2, hp: f32) -> Entity {
        app.world_mut()
            .spawn((
                crate::game::Enemy {
                    speed: 1.0,
                    contact_damage: 1.0,
                    experience: 1,
                    kind: crate::game::EnemyKind::Walker,
                },
                WorldPosition(pos),
                Health::new(hp),
            ))
            .id()
    }

    fn message_app() -> App {
        let mut app = App::new();
        app.init_resource::<Time<Fixed>>()
            .init_resource::<EnemySpatialIndex>()
            .add_message::<DamageMessage>()
            .add_message::<ActorDefeated>()
            .add_message::<ArtVfxEvent>();
        app
    }

    #[test]
    fn wraith_detonation_despawns_and_damages_enemies_in_blast() {
        let mut app = message_app();
        app.add_systems(Update, tick_soul_wraiths);
        let near = enemy(&mut app, Vec2::new(30.0, 0.0), 100.0);
        let far = enemy(&mut app, Vec2::new(500.0, 0.0), 100.0);
        app.world_mut().resource_mut::<EnemySpatialIndex>().rebuild(
            96.0,
            [(near, Vec2::new(30.0, 0.0)), (far, Vec2::new(500.0, 0.0))].into_iter(),
        );
        // Put the wraith on top of `near` so contact forces detonation.
        let wraith = app
            .world_mut()
            .spawn((
                SoulWraith {
                    remaining: 5.0,
                    speed: 225.0,
                    seek_radius: 440.0,
                    contact_radius: 28.0,
                    blast_radius: 108.0,
                    blast_damage: 55.0,
                },
                RunEntity,
                WorldPosition(Vec2::new(30.0, 0.0)),
            ))
            .id();
        app.world_mut()
            .resource_mut::<Time<Fixed>>()
            .advance_by(Duration::from_secs_f32(0.1));
        app.update();
        app.update();
        assert!(app.world().get_entity(wraith).is_err(), "wraith despawns on detonation");
        let hits: Vec<_> = app
            .world_mut()
            .resource_mut::<Messages<DamageMessage>>()
            .drain()
            .collect();
        assert_eq!(hits.len(), 1, "only the enemy inside the blast is hit");
        assert_eq!(hits[0].target, near);
        assert_eq!(hits[0].amount, 55.0);
        let blasts: Vec<_> = app
            .world_mut()
            .resource_mut::<Messages<ArtVfxEvent>>()
            .drain()
            .collect();
        assert_eq!(blasts.len(), 1);
    }

    #[test]
    fn wraith_moves_toward_target_and_expires_without_contact() {
        let mut app = message_app();
        app.add_systems(Update, tick_soul_wraiths);
        let target = enemy(&mut app, Vec2::new(400.0, 0.0), 100.0);
        app.world_mut()
            .resource_mut::<EnemySpatialIndex>()
            .rebuild(96.0, [(target, Vec2::new(400.0, 0.0))].into_iter());
        let wraith = app
            .world_mut()
            .spawn((
                SoulWraith {
                    remaining: 0.15,
                    speed: 225.0,
                    seek_radius: 440.0,
                    contact_radius: 28.0,
                    blast_radius: 108.0,
                    blast_damage: 55.0,
                },
                RunEntity,
                WorldPosition(Vec2::ZERO),
            ))
            .id();
        app.world_mut()
            .resource_mut::<Time<Fixed>>()
            .advance_by(Duration::from_secs_f32(0.1));
        app.update();
        let x = app.world().get::<WorldPosition>(wraith).unwrap().0.x;
        assert!(x > 20.0, "wraith moves toward the target (x = {x})");
        // Lifetime expires on the next step: it detonates in place.
        app.update();
        app.update();
        assert!(app.world().get_entity(wraith).is_err());
    }

    #[test]
    fn turret_fires_at_nearest_enemy_and_despsawns_on_expiry() {
        let mut app = message_app();
        app.add_systems(Update, tick_rune_turrets);
        let near = enemy(&mut app, Vec2::new(50.0, 0.0), 100.0);
        let far = enemy(&mut app, Vec2::new(300.0, 0.0), 100.0);
        app.world_mut().resource_mut::<EnemySpatialIndex>().rebuild(
            96.0,
            [(near, Vec2::new(50.0, 0.0)), (far, Vec2::new(300.0, 0.0))].into_iter(),
        );
        app.world_mut().spawn((
            RuneTurret {
                remaining: 1.0,
                fire_timer: 0.0,
                fire_interval: 0.58,
                overclock: 0.0,
                range: 360.0,
                damage: 33.0,
            },
            RunEntity,
            WorldPosition(Vec2::ZERO),
        ));
        app.world_mut()
            .resource_mut::<Time<Fixed>>()
            .advance_by(Duration::from_secs_f32(0.1));
        app.update();
        let hits: Vec<_> = app
            .world_mut()
            .resource_mut::<Messages<DamageMessage>>()
            .drain()
            .collect();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].target, near, "the nearest enemy is targeted");
        assert_eq!(hits[0].amount, 33.0);
        let zaps: Vec<_> = app
            .world_mut()
            .resource_mut::<Messages<ArtVfxEvent>>()
            .drain()
            .collect();
        assert_eq!(zaps.len(), 1);
    }

    #[test]
    fn turret_retries_soon_when_no_enemy_in_range() {
        let mut app = message_app();
        app.add_systems(Update, tick_rune_turrets);
        let turret = app
            .world_mut()
            .spawn((
                RuneTurret {
                    remaining: 1.0,
                    fire_timer: 0.0,
                    fire_interval: 0.58,
                    overclock: 0.0,
                    range: 360.0,
                    damage: 33.0,
                },
                RunEntity,
                WorldPosition(Vec2::ZERO),
            ))
            .id();
        app.world_mut()
            .resource_mut::<Time<Fixed>>()
            .advance_by(Duration::from_secs_f32(0.1));
        app.update();
        assert!(app.world().resource::<Messages<DamageMessage>>().is_empty());
        assert_eq!(
            app.world().get::<RuneTurret>(turret).unwrap().fire_timer,
            0.12,
            "with no target the turret retries quickly instead of firing"
        );
    }

    #[test]
    fn necromancer_detonation_resummons_three_wraiths_and_blasts_old_ones() {
        let mut app = message_app();
        let near = enemy(&mut app, Vec2::new(100.0, 0.0), 100.0);
        app.world_mut()
            .resource_mut::<EnemySpatialIndex>()
            .rebuild(96.0, [(near, Vec2::new(100.0, 0.0))].into_iter());
        let old_wraith = app
            .world_mut()
            .spawn((RunEntity, WorldPosition(Vec2::new(90.0, 0.0))))
            .id();
        let old_positions = vec![(old_wraith, Vec2::new(90.0, 0.0))];
        app.add_systems(Update, move |mut commands: Commands,
                                      spatial: Res<EnemySpatialIndex>,
                                      mut damage: MessageWriter<DamageMessage>,
                                      mut defeated: MessageWriter<ActorDefeated>,
                                      mut vfx: MessageWriter<ArtVfxEvent>,
                                      mut fired: Local<bool>| {
            if *fired {
                return;
            }
            *fired = true;
            trigger_necromancer_detonation(
                &mut commands,
                Vec2::ZERO,
                2.0,
                1.0,
                &old_positions,
                &spatial,
                |_| true,
                &mut damage,
                &mut defeated,
                &mut vfx,
            );
        });
        app.update();
        app.update();
        assert!(app.world().get_entity(old_wraith).is_err(), "old wraiths detonate");
        assert_eq!(
            app.world_mut()
                .query::<&SoulWraith>()
                .iter(app.world())
                .count(),
            3,
            "detonation always resummons three fresh wraiths"
        );
        // Ring positions sit 44px from the destination.
        for pos in app
            .world_mut()
            .query_filtered::<&WorldPosition, With<SoulWraith>>()
            .iter(app.world())
        {
            assert!((pos.0.length() - 44.0).abs() < 1e-3);
        }
        assert!(!app.world().resource::<Messages<DamageMessage>>().is_empty());
    }

    #[test]
    fn artificer_overclock_spawns_turret_up_to_cap_only() {
        let mut app = message_app();
        app.init_resource::<EnemySpatialIndex>();
        let mut positions: Vec<Vec2> = Vec::new();
        app.add_systems(Update, move |mut commands: Commands,
                                      spatial: Res<EnemySpatialIndex>,
                                      mut damage: MessageWriter<DamageMessage>,
                                      mut vfx: MessageWriter<ArtVfxEvent>,
                                      mut fired: Local<bool>| {
            if *fired {
                return;
            }
            *fired = true;
            trigger_artificer_overclock(
                &mut commands,
                Vec2::ZERO,
                0,
                1.0,
                &mut positions,
                &spatial,
                |_| true,
                &mut damage,
                &mut vfx,
            );
        });
        app.update();
        app.update();
        assert_eq!(
            app.world_mut()
                .query::<&RuneTurret>()
                .iter(app.world())
                .count(),
            1,
            "below the cap a new turret spawns"
        );
    }

    #[test]
    fn artificer_overclock_at_cap_spawns_nothing_extra() {
        let mut app = message_app();
        app.init_resource::<EnemySpatialIndex>();
        // oc_rank 0 => cap 3; pre-fill three positions.
        let mut positions: Vec<Vec2> =
            vec![Vec2::ZERO, Vec2::new(50.0, 0.0), Vec2::new(100.0, 0.0)];
        app.add_systems(Update, move |mut commands: Commands,
                                      spatial: Res<EnemySpatialIndex>,
                                      mut damage: MessageWriter<DamageMessage>,
                                      mut vfx: MessageWriter<ArtVfxEvent>,
                                      mut fired: Local<bool>| {
            if *fired {
                return;
            }
            *fired = true;
            trigger_artificer_overclock(
                &mut commands,
                Vec2::new(200.0, 0.0),
                0,
                1.0,
                &mut positions,
                &spatial,
                |_| true,
                &mut damage,
                &mut vfx,
            );
        });
        app.update();
        app.update();
        assert_eq!(
            app.world_mut()
                .query::<&RuneTurret>()
                .iter(app.world())
                .count(),
            0,
            "at cap no new turret spawns"
        );
        // Zap links between the three pre-existing turret positions still emit.
        assert!(
            !app.world().resource::<Messages<ArtVfxEvent>>().is_empty(),
            "existing turret pairs still fire zap links"
        );
    }
}
