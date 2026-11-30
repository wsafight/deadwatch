use crate::{
    app_state::GameState,
    game::{
        Player, RunKit, RunStats, Velocity, WorldPosition,
        hero_powers::HeroArchetype,
        props::MagnetSurge,
        unique::UniqueState,
    },
};
use bevy::prelude::*;
use survivors_gameplay::{
    ActorDefeated, HitFeedback, WeaponFired,
    abilities::{AbilityHealing, AbilityPulse},
    builds::UpgradeResponse,
    pickups::{ExperienceCollected, HealingCollected},
};
use survivors_presentation::{
    logical_to_world,
    particles::{
        BurstStyle, EffectPriority, ParticleBurst, ParticlePlugin, ParticleRequest, ParticleSet,
        ParticleSettings, presets,
    },
};

pub(super) struct GameParticlesPlugin;
impl Plugin for GameParticlesPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(ParticlePlugin).add_systems(
            PostUpdate,
            (reset, upgrades, ambient_auras, combat, pickups, abilities, shots)
                .chain()
                .in_set(ParticleSet::Emit),
        );
    }
}

fn reset(
    players: Query<(Entity, &WorldPosition), With<Player>>,
    mut previous: Local<Option<Entity>>,
    mut settings: ResMut<ParticleSettings>,
    mut requests: MessageWriter<ParticleRequest>,
) {
    let player = players.single().ok();
    let current = player.map(|(entity, _)| entity);
    if *previous != current {
        requests.write(ParticleRequest::Clear);
        *previous = current;
    }
    settings.max_active = settings.max_active.max(1600);
    settings.max_per_frame = settings.max_per_frame.max(360);
    settings.max_bursts_per_frame = settings.max_bursts_per_frame.max(96);
    settings.origin = player.map_or(Vec3::ZERO, |(_, position)| {
        logical_to_world(position.0, 0.0)
    });
}

fn combat(
    state: Res<State<GameState>>,
    mut hits: MessageReader<HitFeedback>,
    mut deaths: MessageReader<ActorDefeated>,
    mut requests: MessageWriter<ParticleRequest>,
) {
    if *state.get() != GameState::Menu {
        for death in deaths.read().take(32) {
            requests.write(ParticleRequest::Burst(
                ParticleBurst::at(
                    logical_to_world(death.position, 20.0),
                    presets::defeat(death.importance),
                )
                .with_priority(if death.importance > 0 {
                    EffectPriority::Critical
                } else {
                    EffectPriority::Combat
                }),
            ));
        }
        for hit in hits.read().take(48) {
            if hit.amount.is_finite() && hit.amount > 0.0 {
                requests.write(ParticleRequest::Burst(
                    ParticleBurst::at(
                        logical_to_world(hit.position, 24.0),
                        if hit.player {
                            presets::hurt()
                        } else {
                            presets::impact(hit.critical)
                        },
                    )
                    .with_priority(if hit.player || hit.critical {
                        EffectPriority::Critical
                    } else {
                        EffectPriority::Combat
                    }),
                ));
            }
        }
    }
    deaths.clear();
    hits.clear();
}

fn shots(
    state: Res<State<GameState>>,
    mut fired: MessageReader<WeaponFired>,
    mut requests: MessageWriter<ParticleRequest>,
) {
    if *state.get() != GameState::Menu {
        for shot in fired.read().take(12) {
            requests.write(ParticleRequest::Burst(ParticleBurst {
                position: logical_to_world(shot.position + shot.direction * 18.0, 20.0),
                direction: logical_to_world(shot.direction, 0.0),
                style: presets::muzzle(),
                priority: EffectPriority::Ambient,
            }));
        }
    }
    fired.clear();
}

