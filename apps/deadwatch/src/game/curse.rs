use std::f32::consts::TAU;

use bevy::prelude::*;
use survivors_gameplay::{ActorDefeated, builds::ChestRarity};

use super::{
    Boss, Collider, DamageMessage, DamageSource, Elite, Enemy, EnemyAction, EnemyKind,
    GameplayConfig, Health, OrbitalHitCooldown, Player, RunEntity, RunRng, RunStats, Velocity,
    WorldPosition,
    chests::WorldChest,
    map::Arena,
    profile::Language,
    props::{MagnetOrb, WaveEventKind, WaveEventState},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CurseTier {
    #[default]
    Standard,
    BloodMoon,
    Abyss,
}

impl CurseTier {
    pub const ALL: [Self; 3] = [Self::Standard, Self::BloodMoon, Self::Abyss];

    pub fn enemy_health_mult(self) -> f32 {
        match self {
            Self::Standard => 1.0,
            Self::BloodMoon => 1.35,
            Self::Abyss => 1.75,
        }
    }

    pub fn enemy_speed_mult(self) -> f32 {
        match self {
            Self::Standard => 1.0,
            Self::BloodMoon => 1.14,
            Self::Abyss => 1.26,
        }
    }

    pub fn enemy_damage_mult(self) -> f32 {
        match self {
            Self::Standard => 1.0,
            Self::BloodMoon => 1.30,
            Self::Abyss => 1.65,
        }
    }

    pub fn reward_mult(self) -> f32 {
        match self {
            Self::Standard => 1.0,
            Self::BloodMoon => 1.5,
            Self::Abyss => 2.0,
        }
    }

    pub fn label(self, language: Language) -> &'static str {
        match (self, language) {
            (Self::Standard, Language::Chinese) => "标准守夜",
            (Self::Standard, Language::English) => "STANDARD",
            (Self::BloodMoon, Language::Chinese) => "血月契约",
            (Self::BloodMoon, Language::English) => "BLOOD MOON",
            (Self::Abyss, Language::Chinese) => "深渊降临",
            (Self::Abyss, Language::English) => "ABYSSAL NIGHT",
        }
    }

    pub fn description(self, language: Language) -> &'static str {
        match (self, language) {
            (Self::Standard, Language::Chinese) => "1.0x 敌人强度 · 1.0x 经验与金币",
            (Self::Standard, Language::English) => "1.0x Enemy Stats · 1.0x XP & Gold",
            (Self::BloodMoon, Language::Chinese) => "1.35x 血量 · 1.14x 移速 · +50% 经验与金币",
            (Self::BloodMoon, Language::English) => "1.35x HP · 1.14x Speed · +50% XP & Gold",
            (Self::Abyss, Language::Chinese) => "1.75x 血量 · 1.26x 移速 · +100% 收益 · 高频尸潮",
            (Self::Abyss, Language::English) => "1.75x HP · 1.26x Speed · +100% Rewards · Dense Hordes",
        }
    }
}

#[derive(Resource, Default)]
pub struct RunCurse {
    pub tier: CurseTier,
}

#[derive(Component)]
pub struct TreasureCarrier;

#[derive(Resource)]
pub struct HordeDirector {
    pub timer: f32,
    pub pattern: u32,
    pub last_level: u32,
}

impl Default for HordeDirector {
    fn default() -> Self {
        Self {
            timer: 32.0,
            pattern: 0,
            last_level: 1,
        }
    }
}

pub fn reset_horde_director(mut horde: ResMut<HordeDirector>) {
    *horde = HordeDirector::default();
}

/// Applies the selected Camp Curse tier to newly spawned enemies.
pub fn apply_curse_to_new_enemies(
    curse: Res<RunCurse>,
    mut enemies: Query<(&mut Enemy, &mut Health), Added<Enemy>>,
) {
    if curse.tier == CurseTier::Standard {
        return;
    }
    let hp_mult = curse.tier.enemy_health_mult();
    let spd_mult = curse.tier.enemy_speed_mult();
    let dmg_mult = curse.tier.enemy_damage_mult();
    let xp_mult = curse.tier.reward_mult();
    for (mut enemy, mut health) in &mut enemies {
        health.max *= hp_mult;
        health.current = health.max;
        enemy.speed *= spd_mult;
        enemy.contact_damage *= dmg_mult;
        enemy.experience = ((enemy.experience as f32) * xp_mult).round() as u32;
    }
}

/// Blasts and knocks back nearby enemies on every player level-up.
#[allow(clippy::type_complexity)]
pub fn level_up_shockwave(
    stats: Res<RunStats>,
    arena: Option<Res<Arena>>,
    mut horde: ResMut<HordeDirector>,
    mut damage: MessageWriter<DamageMessage>,
    mut defeated: MessageWriter<ActorDefeated>,
    players: Query<&WorldPosition, With<Player>>,
    mut enemies: Query<
        (Entity, &mut WorldPosition, &Collider, Option<&Boss>),
        (With<Enemy>, Without<Player>),
    >,
) {
    let level = stats.progression.level();
    if level <= horde.last_level {
        horde.last_level = level;
        return;
    }
    horde.last_level = level;
    let Ok(player_pos) = players.single() else {
        return;
    };
    defeated.write(ActorDefeated {
        position: player_pos.0,
        importance: 2,
    });
    let blast_damage = 22.0 + (level as f32) * 4.0;
    for (entity, mut enemy_pos, collider, boss) in &mut enemies {
        let delta = enemy_pos.0 - player_pos.0;
        let dist = delta.length();
        if dist <= 235.0 {
            damage.write(DamageMessage {
                target: entity,
                amount: blast_damage,
                source: DamageSource::Ability,
            });
            if boss.is_none() {
                let dir = delta.normalize_or_zero();
                let start = enemy_pos.0;
                let target = start + dir * 74.0;
                enemy_pos.0 = arena.as_ref().map_or(target, |arena| {
                    arena.obstacles().slide_circle(start, target, collider.radius)
                });
            }
        }
    }
}

