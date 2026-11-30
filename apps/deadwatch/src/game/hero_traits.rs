use bevy::prelude::*;
use survivors_gameplay::ActorDefeated;

use super::{
    DamageApplied, DamageMessage, DamageSource, Enemy, EnemySpatialIndex, Health, Player, RunKit,
    RunRng, RunStats, WorldPosition,
    hero_powers::{HeroArchetype, HeroTraitClock, SIGNATURE_POWER_BASE, SummonQueries},
    hero_summons::{spawn_rune_turret, spawn_soul_wraith},
    unique::UniqueState,
};

const PASSIVE_LEVEL_SCALE: f32 = 0.12;
// Passives.
const RUNNER_DODGE_RECHARGE_RATE: f32 = 0.45;
const MEDIC_PULSE_INTERVAL: f32 = 5.0;
const MEDIC_PULSE_HEAL: f32 = 4.0;
const WARDEN_PASSIVE_REFLECT: f32 = 0.5;
const NECRO_WRAITH_BASE_CAP: usize = 5;
const NECRO_WRAITH_RANK_CAP: usize = 2;
const NECRO_WRAITH_BASE_DAMAGE: f32 = 42.0;
const NECRO_WRAITH_RANK_DAMAGE: f32 = 10.0;
const NECRO_SUMMON_INTERVAL: f32 = 3.5;
const NECRO_SUMMON_RING_RADIUS: f32 = 42.0;
const NECRO_SUMMON_RING_STEP: f32 = 2.1;
const NECRO_KILL_SUMMON_CHANCE: f32 = 0.50;
const ARTIFICER_TURRET_INTERVAL: f32 = 8.0;
const ARTIFICER_TURRET_SPAWN_OFFSET: f32 = 28.0;
const ARTIFICER_PASSIVE_BASE_DAMAGE: f32 = 24.0;
const ARTIFICER_PASSIVE_RANK_DAMAGE: f32 = 6.0;
const SURVIVOR_KILL_DODGE_RECHARGE: f32 = 0.35;
const BREAKER_CORPSE_BURST_CHANCE: f32 = 0.28;
const BREAKER_CORPSE_BURST_RADIUS: f32 = 125.0;
const BREAKER_CORPSE_BURST_DAMAGE: f32 = 36.0;
const GHOST_ECHO_HP_RATIO: f32 = 0.50;
const GHOST_ECHO_DAMAGE_RATIO: f32 = 0.30;

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn tick_hero_passive_traits(
    mut commands: Commands,
    time: Res<Time<Fixed>>,
    kit: Res<RunKit>,
    build: Res<super::PlayerBuild>,
    spatial: Res<EnemySpatialIndex>,
    mut clock: ResMut<HeroTraitClock>,
    mut rng: ResMut<RunRng>,
    mut stats: ResMut<RunStats>,
    mut applied: MessageReader<DamageApplied>,
    mut damage: MessageWriter<DamageMessage>,
    mut defeated: MessageWriter<ActorDefeated>,
    mut players: Query<(&WorldPosition, &mut Health, &mut UniqueState), (With<Player>, Without<Enemy>)>,
    enemies: Query<(&WorldPosition, &Health), With<Enemy>>,
    summons: SummonQueries,
) {
    let hero = HeroArchetype::from_id(kit.loadout.as_ref().map_or("survivor", |id| id.as_str()));
    let Ok((player_pos, mut player_hp, mut unique)) = players.single_mut() else {
        applied.clear();
        return;
    };
    let dt = time.delta_secs();
    let power = build.stat("damage").max(SIGNATURE_POWER_BASE)
        * (1.0 + stats.progression.level().saturating_sub(1) as f32 * PASSIVE_LEVEL_SCALE);

    match hero {
        HeroArchetype::Runner => {
            unique.dodge_recharge = (unique.dodge_recharge - dt * RUNNER_DODGE_RECHARGE_RATE).max(0.0);
        }
        HeroArchetype::Medic => {
            clock.medic_pulse += dt;
            if clock.medic_pulse >= MEDIC_PULSE_INTERVAL {
                clock.medic_pulse = 0.0;
                if player_hp.current > 0.0 && player_hp.current < player_hp.max {
                    stats.unique_healing += player_hp.heal(MEDIC_PULSE_HEAL);
                }
            }
        }
        HeroArchetype::Warden => {
            unique.reflect = unique.reflect.max(WARDEN_PASSIVE_REFLECT);
        }
        HeroArchetype::Necromancer => {
            let cap = NECRO_WRAITH_BASE_CAP + build.rank("soul_harvest") as usize * NECRO_WRAITH_RANK_CAP;
            let dmg = (NECRO_WRAITH_BASE_DAMAGE + build.rank("soul_harvest") as f32 * NECRO_WRAITH_RANK_DAMAGE) * power;
            clock.necro_summon += dt;
            if clock.necro_summon >= NECRO_SUMMON_INTERVAL {
                clock.necro_summon = 0.0;
                if summons.wraiths.iter().len() < cap {
                    let angle = (summons.wraiths.iter().len() as f32) * NECRO_SUMMON_RING_STEP;
                    let offset = Vec2::from_angle(angle) * NECRO_SUMMON_RING_RADIUS;
                    spawn_soul_wraith(&mut commands, player_pos.0 + offset, dmg);
                }
            }
        }
        HeroArchetype::Artificer => {
            let oc_rank = build.rank("overclock");
            let cap = 3 + oc_rank as usize;
            clock.artificer_turret += dt;
            if clock.artificer_turret >= ARTIFICER_TURRET_INTERVAL {
                clock.artificer_turret = 0.0;
                if summons.turrets.iter().len() < cap {
                    spawn_rune_turret(
                        &mut commands,
                        player_pos.0 + Vec2::new(ARTIFICER_TURRET_SPAWN_OFFSET, 0.0),
                        (ARTIFICER_PASSIVE_BASE_DAMAGE + oc_rank as f32 * ARTIFICER_PASSIVE_RANK_DAMAGE) * power,
                    );
                }
            }
        }
        _ => {}
    }

    let mut wraith_count = summons.wraiths.iter().len();
    let wraith_cap = NECRO_WRAITH_BASE_CAP + build.rank("soul_harvest") as usize * NECRO_WRAITH_RANK_CAP;
    let wraith_dmg = (NECRO_WRAITH_BASE_DAMAGE + build.rank("soul_harvest") as f32 * NECRO_WRAITH_RANK_DAMAGE) * power;
    for hit in applied.read() {
        if matches!(hit.source, DamageSource::EnemyContact) {
            continue;
        }
        if hit.fatal && hero == HeroArchetype::Survivor {
            unique.dodge_recharge = (unique.dodge_recharge - SURVIVOR_KILL_DODGE_RECHARGE).max(0.0);
        } else if hit.fatal
            && hero == HeroArchetype::Necromancer
            && wraith_count < wraith_cap
            && rng.range_f32(0.0, 1.0) < NECRO_KILL_SUMMON_CHANCE
            && let Ok((pos, _)) = enemies.get(hit.target)
        {
            spawn_soul_wraith(&mut commands, pos.0, wraith_dmg);
            wraith_count += 1;
        } else if hit.fatal && hero == HeroArchetype::Breaker && rng.range_f32(0.0, 1.0) < BREAKER_CORPSE_BURST_CHANCE {
            if let Ok((pos, _)) = enemies.get(hit.target) {
                defeated.write(ActorDefeated {
                    position: pos.0,
                    importance: 1,
                });
                for near in spatial.nearby(pos.0, BREAKER_CORPSE_BURST_RADIUS) {
                    if near != hit.target
                        && enemies.get(near).is_ok_and(|(_, hp)| hp.current > 0.0)
                    {
                        damage.write(DamageMessage {
                            target: near,
                            amount: BREAKER_CORPSE_BURST_DAMAGE,
                            source: DamageSource::Ability,
                        });
                    }
                }
            }
        } else if !hit.fatal
            && hero == HeroArchetype::Ghost
            && let Ok((_, hp)) = enemies.get(hit.target)
            && hp.current > 0.0
            && (hp.current / hp.max.max(1.0)) < GHOST_ECHO_HP_RATIO
            && matches!(hit.source, DamageSource::Weapon { .. })
        {
            damage.write(DamageMessage {
                target: hit.target,
                amount: hit.amount * GHOST_ECHO_DAMAGE_RATIO,
                source: DamageSource::Ability,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{RunKit, unique::UniqueState};
    use survivors_gameplay::content::ContentId;

    fn kit(hero: &str) -> RunKit {
        RunKit {
            loadout: Some(ContentId::new(hero).unwrap()),
            ..default()
        }
    }

    fn passive_app(hero: &str) -> App {
        let mut app = App::new();
        app.init_resource::<Time<Fixed>>()
            .init_resource::<super::super::PlayerBuild>()
            .init_resource::<EnemySpatialIndex>()
            .init_resource::<HeroTraitClock>()
            .insert_resource(RunRng::new(7))
            .init_resource::<RunStats>()
            .insert_resource(kit(hero))
            .add_message::<DamageApplied>()
            .add_message::<DamageMessage>()
            .add_message::<ActorDefeated>()
            .add_systems(Update, tick_hero_passive_traits);
        app
    }

    #[test]
    fn medic_passive_heals_only_after_five_seconds_and_counts_actual_healing() {
        let mut app = passive_app("medic");
        app.world_mut().spawn((
            Player,
            WorldPosition::default(),
            Health {
                current: 50.0,
                max: 100.0,
            },
            UniqueState::default(),
        ));
        app.update();
        assert_eq!(
            app.world_mut()
                .query_filtered::<&Health, With<Player>>()
                .single(app.world())
                .unwrap()
                .current,
            50.0,
            "no pulse before the five second clock elapses"
        );
        app.world_mut()
            .resource_mut::<Time<Fixed>>()
            .advance_by(std::time::Duration::from_secs(5));
        app.update();
        assert_eq!(
            app.world_mut()
                .query_filtered::<&Health, With<Player>>()
                .single(app.world())
                .unwrap()
                .current,
            54.0
        );
        assert_eq!(app.world().resource::<RunStats>().unique_healing, 4.0);
    }

    #[test]
    fn medic_pulse_near_full_health_counts_only_healed_amount() {
        let mut app = passive_app("medic");
        app.world_mut().spawn((
            Player,
            WorldPosition::default(),
            Health {
                current: 99.0,
                max: 100.0,
            },
            UniqueState::default(),
        ));
        app.world_mut()
            .resource_mut::<Time<Fixed>>()
            .advance_by(std::time::Duration::from_secs(5));
        app.update();
        assert_eq!(
            app.world_mut()
                .query_filtered::<&Health, With<Player>>()
                .single(app.world())
                .unwrap()
                .current,
            100.0
        );
        assert_eq!(
            app.world().resource::<RunStats>().unique_healing,
            1.0,
            "the stat must track actual healing, not the raw pulse size"
        );
    }

    #[test]
    fn warden_passive_keeps_reflect_floor_and_runner_recharges_dodge_faster() {
        let mut app = passive_app("warden");
        app.world_mut().spawn((
            Player,
            WorldPosition::default(),
            Health::new(100.0),
            UniqueState::default(),
        ));
        app.world_mut()
            .resource_mut::<Time<Fixed>>()
            .advance_by(std::time::Duration::from_secs_f32(0.1));
        app.update();
        assert!(
            app.world_mut()
                .query_filtered::<&UniqueState, With<Player>>()
                .single(app.world())
                .unwrap()
                .reflect
                >= 0.5
        );

        let mut app = passive_app("runner");
        app.world_mut().spawn((
            Player,
            WorldPosition::default(),
            Health::new(100.0),
            UniqueState {
                dodge_recharge: 2.0,
                ..default()
            },
        ));
        app.world_mut()
            .resource_mut::<Time<Fixed>>()
            .advance_by(std::time::Duration::from_secs_f32(1.0));
        app.update();
        let recharge = app
            .world_mut()
            .query_filtered::<&UniqueState, With<Player>>()
            .single(app.world())
            .unwrap()
            .dodge_recharge;
        assert!(
            recharge < 1.6,
            "runner recharge must drain faster than 1x (was {recharge})"
        );
    }

    #[test]
    fn ghost_echo_procs_only_on_weapon_hits_below_half_health() {
        let mut app = passive_app("ghost");
        app.world_mut().spawn((
            Player,
            WorldPosition::default(),
            Health::new(100.0),
            UniqueState::default(),
        ));
        let enemy = app
            .world_mut()
            .spawn((
                Enemy {
                    speed: 10.0,
                    contact_damage: 1.0,
                    experience: 1,
                    kind: super::super::EnemyKind::Walker,
                },
                WorldPosition::default(),
                Health {
                    current: 40.0,
                    max: 100.0,
                },
            ))
            .id();
        app.world_mut().write_message(DamageApplied {
            target: enemy,
            amount: 10.0,
            source: DamageSource::Weapon {
                index: 0,
                orbital: false,
            },
            fatal: false,
        });
        app.update();
        let echoes: Vec<_> = app
            .world_mut()
            .resource_mut::<Messages<DamageMessage>>()
            .drain()
            .collect();
        assert_eq!(echoes.len(), 1);
        assert_eq!(echoes[0].target, enemy);
        assert!((echoes[0].amount - 3.0).abs() < 1e-4);

        // Ability damage must not trigger the echo.
        app.world_mut().write_message(DamageApplied {
            target: enemy,
            amount: 10.0,
            source: DamageSource::Ability,
            fatal: false,
        });
        app.update();
        assert!(app.world().resource::<Messages<DamageMessage>>().is_empty());
    }

    #[test]
    fn artificer_passive_spawns_turret_after_eight_seconds() {
        let mut app = passive_app("artificer");
        app.world_mut().spawn((
            Player,
            WorldPosition::default(),
            Health::new(100.0),
            UniqueState::default(),
        ));
        app.update();
        assert_eq!(
            app.world_mut()
                .query_filtered::<Entity, With<crate::game::hero_summons::SoulWraith>>()
                .iter(app.world())
                .count(),
            0
        );
        app.world_mut()
            .resource_mut::<Time<Fixed>>()
            .advance_by(std::time::Duration::from_secs(8));
        app.update();
        assert_eq!(
            app.world_mut()
                .query_filtered::<Entity, With<crate::game::hero_summons::RuneTurret>>()
                .iter(app.world())
                .count(),
            1,
            "the artificer clock should have spawned one rune turret"
        );
    }
}
