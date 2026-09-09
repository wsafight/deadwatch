use crate::{
    app_state::GameState,
    game::{Player, WorldPosition},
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
        EffectPriority, ParticleBurst, ParticlePlugin, ParticleRequest, ParticleSet,
        ParticleSettings, presets,
    },
};

pub(super) struct GameParticlesPlugin;
impl Plugin for GameParticlesPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(ParticlePlugin).add_systems(
            PostUpdate,
            (reset, upgrades, combat, pickups, abilities, shots)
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
    players: Query<&WorldPosition, With<Player>>,
    mut upgrades: MessageReader<UpgradeResponse>,
    mut requests: MessageWriter<ParticleRequest>,
) {
    let earned = upgrades.read().any(|upgrade| upgrade.result.is_ok());
    upgrades.clear();
    if earned
        && *state.get() != GameState::Menu
        && let Ok(player) = players.single()
    {
        requests.write(ParticleRequest::Burst(ParticleBurst::at(
            logical_to_world(player.0, 12.0),
            presets::level_up(),
        )));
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