/// Periodically spawns dramatic tactical horde formations (encirclement rings & hunter ambushes).
#[allow(clippy::too_many_arguments)]
pub fn spawn_horde_formations(
    mut commands: Commands,
    time: Res<Time<Fixed>>,
    config: Res<GameplayConfig>,
    curse: Res<RunCurse>,
    arena: Option<Res<Arena>>,
    mut rng: ResMut<RunRng>,
    mut horde: ResMut<HordeDirector>,
    mut events: ResMut<WaveEventState>,
    players: Query<&WorldPosition, With<Player>>,
    active_enemies: Query<(), With<Enemy>>,
) {
    horde.timer -= time.delta_secs();
    if horde.timer > 0.0 {
        return;
    }
    horde.timer = match curse.tier {
        CurseTier::Abyss => 28.0,
        CurseTier::BloodMoon => 34.0,
        CurseTier::Standard => 40.0,
    };
    if active_enemies.iter().len() + 16 >= config.spawning.max_enemies {
        return;
    }
    let Ok(player_pos) = players.single() else {
        return;
    };

    let pattern = horde.pattern % 2;
    horde.pattern = horde.pattern.wrapping_add(1);
    let resolve = |raw: Vec2, radius: f32| {
        arena
            .as_ref()
            .map_or(raw, |a| a.obstacles().slide_circle(player_pos.0, raw, radius))
    };

    if pattern == 0 {
        // Encirclement Ring: 12 Walkers closing in from all angles
        let archetype = &config.enemies.walker;
        let radius = config.enemies.base_radius * archetype.scale;
        for idx in 0..12 {
            let angle = (idx as f32) * (TAU / 12.0);
            let pos = resolve(player_pos.0 + Vec2::from_angle(angle) * 340.0, radius);
            commands.spawn((
                Enemy {
                    speed: archetype.speed * 1.08,
                    contact_damage: archetype.contact_damage,
                    experience: archetype.experience + 3,
                    kind: EnemyKind::Walker,
                },
                EnemyAction::default(),
                Health::new(archetype.health),
                Collider { radius },
                OrbitalHitCooldown::default(),
                RunEntity,
                Velocity::default(),
                WorldPosition(pos),
            ));
        }
        events.active = Some(WaveEventKind::Encirclement);
        events.banner_timer = 4.0;
    } else {
        // Hunter Ambush Pack + Golden Treasure Carrier
        let hunter = &config.enemies.hunter;
        let radius = config.enemies.base_radius * hunter.scale;
        let base_angle = rng.range_f32(0.0, TAU);
        for idx in 0..6 {
            let spread = ((idx as f32) - 2.5) * 0.16;
            let pos = resolve(
                player_pos.0 + Vec2::from_angle(base_angle + spread) * 380.0,
                radius,
            );
            commands.spawn((
                Enemy {
                    speed: hunter.speed,
                    contact_damage: hunter.contact_damage,
                    experience: hunter.experience + 4,
                    kind: EnemyKind::Hunter,
                },
                EnemyAction::default(),
                Health::new(hunter.health),
                Collider { radius },
                OrbitalHitCooldown::default(),
                RunEntity,
                Velocity::default(),
                WorldPosition(pos),
            ));
        }
        let carrier_pos = resolve(
            player_pos.0 + Vec2::from_angle(base_angle + 0.5) * 320.0,
            radius * 1.25,
        );
        commands.spawn((
            Enemy {
                speed: hunter.speed * 0.92,
                contact_damage: hunter.contact_damage * 0.8,
                experience: hunter.experience * 4,
                kind: EnemyKind::Hunter,
            },
            Elite,
            TreasureCarrier,
            EnemyAction::default(),
            Health::new(hunter.health * 3.2),
            Collider {
                radius: radius * 1.25,
            },
            OrbitalHitCooldown::default(),
            RunEntity,
            Velocity::default(),
            WorldPosition(carrier_pos),
        ));
        events.active = Some(WaveEventKind::AmbushPack);
        events.banner_timer = 4.0;
    }
}

/// Guarantees a Treasure Chest + Magnet Orb when a TreasureCarrier is slain.
pub fn drop_carrier_treasure(
    mut commands: Commands,
    carriers: Query<(&WorldPosition, &Health), With<TreasureCarrier>>,
) {
    for (pos, health) in &carriers {
        if health.current <= 0.0 {
            commands.spawn((
                WorldChest {
                    rarity: ChestRarity::Rare,
                },
                RunEntity,
                WorldPosition(pos.0),
            ));
            commands.spawn((MagnetOrb, RunEntity, WorldPosition(pos.0 + Vec2::new(22.0, 0.0))));
        }
    }
}
