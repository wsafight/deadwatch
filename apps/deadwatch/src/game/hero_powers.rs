use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use survivors_gameplay::{
    ActorDefeated,
    skills::{SkillFeedback, SkillKind},
};

use super::{
    Boss, Collider, DamageMessage, DamageSource, Enemy, EnemySpatialIndex, Health, Invulnerability,
    Player, RunStats, WorldPosition,
    hero_summons::{
        RuneTurret, SoulWraith, trigger_artificer_overclock, trigger_necromancer_detonation,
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
    pub(crate) wraiths: WraithQuery<'w, 's>,
    pub(crate) turrets: TurretQuery<'w, 's>,
}

// Signature skill tuning, one block per hero. All values unchanged from the
// previously inline literals; they are named so balance passes edit them here.
pub(crate) const SIGNATURE_POWER_BASE: f32 = 0.5;
const SIGNATURE_LEVEL_SCALE: f32 = 0.14;
const SIGNATURE_WEAPON_SURGE: f32 = 2.6;
// Survivor — Thunder Leap + Sky Thunder.
const THUNDER_LEAP_RADIUS: f32 = 250.0;
const THUNDER_LEAP_MAX_TARGETS: usize = 5;
const THUNDER_LEAP_DAMAGE: f32 = 44.0;
const SKY_THUNDER_MIN_RANGE: f32 = 220.0;
const SKY_THUNDER_MAX_RANGE: f32 = 720.0;
const SKY_THUNDER_MAX_TARGETS: usize = 4;
const SKY_THUNDER_DAMAGE: f32 = 52.0;
// Runner — Frost Chain + Frost Blink.
const FROST_CHAIN_RADIUS: f32 = 235.0;
const FROST_CHAIN_MAX_TARGETS: usize = 7;
const FROST_CHAIN_DAMAGE: f32 = 42.0;
const FROST_NOVA_RADIUS: f32 = 155.0;
const FROST_NOVA_DAMAGE: f32 = 34.0;
const FROST_NOVA_PUSH: f32 = 44.0;
// Medic — Holy Nova.
const HOLY_NOVA_BASE_HEAL: f32 = 18.0;
const HOLY_NOVA_LEVEL_HEAL: f32 = 1.5;
const HOLY_NOVA_MAX_HEAL: f32 = 42.0;
const HOLY_NOVA_RADIUS: f32 = 215.0;
const HOLY_NOVA_DAMAGE: f32 = 30.0;
const HOLY_NOVA_PUSH: f32 = 72.0;
// Breaker — Soul Requiem.
const REQUIEM_BASE_WAVES: usize = 14;
const REQUIEM_KILLS_PER_WAVE: u32 = 25;
const REQUIEM_BONUS_CAP: usize = 6;
const REQUIEM_WAVE_DAMAGE: f32 = 48.0;
const REQUIEM_BLAST_RADIUS: f32 = 210.0;
const REQUIEM_BLAST_DAMAGE: f32 = 54.0;
const REQUIEM_BLAST_PUSH: f32 = 48.0;
// Warden — Gravity Vortex + Earthshaker Spin.
const VORTEX_ART_RADIUS: f32 = 245.0;
const VORTEX_ART_TICK_DAMAGE: f32 = 24.0;
const EARTHSHAKER_AXE_SPIN: f32 = 2.6;
const EARTHSHAKER_REFLECT: f32 = 3.8;
const EARTHSHAKER_INVULN: f32 = 0.75;
const EARTHSHAKER_RADIUS: f32 = 200.0;
const EARTHSHAKER_DAMAGE: f32 = 52.0;
// Artificer — Overclock.
const OVERCLOCK_TURRET_DURATION: f32 = 3.5;
const OVERCLOCK_TURRET_MIN_REMAINING: f32 = 8.0;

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
    let power = build.stat("damage").max(SIGNATURE_POWER_BASE) * (1.0 + level_bonus * SIGNATURE_LEVEL_SCALE);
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
        unique.weapon_surge = unique.weapon_surge.max(SIGNATURE_WEAPON_SURGE);
        match event.hero {
            HeroArchetype::Survivor => {
                // Thunder Leap: chain lightning strikes up to 5 enemies around landing
                let mut targets: Vec<(Entity, Vec2, f32, u64)> = spatial
                    .nearby(event.destination, THUNDER_LEAP_RADIUS)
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
                for (entity, pos, _, _) in targets.into_iter().take(THUNDER_LEAP_MAX_TARGETS) {
                    damage.write(DamageMessage {
                        target: entity,
                        amount: THUNDER_LEAP_DAMAGE * power,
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
                        (hp.current > 0.0 && d2 > SKY_THUNDER_MIN_RANGE * SKY_THUNDER_MIN_RANGE && d2 <= SKY_THUNDER_MAX_RANGE * SKY_THUNDER_MAX_RANGE).then_some((
                            entity,
                            pos.0,
                            d2,
                            sim_id.map_or(entity.to_bits(), |id| id.0),
                        ))
                    })
                    .collect();
                sky_targets.sort_by(|a, b| a.2.total_cmp(&b.2).then(a.3.cmp(&b.3)));
                for (entity, pos, _, _) in sky_targets.into_iter().take(SKY_THUNDER_MAX_TARGETS) {
                    damage.write(DamageMessage {
                        target: entity,
                        amount: SKY_THUNDER_DAMAGE * power,
                        source: DamageSource::Ability,
                    });
                    art_vfx.write(crate::game::hero_arts::ArtVfxEvent::SkyThunder { target: pos });
                }
            }
            HeroArchetype::Runner => {
                // Frost Chain + Frost Blink: rapid zig-zag frost slashes + twin frost novas
                let mut chain_prev = event.origin;
                let sleight_targets: Vec<(Entity, Vec2)> = spatial
                    .nearby(event.destination, FROST_CHAIN_RADIUS)
                    .filter_map(|e| {
                        let (ent, pos, _, hp, _, _) = enemies.get(e).ok()?;
                        (hp.current > 0.0).then_some((ent, pos.0))
                    })
                    .take(FROST_CHAIN_MAX_TARGETS)
                    .collect();
                for (entity, pos) in sleight_targets {
                    damage.write(DamageMessage {
                        target: entity,
                        amount: FROST_CHAIN_DAMAGE * power,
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
                        radius: FROST_NOVA_RADIUS,
                    });
                    for e in spatial.nearby(center, FROST_NOVA_RADIUS) {
                        let Ok((entity, mut pos, col, hp, boss, _)) = enemies.get_mut(e) else {
                            continue;
                        };
                        if hp.current <= 0.0 {
                            continue;
                        }
                        damage.write(DamageMessage {
                            target: entity,
                            amount: FROST_NOVA_DAMAGE * power,
                            source: DamageSource::Ability,
                        });
                        if boss.is_none() {
                            push_enemy(&mut pos.0, center, FROST_NOVA_PUSH, col.radius);
                        }
                    }
                }
            }
            HeroArchetype::Medic => {
                // Holy Nova: instant +18 HP heal + holy knockback pulse
                let heal = (HOLY_NOVA_BASE_HEAL + level_bonus * HOLY_NOVA_LEVEL_HEAL).min(HOLY_NOVA_MAX_HEAL);
                player_hp.current = (player_hp.current + heal).min(player_hp.max);
                feedback.write(SkillFeedback {
                    actor: player_entity,
                    kind: SkillKind::Barrier,
                    from: event.destination,
                    to: event.destination,
                    radius: HOLY_NOVA_RADIUS,
                });
                for e in spatial.nearby(event.destination, HOLY_NOVA_RADIUS) {
                    let Ok((entity, mut pos, col, hp, boss, _)) = enemies.get_mut(e) else {
                        continue;
                    };
                    if hp.current <= 0.0 {
                        continue;
                    }
                    damage.write(DamageMessage {
                        target: entity,
                        amount: HOLY_NOVA_DAMAGE * power,
                        source: DamageSource::Ability,
                    });
                    if boss.is_none() {
                        push_enemy(&mut pos.0, event.destination, HOLY_NOVA_PUSH, col.radius);
                    }
                }
            }
            HeroArchetype::Breaker => {
                // Soul Requiem: 14-20 radial piercing crimson soul waves (scaled by kills) + blast
                let soul_waves = REQUIEM_BASE_WAVES + ((stats.kills / REQUIEM_KILLS_PER_WAVE) as usize).min(REQUIEM_BONUS_CAP);
                super::hero_arts::spawn_soul_waves(
                    &mut commands,
                    event.origin,
                    soul_waves,
                    REQUIEM_WAVE_DAMAGE * power,
                );
                feedback.write(SkillFeedback {
                    actor: player_entity,
                    kind: SkillKind::Meteor,
                    from: event.origin,
                    to: event.origin,
                    radius: REQUIEM_BLAST_RADIUS,
                });
                defeated.write(ActorDefeated {
                    position: event.origin,
                    importance: 2,
                });
                for e in spatial.nearby(event.origin, REQUIEM_BLAST_RADIUS) {
                    let Ok((entity, mut pos, col, hp, boss, _)) = enemies.get_mut(e) else {
                        continue;
                    };
                    if hp.current <= 0.0 {
                        continue;
                    }
                    damage.write(DamageMessage {
                        target: entity,
                        amount: REQUIEM_BLAST_DAMAGE * power,
                        source: DamageSource::Ability,
                    });
                    if boss.is_none() {
                        push_enemy(&mut pos.0, event.origin, REQUIEM_BLAST_PUSH, col.radius);
                    }
                }
            }
            HeroArchetype::Warden => {
                // Gravity Vortex + Earthshaker Spin: pulls enemies into a 2.5s vortex + axe spin + thorns
                super::hero_arts::spawn_gravity_vortex(
                    &mut commands,
                    event.destination,
                    VORTEX_ART_RADIUS,
                    VORTEX_ART_TICK_DAMAGE * power,
                );
                unique.axe_spin = unique.axe_spin.max(EARTHSHAKER_AXE_SPIN);
                unique.reflect = unique.reflect.max(EARTHSHAKER_REFLECT);
                invuln.remaining = invuln.remaining.max(EARTHSHAKER_INVULN);
                for e in spatial.nearby(event.destination, EARTHSHAKER_RADIUS) {
                    let Ok((entity, _, _, hp, _, _)) = enemies.get(e) else {
                        continue;
                    };
                    if hp.current <= 0.0 {
                        continue;
                    }
                    damage.write(DamageMessage {
                        target: entity,
                        amount: EARTHSHAKER_DAMAGE * power,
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
                    turret.overclock = turret.overclock.max(OVERCLOCK_TURRET_DURATION);
                    turret.remaining = turret.remaining.max(OVERCLOCK_TURRET_MIN_REMAINING);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{Collider, unique::UniqueState};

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
