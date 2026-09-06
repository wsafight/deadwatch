use crate::{PresentationClock, WorldVisual};
use bevy::{prelude::*, world_serialization::WorldInstanceReady};
use std::time::Duration;
use survivors_core::{Health, Velocity, WorldPosition};
use survivors_gameplay::{Player, RunEntity};

mod assets;
mod static_lod;
use assets::Rig;
pub use assets::*;

pub struct ModelPlugin;
impl Plugin for ModelPlugin {
    fn build(&self, app: &mut App) {
        crate::schedule::register(app);
        app.init_resource::<ModelCatalog>()
            .init_resource::<ModelPolicy>()
            .init_resource::<ModelLoadReport>()
            .init_resource::<PresentationClock>()
            .init_resource::<static_lod::StaticCache>()
            .add_message::<ModelLoadChanged>()
            .add_systems(Startup, setup)
            .add_systems(Update, animate.in_set(crate::PresentationSet::Animation))
            .add_systems(
                PostUpdate,
                (prepare, attach, hide_ready_proxies, static_lod::display)
                    .chain()
                    .in_set(crate::PresentationSet::Models),
            )
            .add_systems(
                PostUpdate,
                static_lod::capture.after(bevy::transform::TransformSystems::Propagate),
            );
    }
}
#[derive(Component)]
pub struct ModelActor(pub usize);
/// Higher values reserve animated detail ahead of ordinary actors.
#[derive(Component, Default)]
pub struct ModelPriority(pub u8);
#[derive(Component)]
pub struct ActorModel {
    child: Entity,
    kind: usize,
    proxy_mesh: Handle<Mesh>,
    proxy_material: Handle<StandardMaterial>,
    proxy_height: f32,
}
#[derive(Default)]
pub struct LodScratch {
    cooldown: f32,
    candidates: Vec<(Entity, u16, f32)>,
}
#[derive(Component)]
pub struct ModelReady;
#[derive(Component)]
struct RigScene {
    actor: Entity,
    rig: Rig,
}
#[derive(Component)]
pub struct RigPlayer {
    actor: Entity,
    nodes: Vec<AnimationNodeIndex>,
    current: usize,
    paused: bool,
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn attach(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<ActorAssets>,
    policy: Res<ModelPolicy>,
    players: Query<&WorldPosition, With<Player>>,
    actors: Query<
        (
            Entity,
            &WorldPosition,
            Option<&Player>,
            &ModelActor,
            Option<&Mesh3d>,
            Option<&MeshMaterial3d<StandardMaterial>>,
            Option<&static_lod::StaticActor>,
            Option<&ModelPriority>,
        ),
        Without<ActorModel>,
    >,
    existing: Query<(
        Entity,
        &ActorModel,
        Option<&WorldPosition>,
        Option<&ModelActor>,
        Option<&Player>,
        Option<&ModelPriority>,
    )>,
    mut heights: Query<&mut WorldVisual>,
    mut scratch: Local<LodScratch>,
) {
    if policy.validate().is_err() {
        return;
    }
    scratch.cooldown -= time.delta_secs();
    let rebalance = scratch.cooldown <= 0.0;
    if rebalance {
        scratch.cooldown = policy.interval;
    }
    let origin = players.single().map_or(Vec2::ZERO, |p| p.0);
    let priority = |player: bool, rank: Option<&ModelPriority>| {
        if player {
            256
        } else {
            u16::from(rank.map_or(0, |p| p.0))
        }
    };
    // Rank current and waiting actors together so distant rigs cannot monopolize the budget.
    let candidates = &mut scratch.candidates;
    candidates.clear();
    if rebalance {
        candidates.extend(existing.iter().filter_map(|(e, _, p, a, player, rank)| {
            let distance = p?.0.distance_squared(origin);
            (a.is_some() && distance <= policy.detach_distance.powi(2)).then_some((
                e,
                priority(player.is_some(), rank),
                distance * 0.85,
            ))
        }));
        candidates.extend(
            actors
                .iter()
                .filter_map(|(e, p, player, a, _, _, _, rank)| {
                    let distance = p.0.distance_squared(origin);
                    (distance <= policy.attach_distance.powi(2)
                        && assets.ready.get(a.0).is_some_and(Option::is_some))
                    .then_some((e, priority(player.is_some(), rank), distance))
                }),
        );
        let compare = |a: &(Entity, u16, f32), b: &(Entity, u16, f32)| {
            b.1.cmp(&a.1).then(a.2.total_cmp(&b.2)).then(a.0.cmp(&b.0))
        };
        candidates.sort_unstable_by(compare);
    }
    let desired: std::collections::HashSet<_> = candidates
        .iter()
        .take(policy.max_rigs)
        .map(|c| c.0)
        .collect();
    let mut count = existing.iter().len();
    for (entity, model, position, actor, _, _) in &existing {
        if position.is_none_or(|p| p.0.distance_squared(origin) > policy.detach_distance.powi(2))
            || actor.is_none_or(|actor| actor.0 != model.kind)
            || (rebalance && !desired.contains(&entity))
        {
            commands.entity(model.child).despawn();
            commands.entity(entity).remove::<(ActorModel, ModelReady)>();
            if position.is_some() {
                commands.entity(entity).insert((
                    Mesh3d(model.proxy_mesh.clone()),
                    MeshMaterial3d(model.proxy_material.clone()),
                ));
                if let Ok(mut visual) = heights.get_mut(entity) {
                    visual.center_height = model.proxy_height;
                }
            }
            count = count.saturating_sub(1);
        }
    }
    if !rebalance || count >= policy.max_rigs || policy.max_attachments == 0 {
        return;
    }
    let compare = |a: &(Entity, u16, f32), b: &(Entity, u16, f32)| {
        b.1.cmp(&a.1).then(a.2.total_cmp(&b.2)).then(a.0.cmp(&b.0))
    };
    let candidates = &mut scratch.candidates;
    candidates.clear();
    candidates.extend(actors.iter().filter_map(
        |(entity, position, player, actor, _, _, _, rank)| {
            let distance = position.0.distance_squared(origin);
            (desired.contains(&entity)
                && distance <= policy.attach_distance.powi(2)
                && assets.ready.get(actor.0).is_some_and(Option::is_some))
            .then_some((entity, priority(player.is_some(), rank), distance))
        },
    ));
    let available = (policy.max_rigs - count).min(policy.max_attachments);
    if candidates.len() > available {
        candidates.select_nth_unstable_by(available, compare);
        candidates.truncate(available);
    }
    candidates.sort_unstable_by(compare);
    for (entity, _, _) in candidates.drain(..) {
        let Ok((_, _, _, actor, mesh, material, fallback, _)) = actors.get(entity) else {
            continue;
        };
        let Some((proxy_mesh, proxy_material, proxy_height)) = fallback
            .map(|s| (s.mesh.clone(), s.material.clone(), s.height))
            .or_else(|| {
                Some((
                    mesh?.0.clone(),
                    material?.0.clone(),
                    heights.get(entity).ok()?.center_height,
                ))
            })
        else {
            continue;
        };
        let Some(rig) = &assets.ready[actor.0] else {
            continue;
        };
        let child = commands
            .spawn((
                RunEntity,
                WorldAssetRoot(rig.scene.clone()),
                RigScene {
                    actor: entity,
                    rig: rig.clone(),
                },
                Transform::from_scale(Vec3::splat(rig.scale)),
            ))
            .observe(ready_scene)
            .id();
        commands.entity(entity).add_child(child).insert(ActorModel {
            child,
            kind: actor.0,
            proxy_mesh,
            proxy_material,
            proxy_height,
        });
    }
}
#[allow(clippy::type_complexity)]
pub fn hide_ready_proxies(
    mut commands: Commands,
    mut actors: Query<
        (
            Entity,
            &Mesh3d,
            &MeshMaterial3d<StandardMaterial>,
            &mut ActorModel,
            &mut WorldVisual,
        ),
        With<ModelReady>,
    >,
) {
    for (entity, mesh, material, mut model, mut visual) in &mut actors {
        model.proxy_mesh = mesh.0.clone();
        model.proxy_material = material.0.clone();
        model.proxy_height = visual.center_height;
        visual.center_height = 0.0;
        commands
            .entity(entity)
            .remove::<(Mesh3d, MeshMaterial3d<StandardMaterial>)>();
    }
}
fn ready_scene(
    ready: On<WorldInstanceReady>,
    mut commands: Commands,
    scenes: Query<&RigScene>,
    actors: Query<&ActorModel>,
    children: Query<&Children>,
    mut players: Query<&mut AnimationPlayer>,
) {
    let Ok(scene) = scenes.get(ready.entity) else {
        return;
    };
    if !actors
        .get(scene.actor)
        .is_ok_and(|a| a.child == ready.entity)
    {
        return;
    }
    commands.entity(scene.actor).insert(ModelReady);
    for child in children.iter_descendants(ready.entity) {
        if let Ok(mut player) = players.get_mut(child) {
            let mut transitions = AnimationTransitions::new();
            transitions
                .play(&mut player, scene.rig.nodes[0], Duration::ZERO)
                .repeat();
            commands.entity(child).insert((
                AnimationGraphHandle(scene.rig.graph.clone()),
                transitions,
                RigPlayer {
                    actor: scene.actor,
                    nodes: scene.rig.nodes.clone(),
                    current: 0,
                    paused: false,
                },
            ));
        }
    }
}
pub fn animate(
    clock: Res<PresentationClock>,
    actors: Query<(&Velocity, &Health)>,
    mut animations: Query<(
        &mut AnimationPlayer,
        &mut AnimationTransitions,
        &mut RigPlayer,
    )>,
) {
    for (mut player, mut transitions, mut rig) in &mut animations {
        let Ok((velocity, health)) = actors.get(rig.actor) else {
            if !rig.paused {
                player.pause_all();
                rig.paused = true;
            }
            continue;
        };
        let next = if health.current <= 0.0 {
            2
        } else {
            usize::from(velocity.0.length_squared() > 4.0)
        };
        let changed = rig.current != next;
        if changed {
            let active = transitions.play(&mut player, rig.nodes[next], Duration::from_millis(100));
            if next != 2 {
                active.repeat();
            }
            rig.current = next;
        }
        let paused = !clock.running && health.current > 0.0;
        if changed || rig.paused != paused {
            if paused {
                player.pause_all();
            } else {
                player.resume_all();
            }
            rig.paused = paused;
        }
    }
}