fn upgrades(
    state: Res<State<GameState>>,
    stats: Res<RunStats>,
    players: Query<&WorldPosition, With<Player>>,
    mut upgrades: MessageReader<UpgradeResponse>,
    mut requests: MessageWriter<ParticleRequest>,
    mut last_level: Local<u32>,
) {
    let level = stats.progression.level();
    let leveled_up = level > *last_level && *last_level > 0;
    *last_level = level;
    let earned = upgrades.read().any(|upgrade| upgrade.result.is_ok());
    upgrades.clear();
    if (earned || leveled_up)
        && *state.get() != GameState::Menu
        && let Ok(player) = players.single()
    {
        let origin = logical_to_world(player.0, 12.0);
        // 1. Golden ascension pillar
        requests.write(ParticleRequest::Burst(
            ParticleBurst::at(
                origin,
                BurstStyle {
                    count: 64,
                    radius: 24.0,
                    lifetime: Vec2::new(0.55, 1.15),
                    speed: Vec2::new(25.0, 85.0),
                    lift: Vec2::new(120.0, 240.0),
                    gravity: 25.0,
                    stretch: 2.2,
                    size: Vec2::new(6.0, 13.0),
                    color: Color::srgb(1.0, 0.90, 0.36),
                    end_color: Color::srgba(1.0, 0.48, 0.14, 0.0),
                    ..default()
                },
            )
            .with_priority(EffectPriority::Critical),
        ));
        // 2. Wide shockwave spark ring
        requests.write(ParticleRequest::Burst(
            ParticleBurst::at(
                logical_to_world(player.0, 6.0),
                BurstStyle {
                    count: 72,
                    radius: 108.0,
                    lifetime: Vec2::new(0.30, 0.65),
                    speed: Vec2::new(130.0, 260.0),
                    lift: Vec2::new(10.0, 45.0),
                    gravity: 40.0,
                    stretch: 2.6,
                    size: Vec2::new(5.0, 10.0),
                    color: Color::srgb(1.0, 0.96, 0.72),
                    end_color: Color::srgba(0.45, 0.85, 1.0, 0.0),
                    ..default()
                },
            )
            .with_priority(EffectPriority::Critical),
        ));
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn ambient_auras(
    time: Res<Time>,
    state: Res<State<GameState>>,
    stats: Res<RunStats>,
    kit: Res<RunKit>,
    surge: Res<MagnetSurge>,
    players: Query<(&WorldPosition, Option<&Velocity>, Option<&UniqueState>), With<Player>>,
    mut requests: MessageWriter<ParticleRequest>,
    mut cooldown: Local<f32>,
) {
    *cooldown = (*cooldown - time.delta_secs()).max(0.0);
    if *state.get() != GameState::Playing || *cooldown > 0.0 {
        return;
    }
    let Ok((player, velocity, unique)) = players.single() else {
        return;
    };
    let hero = HeroArchetype::from_id(kit.loadout.as_ref().map_or("survivor", |id| id.as_str()));
    let (primary, fade) = match hero {
        HeroArchetype::Survivor => (Color::srgb(0.45, 0.90, 1.0), Color::srgba(0.15, 0.45, 1.0, 0.0)),
        HeroArchetype::Runner => (Color::srgb(0.55, 0.98, 1.0), Color::srgba(0.25, 0.72, 1.0, 0.0)),
        HeroArchetype::Medic => (Color::srgb(0.55, 1.0, 0.72), Color::srgba(1.0, 0.88, 0.35, 0.0)),
        HeroArchetype::Breaker => (Color::srgb(1.0, 0.55, 0.16), Color::srgba(0.95, 0.18, 0.05, 0.0)),
        HeroArchetype::Warden => (Color::srgb(1.0, 0.78, 0.28), Color::srgba(0.95, 0.30, 0.12, 0.0)),
        HeroArchetype::Ghost => (Color::srgb(0.84, 0.36, 1.0), Color::srgba(0.45, 0.08, 0.85, 0.0)),
        HeroArchetype::Necromancer => (Color::srgb(0.28, 1.0, 0.78), Color::srgba(0.08, 0.55, 0.42, 0.0)),
        HeroArchetype::Artificer => (Color::srgb(1.0, 0.78, 0.28), Color::srgba(0.85, 0.45, 0.08, 0.0)),
    };
    let spinning = unique.is_some_and(|u| u.axe_spin > 0.0 || u.reflect > 0.0);
    if surge.remaining > 0.0 {
        *cooldown = 0.09;
        requests.write(ParticleRequest::Burst(
            ParticleBurst::at(
                logical_to_world(player.0, 10.0),
                BurstStyle {
                    count: 16,
                    radius: 46.0,
                    lifetime: Vec2::new(0.25, 0.55),
                    speed: Vec2::new(22.0, 72.0),
                    lift: Vec2::new(45.0, 120.0),
                    gravity: 0.0,
                    stretch: 1.8,
                    size: Vec2::new(4.0, 8.5),
                    color: Color::srgb(0.32, 0.95, 1.0),
                    end_color: Color::srgba(0.55, 0.35, 1.0, 0.0),
                    ..default()
                },
            )
            .with_priority(EffectPriority::Ambient),
        ));
    } else if spinning {
        *cooldown = 0.08;
        requests.write(ParticleRequest::Burst(
            ParticleBurst::at(
                logical_to_world(player.0, 14.0),
                BurstStyle {
                    count: 14,
                    radius: 42.0,
                    lifetime: Vec2::new(0.18, 0.40),
                    speed: Vec2::new(60.0, 150.0),
                    lift: Vec2::new(15.0, 60.0),
                    gravity: 40.0,
                    stretch: 2.4,
                    size: Vec2::new(4.5, 9.0),
                    color: primary,
                    end_color: fade,
                    ..default()
                },
            )
            .with_priority(EffectPriority::Combat),
        ));
    } else if stats.combo >= 25 {
        *cooldown = 0.14;
        let crimson = stats.combo >= 60;
        requests.write(ParticleRequest::Burst(
            ParticleBurst::at(
                logical_to_world(player.0, 8.0),
                BurstStyle {
                    count: if crimson { 14 } else { 8 },
                    radius: 28.0,
                    lifetime: Vec2::new(0.28, 0.55),
                    speed: Vec2::new(18.0, 52.0),
                    lift: Vec2::new(60.0, 135.0),
                    gravity: 0.0,
                    stretch: 1.9,
                    size: Vec2::new(4.5, 8.5),
                    color: if crimson {
                        Color::srgb(1.0, 0.28, 0.18)
                    } else {
                        Color::srgb(1.0, 0.72, 0.22)
                    },
                    end_color: Color::srgba(0.85, 0.14, 0.06, 0.0),
                    ..default()
                },
            )
            .with_priority(EffectPriority::Ambient),
        ));
    } else if velocity.is_some_and(|v| v.0.length_squared() > 100.0) {
        *cooldown = 0.12;
        requests.write(ParticleRequest::Burst(
            ParticleBurst::at(
                logical_to_world(player.0, 6.0),
                BurstStyle {
                    count: 5,
                    radius: 14.0,
                    lifetime: Vec2::new(0.22, 0.44),
                    speed: Vec2::new(12.0, 36.0),
                    lift: Vec2::new(24.0, 65.0),
                    gravity: 0.0,
                    stretch: 1.6,
                    size: Vec2::new(3.5, 6.5),
                    color: primary,
                    end_color: fade,
                    ..default()
                },
            )
            .with_priority(EffectPriority::Ambient),
        ));
    }
}

#[allow(clippy::too_many_arguments)]
fn pickups(
    time: Res<Time>,
    state: Res<State<GameState>>,
    players: Query<&WorldPosition, With<Player>>,
    mut experience: MessageReader<ExperienceCollected>,
    mut healing: MessageReader<HealingCollected>,
    mut gold: MessageReader<survivors_gameplay::pickups::GoldCollected>,
    mut requests: MessageWriter<ParticleRequest>,
    mut cooldown: Local<f32>,
) {
    *cooldown = (*cooldown - time.delta_secs()).max(0.0);
    let collected = experience.read().any(|event| event.value > 0);
    let healed = healing
        .read()
        .any(|event| event.amount.is_finite() && event.amount > 0.0);
    let coined = gold.read().any(|event| event.value > 0);
    experience.clear();
    healing.clear();
    gold.clear();
    if *cooldown > 0.0 || *state.get() == GameState::Menu {
        return;
    }
    if (collected || healed || coined)
        && let Ok(player) = players.single()
    {
        *cooldown = 0.08;
        requests.write(ParticleRequest::Burst(
            ParticleBurst::at(
                logical_to_world(player.0, 12.0),
                if healed {
                    presets::healing()
                } else {
                    presets::pickup()
                },
            )
            .with_priority(EffectPriority::Ambient),
        ));
    }
}

fn abilities(
    time: Res<Time>,
    state: Res<State<GameState>>,
    positions: Query<&WorldPosition>,
    mut pulses: MessageReader<AbilityPulse>,
    mut healing: MessageReader<AbilityHealing>,
    mut requests: MessageWriter<ParticleRequest>,
    mut cooldown: Local<f32>,
) {
    *cooldown = (*cooldown - time.delta_secs()).max(0.0);
    if *state.get() != GameState::Menu {
        for pulse in pulses.read().take(8) {
            requests.write(ParticleRequest::Burst(ParticleBurst::at(
                logical_to_world(pulse.position, 6.0),
                presets::pulse(pulse.radius),
            )));
        }
        for heal in healing.read().take(8) {
            if *cooldown <= 0.0
                && heal.amount.is_finite()
                && heal.amount > 0.0
                && let Ok(position) = positions.get(heal.actor)
            {
                *cooldown = 0.18;
                requests.write(ParticleRequest::Burst(ParticleBurst::at(
                    logical_to_world(position.0, 12.0),
                    presets::healing(),
                )));
            }
        }
    }
    pulses.clear();
    healing.clear();
}
