use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use survivors_gameplay::{
    ActorDefeated,
    skills::{SkillFeedback, SkillKind},
};

use super::{
    Boss, Collider, DamageApplied, DamageMessage, DamageSource, Enemy, EnemySpatialIndex, Health,
    Invulnerability, Player, RunKit, RunRng, RunStats, WorldPosition,
    hero_summons::{
        RuneTurret, SoulWraith, spawn_rune_turret, spawn_soul_wraith, trigger_artificer_overclock,
        trigger_necromancer_detonation,
    },
    map::Arena,
    unique::UniqueState,
};

type WraithQuery<'w, 's> = Query<
    'w,
    's,
    (Entity, &'static WorldPosition),
    (With<SoulWraith>, Without<Enemy>, Without<Player>),
>;
type TurretQuery<'w, 's> = Query<
    'w,
    's,
    (Entity, &'static WorldPosition, &'static mut RuneTurret),
    (Without<Enemy>, Without<Player>),
>;

#[derive(SystemParam)]
pub struct SummonQueries<'w, 's> {
    wraiths: WraithQuery<'w, 's>,
    turrets: TurretQuery<'w, 's>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeroArchetype {
    Survivor,
    Runner,
    Medic,
    Breaker,
    Warden,
    Ghost,
    Necromancer,
    Artificer,
}

impl HeroArchetype {
    pub fn from_id(id: &str) -> Self {
        match id {
            "runner" => Self::Runner,
            "medic" => Self::Medic,
            "breaker" => Self::Breaker,
            "warden" => Self::Warden,
            "ghost" => Self::Ghost,
            "necromancer" => Self::Necromancer,
            "artificer" => Self::Artificer,
            _ => Self::Survivor,
        }
    }

    pub fn dodge_distance_mult(self) -> f32 {
        match self {
            Self::Runner => 1.45,
            Self::Ghost => 1.25,
            Self::Warden => 0.72,
            Self::Necromancer => 0.92,
            Self::Artificer => 1.05,
            _ => 1.0,
        }
    }
}

#[derive(Message, Clone, Copy, Debug)]
pub struct HeroSkillTriggered {
    pub hero: HeroArchetype,
    pub origin: Vec2,
    pub destination: Vec2,
}

#[derive(Resource, Default)]
pub struct HeroTraitClock {
    pub medic_pulse: f32,
    pub artificer_turret: f32,
    pub necro_summon: f32,
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn resolve_hero_signature_skill(
    mut commands: Commands,
    arena: Option<Res<Arena>>,
    spatial: Res<EnemySpatialIndex>,
    stats: Res<RunStats>,
    build: Res<super::PlayerBuild>,
    mut triggers: MessageReader<HeroSkillTriggered>,
    mut damage: MessageWriter<DamageMessage>,
    mut feedback: MessageWriter<SkillFeedback>,
    mut defeated: MessageWriter<ActorDefeated>,
    mut art_vfx: MessageWriter<crate::game::hero_arts::ArtVfxEvent>,
    mut players: Query<
        (Entity, &mut Health, &mut UniqueState, &mut Invulnerability),
        (With<Player>, Without<Enemy>),
    >,
    mut enemies: Query<
        (
            Entity,
            &mut WorldPosition,
            &Collider,
            &Health,
            Option<&Boss>,
            Option<&super::identity::SimId>,
        ),
        (With<Enemy>, Without<Player>),
    >,
    mut summons: SummonQueries,
) {
    let Ok((player_entity, mut player_hp, mut unique, mut invuln)) = players.single_mut() else {
        triggers.clear();
        return;
    };
    let level_bonus = stats.progression.level().saturating_sub(1) as f32;
    let power = build.stat("damage").max(0.5) * (1.0 + level_bonus * 0.14);
    let push_enemy = |pos: &mut Vec2, center: Vec2, dist: f32, radius: f32| {
        let dir = (*pos - center).normalize_or_zero();
        if dir == Vec2::ZERO {
            return;
        }
        let start = *pos;
        let target = start + dir * dist;
        *pos = arena.as_ref().map_or(target, |a| {
            a.obstacles().slide_circle(start, target, radius)
        });
    };

    for event in triggers.read() {
        unique.weapon_surge = unique.weapon_surge.max(2.6);
        match event.hero {
            HeroArchetype::Survivor => {
                // Thunder Leap: chain lightning strikes up to 5 enemies around landing
                let mut targets: Vec<(Entity, Vec2, f32, u64)> = spatial
                    .nearby(event.destination, 250.0)
                    .filter_map(|e| {
                        let (_, pos, _, hp, _, sim_id) = enemies.get(e).ok()?;
                        (hp.current > 0.0).then_some((
                            e,
                            pos.0,
                            pos.0.distance_squared(event.destination),
                            sim_id.map_or(e.to_bits(), |id| id.0),
                        ))
                    })
                    .collect();
                targets.sort_by(|a, b| a.2.total_cmp(&b.2).then(a.3.cmp(&b.3)));
                let mut prev = event.destination;
                for (entity, pos, _, _) in targets.into_iter().take(5) {
                    damage.write(DamageMessage {
                        target: entity,
                        amount: 44.0 * power,
                        source: DamageSource::Ability,
                    });
                    feedback.write(SkillFeedback {
                        actor: player_entity,
                        kind: SkillKind::Lightning,
                        from: prev,
                        to: pos,
                        radius: 0.0,
                    });
                    prev = pos;
                }
                // Sky Thunder: deterministically strike up to 4 mid-range threats around the player
                let mut sky_targets: Vec<(Entity, Vec2, f32, u64)> = enemies
                    .iter()
                    .filter_map(|(entity, pos, _, hp, _, sim_id)| {
                        let d2 = pos.0.distance_squared(event.destination);
                        (hp.current > 0.0 && d2 > 220.0 * 220.0 && d2 <= 720.0 * 720.0).then_some((
                            entity,
                            pos.0,
                            d2,
                            sim_id.map_or(entity.to_bits(), |id| id.0),
                        ))
                    })
                    .collect();
                sky_targets.sort_by(|a, b| a.2.total_cmp(&b.2).then(a.3.cmp(&b.3)));
                for (entity, pos, _, _) in sky_targets.into_iter().take(4) {
                    damage.write(DamageMessage {
                        target: entity,
                        amount: 52.0 * power,
                        source: DamageSource::Ability,
                    });
                    art_vfx.write(crate::game::hero_arts::ArtVfxEvent::SkyThunder { target: pos });
                }
            }
            HeroArchetype::Runner => {
                // Frost Chain + Frost Blink: rapid zig-zag frost slashes + twin frost novas
                let mut chain_prev = event.origin;
                let sleight_targets: Vec<(Entity, Vec2)> = spatial
                    .nearby(event.destination, 235.0)
                    .filter_map(|e| {
                        let (ent, pos, _, hp, _, _) = enemies.get(e).ok()?;
                        (hp.current > 0.0).then_some((ent, pos.0))
                    })
                    .take(7)
                    .collect();
                for (entity, pos) in sleight_targets {
                    damage.write(DamageMessage {
                        target: entity,
                        amount: 42.0 * power,
                        source: DamageSource::Ability,
                    });
                    art_vfx.write(crate::game::hero_arts::ArtVfxEvent::FrostChain {
                        from: chain_prev,
                        to: pos,
                    });
                    chain_prev = pos;
                }
                for center in [event.origin, event.destination] {
                    feedback.write(SkillFeedback {
                        actor: player_entity,
                        kind: SkillKind::Frost,
                        from: center,
                        to: center,
                        radius: 155.0,
                    });
                    for e in spatial.nearby(center, 155.0) {
                        let Ok((entity, mut pos, col, hp, boss, _)) = enemies.get_mut(e) else {
                            continue;
                        };
                        if hp.current <= 0.0 {
                            continue;
                        }
                        damage.write(DamageMessage {
                            target: entity,
                            amount: 34.0 * power,
                            source: DamageSource::Ability,
                        });
                        if boss.is_none() {
                            push_enemy(&mut pos.0, center, 44.0, col.radius);
                        }
                    }
                }
            }
            HeroArchetype::Medic => {
                // Holy Nova: instant +18 HP heal + holy knockback pulse
                let heal = (18.0 + level_bonus * 1.5).min(42.0);
                player_hp.current = (player_hp.current + heal).min(player_hp.max);
                feedback.write(SkillFeedback {
                    actor: player_entity,
                    kind: SkillKind::Barrier,
                    from: event.destination,
                    to: event.destination,
                    radius: 215.0,
                });
                for e in spatial.nearby(event.destination, 215.0) {
                    let Ok((entity, mut pos, col, hp, boss, _)) = enemies.get_mut(e) else {
                        continue;
                    };
                    if hp.current <= 0.0 {
                        continue;
                    }
                    damage.write(DamageMessage {
                        target: entity,
                        amount: 30.0 * power,
                        source: DamageSource::Ability,
                    });
                    if boss.is_none() {
                        push_enemy(&mut pos.0, event.destination, 72.0, col.radius);
                    }
                }
            }
            HeroArchetype::Breaker => {
                // Soul Requiem: 14-20 radial piercing crimson soul waves (scaled by kills) + blast
                let soul_waves = 14 + ((stats.kills / 25) as usize).min(6);
                super::hero_arts::spawn_soul_waves(
                    &mut commands,
                    event.origin,
                    soul_waves,
                    48.0 * power,
                );
                feedback.write(SkillFeedback {
                    actor: player_entity,
                    kind: SkillKind::Meteor,
                    from: event.origin,
                    to: event.origin,
                    radius: 210.0,
                });
                defeated.write(ActorDefeated {
                    position: event.origin,
                    importance: 2,
                });
                for e in spatial.nearby(event.origin, 210.0) {
                    let Ok((entity, mut pos, col, hp, boss, _)) = enemies.get_mut(e) else {
                        continue;
                    };
                    if hp.current <= 0.0 {
                        continue;
                    }
                    damage.write(DamageMessage {
                        target: entity,
                        amount: 54.0 * power,
                        source: DamageSource::Ability,
                    });
                    if boss.is_none() {
                        push_enemy(&mut pos.0, event.origin, 48.0, col.radius);
                    }
                }
            }
            HeroArchetype::Warden => {
                // Gravity Vortex + Earthshaker Spin: pulls enemies into a 2.5s vortex + axe spin + thorns
                super::hero_arts::spawn_gravity_vortex(
                    &mut commands,
                    event.destination,
                    245.0,
                    24.0 * power,
                );
                unique.axe_spin = unique.axe_spin.max(2.6);
                unique.reflect = unique.reflect.max(3.8);
                invuln.remaining = invuln.remaining.max(0.75);
                for e in spatial.nearby(event.destination, 200.0) {
                    let Ok((entity, _, _, hp, _, _)) = enemies.get(e) else {
                        continue;
                    };
                    if hp.current <= 0.0 {
                        continue;
                    }
                    damage.write(DamageMessage {
                        target: entity,
                        amount: 52.0 * power,
                        source: DamageSource::Ability,
                    });
                }
            }
            HeroArchetype::Ghost => {
                // Phantom Slash: 7 rapid invulnerable teleporting slashes executing <42% HP foes
                invuln.remaining = invuln.remaining.max(1.0);
                commands
                    .entity(player_entity)
                    .insert(crate::game::hero_arts::PhantomSlashActive {
                        remaining: 7,
                        timer: 0.0,
                        power,
                        executed_any: false,
                    });
            }
            HeroArchetype::Necromancer => {
                let wraith_positions: Vec<_> =
                    summons.wraiths.iter().map(|(e, p)| (e, p.0)).collect();
                trigger_necromancer_detonation(
                    &mut commands,
                    event.destination,
                    build.rank("soul_harvest") as f32,
                    power,
                    &wraith_positions,
                    &spatial,
                    |e| enemies.get(e).is_ok_and(|(_, _, _, hp, _, _)| hp.current > 0.0),
                    &mut damage,
                    &mut defeated,
                    &mut art_vfx,
                );
            }
            HeroArchetype::Artificer => {
                let mut positions: Vec<Vec2> = Vec::new();
                for (_, tpos, mut turret) in &mut summons.turrets {
                    turret.overclock = turret.overclock.max(3.5);
                    turret.remaining = turret.remaining.max(8.0);
                    positions.push(tpos.0);
                }
                trigger_artificer_overclock(
                    &mut commands,
                    event.destination,
                    build.rank("overclock"),
                    power,
                    &mut positions,
                    &spatial,
                    |e| enemies.get(e).is_ok_and(|(_, _, _, hp, _, _)| hp.current > 0.0),
                    &mut damage,
                    &mut art_vfx,
                );
            }
        }
    }
}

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
    let power = build.stat("damage").max(0.5)
        * (1.0 + stats.progression.level().saturating_sub(1) as f32 * 0.12);

    match hero {
        HeroArchetype::Runner => {
            unique.dodge_recharge = (unique.dodge_recharge - dt * 0.45).max(0.0);
        }
        HeroArchetype::Medic => {
            clock.medic_pulse += dt;
            if clock.medic_pulse >= 5.0 {
                clock.medic_pulse = 0.0;
                if player_hp.current > 0.0 && player_hp.current < player_hp.max {
                    stats.unique_healing += player_hp.heal(4.0);
                }
            }
        }
        HeroArchetype::Warden => {
            unique.reflect = unique.reflect.max(0.5);
        }
        HeroArchetype::Necromancer => {
            let cap = 5 + build.rank("soul_harvest") as usize * 2;
            let dmg = (42.0 + build.rank("soul_harvest") as f32 * 10.0) * power;
            clock.necro_summon += dt;
            if clock.necro_summon >= 3.5 {
                clock.necro_summon = 0.0;
                if summons.wraiths.iter().len() < cap {
                    let angle = (summons.wraiths.iter().len() as f32) * 2.1;
                    let offset = Vec2::from_angle(angle) * 42.0;
                    spawn_soul_wraith(&mut commands, player_pos.0 + offset, dmg);
                }
            }
        }
        HeroArchetype::Artificer => {
            let oc_rank = build.rank("overclock");
            let cap = 3 + oc_rank as usize;
            clock.artificer_turret += dt;
            if clock.artificer_turret >= 8.0 {
                clock.artificer_turret = 0.0;
                if summons.turrets.iter().len() < cap {
                    spawn_rune_turret(
                        &mut commands,
                        player_pos.0 + Vec2::new(28.0, 0.0),
                        (24.0 + oc_rank as f32 * 6.0) * power,
                    );
                }
            }
        }
        _ => {}
    }

    let mut wraith_count = summons.wraiths.iter().len();
    let wraith_cap = 5 + build.rank("soul_harvest") as usize * 2;
    let wraith_dmg = (42.0 + build.rank("soul_harvest") as f32 * 10.0) * power;
    for hit in applied.read() {
        if matches!(hit.source, DamageSource::EnemyContact) {
            continue;
        }
        if hit.fatal && hero == HeroArchetype::Survivor {
            unique.dodge_recharge = (unique.dodge_recharge - 0.35).max(0.0);
        } else if hit.fatal
            && hero == HeroArchetype::Necromancer
            && wraith_count < wraith_cap
            && rng.range_f32(0.0, 1.0) < 0.50
            && let Ok((pos, _)) = enemies.get(hit.target)
        {
            spawn_soul_wraith(&mut commands, pos.0, wraith_dmg);
            wraith_count += 1;
        } else if hit.fatal && hero == HeroArchetype::Breaker && rng.range_f32(0.0, 1.0) < 0.28 {
            if let Ok((pos, _)) = enemies.get(hit.target) {
                defeated.write(ActorDefeated {
                    position: pos.0,
                    importance: 1,
                });
                for near in spatial.nearby(pos.0, 125.0) {
                    if near != hit.target
                        && enemies.get(near).is_ok_and(|(_, hp)| hp.current > 0.0)
                    {
                        damage.write(DamageMessage {
                            target: near,
                            amount: 36.0,
                            source: DamageSource::Ability,
                        });
                    }
                }
            }
        } else if !hit.fatal
            && hero == HeroArchetype::Ghost
            && let Ok((_, hp)) = enemies.get(hit.target)
            && hp.current > 0.0
            && (hp.current / hp.max.max(1.0)) < 0.50
            && matches!(hit.source, DamageSource::Weapon { .. })
        {
            damage.write(DamageMessage {
                target: hit.target,
                amount: hit.amount * 0.30,
                source: DamageSource::Ability,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{Collider, RunKit, unique::UniqueState};
    use survivors_gameplay::content::ContentId;

    fn kit(hero: &str) -> RunKit {
        RunKit {
            loadout: Some(ContentId::new(hero).unwrap()),
            ..default()
        }
    }

    #[test]
    fn hero_archetype_from_id_roundtrips_and_defaults_unknown() {
        assert_eq!(HeroArchetype::from_id("runner"), HeroArchetype::Runner);
        assert_eq!(HeroArchetype::from_id("medic"), HeroArchetype::Medic);
        assert_eq!(HeroArchetype::from_id("breaker"), HeroArchetype::Breaker);
        assert_eq!(HeroArchetype::from_id("warden"), HeroArchetype::Warden);
        assert_eq!(HeroArchetype::from_id("ghost"), HeroArchetype::Ghost);
        assert_eq!(
            HeroArchetype::from_id("necromancer"),
            HeroArchetype::Necromancer
        );
        assert_eq!(HeroArchetype::from_id("artificer"), HeroArchetype::Artificer);
        assert_eq!(HeroArchetype::from_id("survivor"), HeroArchetype::Survivor);
        assert_eq!(HeroArchetype::from_id(""), HeroArchetype::Survivor);
        assert_eq!(HeroArchetype::from_id("unknown-x"), HeroArchetype::Survivor);
    }

    #[test]
    fn dodge_distance_multipliers_are_positive_and_bounded() {
        for hero in [
            HeroArchetype::Survivor,
            HeroArchetype::Runner,
            HeroArchetype::Medic,
            HeroArchetype::Breaker,
            HeroArchetype::Warden,
            HeroArchetype::Ghost,
            HeroArchetype::Necromancer,
            HeroArchetype::Artificer,
        ] {
            let mult = hero.dodge_distance_mult();
            assert!(mult.is_finite() && mult > 0.0 && mult <= 2.0, "{hero:?} {mult}");
        }
        assert!(HeroArchetype::Runner.dodge_distance_mult() > 1.0);
        assert!(HeroArchetype::Warden.dodge_distance_mult() < 1.0);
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
                .query_filtered::<Entity, With<SoulWraith>>()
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

    fn signature_app() -> App {
        let mut app = App::new();
        app.init_resource::<EnemySpatialIndex>()
            .init_resource::<RunStats>()
            .init_resource::<super::super::PlayerBuild>()
            .add_message::<HeroSkillTriggered>()
            .add_message::<DamageMessage>()
            .add_message::<SkillFeedback>()
            .add_message::<ActorDefeated>()
            .add_message::<crate::game::hero_arts::ArtVfxEvent>()
            .add_systems(Update, resolve_hero_signature_skill);
        app
    }

    fn spawn_player(app: &mut App) -> Entity {
        app.world_mut()
            .spawn((
                Player,
                Health::new(100.0),
                UniqueState::default(),
                Invulnerability { remaining: 0.0 },
            ))
            .id()
    }

    #[test]
    fn survivor_signature_damages_nearest_enemies_near_landing() {
        let mut app = signature_app();
        spawn_player(&mut app);
        let mut enemies_in_range = Vec::new();
        for idx in 0..3 {
            enemies_in_range.push(
                app.world_mut()
                    .spawn((
                        Enemy {
                            speed: 10.0,
                            contact_damage: 1.0,
                            experience: 1,
                            kind: super::super::EnemyKind::Walker,
                        },
                        WorldPosition(Vec2::new(30.0 + idx as f32 * 10.0, 0.0)),
                        Collider { radius: 10.0 },
                        Health::new(500.0),
                    ))
                    .id(),
            );
        }
        let positions: Vec<_> = enemies_in_range
            .iter()
            .map(|&e| (e, app.world().get::<WorldPosition>(e).unwrap().0))
            .collect();
        app.world_mut()
            .resource_mut::<EnemySpatialIndex>()
            .rebuild(96.0, positions.into_iter());
        app.world_mut().write_message(HeroSkillTriggered {
            hero: HeroArchetype::Survivor,
            origin: Vec2::ZERO,
            destination: Vec2::ZERO,
        });
        app.update();
        let damage: Vec<_> = app
            .world_mut()
            .resource_mut::<Messages<DamageMessage>>()
            .drain()
            .collect();
        assert_eq!(damage.len(), 3, "all three near enemies must be hit");
        for hit in &damage {
            assert!(enemies_in_range.contains(&hit.target));
            assert!(
                hit.amount.is_finite() && hit.amount >= 44.0 * 0.5,
                "damage scales with the 0.5 power floor ({})",
                hit.amount
            );
        }
        let feedback: Vec<_> = app
            .world_mut()
            .resource_mut::<Messages<SkillFeedback>>()
            .drain()
            .collect();
        assert_eq!(feedback.len(), 3);
        assert_eq!(feedback[0].from, Vec2::ZERO, "chains start at the landing point");
    }

    #[test]
    fn signature_skill_with_no_player_is_a_noop() {
        let mut app = signature_app();
        app.world_mut().write_message(HeroSkillTriggered {
            hero: HeroArchetype::Breaker,
            origin: Vec2::ZERO,
            destination: Vec2::ZERO,
        });
        app.update();
        assert!(app.world().resource::<Messages<DamageMessage>>().is_empty());
        assert_eq!(
            app.world_mut()
                .query::<&crate::game::hero_arts::SoulWave>()
                .iter(app.world())
                .count(),
            0
        );
    }

    #[test]
    fn breaker_signature_spawns_soul_waves_and_surge_buff() {
        let mut app = signature_app();
        let player = spawn_player(&mut app);
        app.world_mut().write_message(HeroSkillTriggered {
            hero: HeroArchetype::Breaker,
            origin: Vec2::ZERO,
            destination: Vec2::ZERO,
        });
        app.update();
        let waves = app
            .world_mut()
            .query::<&crate::game::hero_arts::SoulWave>()
            .iter(app.world())
            .count();
        assert!(
            (14..=20).contains(&waves),
            "soul wave count scales 14-20 with kills (got {waves})"
        );
        assert!(app.world().get::<UniqueState>(player).unwrap().weapon_surge >= 2.6);
    }

    #[test]
    fn medic_signature_heals_but_never_above_max() {
        let mut app = signature_app();
        let player = spawn_player(&mut app);
        app.world_mut().get_mut::<Health>(player).unwrap().current = 95.0;
        app.world_mut().write_message(HeroSkillTriggered {
            hero: HeroArchetype::Medic,
            origin: Vec2::ZERO,
            destination: Vec2::ZERO,
        });
        app.update();
        let hp = app.world().get::<Health>(player).unwrap();
        assert!(hp.current > 95.0 && hp.current <= 100.0);
    }

    #[test]
    fn ghost_signature_grants_invulnerability_and_starts_slash() {
        let mut app = signature_app();
        let player = spawn_player(&mut app);
        app.world_mut().write_message(HeroSkillTriggered {
            hero: HeroArchetype::Ghost,
            origin: Vec2::ZERO,
            destination: Vec2::ZERO,
        });
        app.update();
        assert!(app.world().get::<Invulnerability>(player).unwrap().remaining >= 1.0);
        app.update();
        assert!(
            app.world()
                .get::<crate::game::hero_arts::PhantomSlashActive>(player)
                .is_some()
        );
    }
}
