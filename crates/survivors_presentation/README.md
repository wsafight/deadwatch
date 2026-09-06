# survivors_presentation

Optional presentation adapters depending on `survivors_gameplay` and
`survivors_core`, never the app. Default features are empty. `PresentationClock`
is always available and defaults to stopped; the host updates its `running` flag.

| Feature | API | Bevy capabilities |
| --- | --- | --- |
| `view` | Logical/world mapping, `WorldVisual`, `WorldCamera`, `FollowCamera`, sync/follow systems | Camera types; not the full 3D renderer |
| `interpolation` | `InterpolatedVisual`, fixed-step position interpolation | `view` |
| `sprite-view` | `SpriteVisual`, `SpriteViewPlugin`, XY transform sync | Bevy `2d` |
| `models` | Model catalog/actor/policy, budgeted rig attachment and animation systems | `view`, Bevy `3d` |
| `ability-fx` | Bounded area pulse and healing rings | `view`, Bevy `3d`, gameplay `abilities` |
| `particles` | `ParticlePlugin`, configurable bursts and bounded billboard batching | `view`, Bevy `3d`, core `random` |
| `skill-fx` | Lightning links, frost/meteor flashes and persistent barrier outlines | `particles`, gameplay `skills` |
| `feedback` | `FeedbackPlugin`, damage numbers from `HitFeedback` | `view`, Bevy `ui` |
| `audio` | `SoundPlugin`, `SoundSettings`, bounded synthesized impact sounds | Bevy audio/assets |
| `ui` | `scroll::scroll_panels` | Bevy `ui` |

## View And Models

`logical_to_world((x, y), height)` maps to `(x, height, -y)`. Add `WorldVisual` and
a `Transform` to logical actors. Schedule `sync_world_transforms` in PostUpdate
before Bevy transform propagation. It updates only changed inputs and preserves
scale. `FollowCamera` belongs on a camera marked `WorldCamera`; configure offset,
response, projection and initial look direction in the host. Following uses the
single gameplay `Player` and changes camera translation, not rotation.

`ViewPlugin` registers sync/follow systems. `ModelPlugin` initializes its resources,
registers status messages and installs model systems. Both use
`PresentationSchedulePlugin`; choose plugins or manual scheduling, not both.
`PresentationSet` orders Policy before Animation/Audio in Update, and
Proxies -> Models -> Sync -> Camera before transform propagation in PostUpdate.
Feedback follows propagation. The host configures state gates on these sets.

For models, register the appropriate Bevy asset/GLTF/scene/animation/render plugins
(normally `DefaultPlugins`), initialize `ModelPolicy` and `PresentationClock`, and
insert a `ModelCatalog` before Startup. Each `ModelSource` supplies a GLB path,
idle/moving/death clip names and a positive finite scale. `models::setup` snapshots
the catalog at Startup; modifying it afterwards is unsupported. Model indices are
stable for that session. Invalid/missing assets or clips leave the proxy visible.
`ModelLoadReport::states` exposes Loading/Ready/Failed; `ModelLoadChanged` emits
state transitions once. Ready means the GLTF scene/animation graph is prepared,
not that every actor hierarchy/texture is already visible. Terminal preparation
failures are not retried each frame. Recreate the session to use a repaired catalog.
Manual registration additionally requires `ModelLoadReport` and its message channel.

The host's actors have `ModelActor(index)`, logical position, `WorldVisual`, proxy
`Mesh3d` and `MeshMaterial3d<StandardMaterial>`. Schedule these PostUpdate systems
after creating/reconfiguring proxies, in a chain before transform propagation:

```text
models::prepare -> models::attach -> models::hide_ready_proxies
  -> sync_world_transforms -> follow_player
```

Schedule `models::animate` in Update after updating `PresentationClock`. Animated
actors provide `Velocity` and `Health`; live animation pauses with the clock, while
death animation may continue. Scene children carry `RunEntity` for run cleanup.
Removing logical position detaches inactive rigs. Changing/removing `ModelActor`
also detaches, restoring a proxy for active actors.

The default policy allows 48 rigs, selects at 5 Hz, attaches at most 8 per pass and
uses 700/800-unit attach/detach hysteresis. Scratch buffers are reused. Supply finite
distances with `0 <= attach_distance <= detach_distance` and a positive interval.
The budget is rebalanced at the configured interval: player first, then optional
`ModelPriority` (the app reserves Boss/elite detail), then distance. Existing rigs
receive a distance bias to avoid thrashing. Lowering the budget demotes excess rigs.
`ModelPlugin` bakes one ready pose per model kind after transform propagation,
merges primitives sharing a material, and reuses the resulting unskinned meshes
for actors without a rig. Thus budget/distance demotion retains the character's
shape and textures instead of a geometric placeholder. It reduces animation and
hierarchy cost, not polygon count. Initial loading, failed assets or unsupported
baking still use the host proxy. A model kind needs one ready rig to seed its cache;
a zero rig budget at startup therefore cannot bake static models.
Use `ModelPlugin` for this complete pipeline; manual use of the three exported
model systems alone retains the original geometric proxy behavior.
Map geometry, lighting, occlusion, concrete materials and weapon visuals remain host-owned.

`ModelSource::validate`, `ModelPolicy::validate` and `FollowCamera::validate` expose
typed field errors. Invalid LOD/follow policies skip work; they do not mutate the
provided configuration. Validate a candidate before replacing a live setting.

## Interpolation And 2D

With `interpolation`, add `InterpolatedVisual` to selected `WorldVisual` actors.
`ViewPlugin` then uses core `PreviousPosition` and fixed-clock overstep instead of
direct sync for those actors. Position interpolation adds one fixed step of display
latency; simulation, collision and replay state are unchanged. Missing history,
new/reused actors, a stopped presentation clock or travel beyond the configured
maximum distance snaps to the current position. A host that gates Sync on pause
instead freezes the last displayed position. Camera following uses the rendered
player position when available. Rotation currently uses the latest logical facing.

For explicit teleports, core's `teleport_position` updates current and previous
logical position together, without importing presentation types into simulation.
For XY sprites, select `sprite-view` and add `SpriteVisual`; use a host-owned
Camera2d. Do not add both `SpriteVisual` and `WorldVisual` to the same entity.
Independent examples are in [starter_host](../../checks/starter_host/README.md).

## Particles

Enable `particles` and register `ParticlePlugin` after Bevy's asset/render plugins
(normally `DefaultPlugins`). The host provides one 3D camera marked `WorldCamera`
and updates `PresentationClock.running` and `ParticleSettings.origin`. Positions,
directions, sizes and distances use rendered world units, with Y up. For the 2.5D
view, convert simulation coordinates using `logical_to_world`.

```rust,ignore
use bevy::prelude::*;
use survivors_presentation::particles::{
    ParticleBurst, ParticlePlugin, ParticleRequest, ParticleSet, presets,
};

fn emit(mut requests: MessageWriter<ParticleRequest>) {
    requests.write(ParticleRequest::Burst(ParticleBurst::at(
        Vec3::new(0.0, 24.0, 0.0), presets::impact(true),
    )));
}
// app.add_plugins(ParticlePlugin)
//    .add_systems(PostUpdate, emit.in_set(ParticleSet::Emit));
```

`ParticleSet` orders Emit -> Simulate -> Draw inside `PresentationSet::Feedback`.
Presets cover muzzle flashes, normal/critical hits, hurt, defeat, XP pickup,
healing, level-up and pulse rings. `BurstStyle` supports count, lifetime, size,
speed/lift ranges, horizontal spread, ring radius, gravity, drag, stretch and
start/end color. Each burst snapshots its style; ranges are `(minimum, maximum)`.

Defaults cap active particles at 768, new particles at 160 per rendered frame and
accepted bursts at 64 per frame, culling emissions beyond 1100 units from the host's
focus. `EffectQuality` scales burst counts (High 100%, Medium 50%, Low 25%) and
drops bursts below a minimum `EffectPriority` without consuming the per-frame burst
slot, so combat/critical effects keep capacity when cosmetic ones are filtered.
Default quality is High, so existing hosts keep full counts. Settings have a hard
limit of 4096; one burst supports at most 256 particles.
Invalid/disabled settings clear the field and consume requests. Over-budget,
invalid and distant bursts are discarded, never queued for later. `ParticleStats`
reports active/peak counts, total spawned and partially/fully dropped bursts.
This is a work-reduction policy, not a measured frame-time improvement.

One persistent batch entity uses one mesh, one material and one generated radial
alpha texture. Attribute/index buffers retain capacity, with no entity or asset
per particle. Billboard quads follow camera orientation and fade with age. This is
bounded CPU simulation with a dynamic mesh upload, not a GPU compute particle
engine. Its private RNG never consumes the simulation's `RunRng` resource.

The stopped clock freezes existing particles; incoming bursts may still spawn.
Particles continue aging without a camera when the clock runs. On run changes or
scene teardown, send `ParticleRequest::Clear` before new bursts; the batch itself
is persistent and not a `RunEntity`. Clear does not refund a frame's emission
budget or reset cumulative statistics. Gameplay events are mapped by the host;
the library never applies damage, pickups or progression.

## Feedback, Audio And UI

`SkillFxPlugin` consumes `SkillFeedback` after `ParticleSet::Emit` and before
simulation, registering `ParticlePlugin` when needed. Hosts provide Bevy gizmo/3D
plugins (normally `DefaultPlugins`) and actors with `WorldPosition`, `SkillBook`
and `Barrier`. It retains at most 64 flashes and consumes at most 32 new messages
per frame; excess messages are discarded. Particle bursts share the existing
global particle budget. Lightning links use deterministic zigzag geometry, frost
and meteors use expanding rings, and barriers follow the source actor. Animation
uses `PresentationClock`, removed actors clear their flashes, and no particle or
gizmo can damage an actor. Register particles only once when composing plugins.

`AbilityFxPlugin` consumes gameplay's pulse/healing messages, drawing at most 32
transient pulse rings and 32 healing indicators without per-hit mesh/material
allocation. Effects pause with `PresentationClock`; removing the source actor
clears them. The plugin draws feedback only and never applies damage or healing.

Register `FeedbackPlugin` after Bevy's UI plugins. It consumes `HitFeedback` in
PostUpdate after transform propagation, using one `WorldCamera` for projection.
Default damage numbers are bounded to 64 active and 12 new per frame; their age
pauses with `PresentationClock`. Clear `RunEntity` entities/messages on a new run.
`FeedbackSettings` configures font, normal/critical size, colors, lifetime, rise,
height, z-index and budgets. New numbers snapshot their style/lifetime; existing
numbers finish with their original settings. Invalid settings consume pending
messages without creating UI. Number lifetimes still advance without a camera.

Register `SoundPlugin` after Bevy asset/audio plugins. Insert `SoundSettings` before
Startup to choose the hit/player-hurt/critical frequencies (snapshotted then).
Enabled, volume, voice budget and cooldown settings are read each update. The
host's settings adapter should run before `sound::play`. Disabling sound consumes
pending messages and removes active impact voices. Supply finite volume/cooldown
and valid audio frequencies; defaults are 0.12 volume, 4 voices and 80 ms cooldown.
`SoundSettings::validate` checks volume 0..=1, nonnegative cooldown and frequencies
20..=20000 Hz. Invalid settings mute/remove voices. `SoundBank` supplies optional
normal/hurt/critical `AudioSource` handles; missing entries use synthesis. Host
assets share the same `ImpactVoice` budget. The host selects audio codec features
and is responsible for asset loading. These settings are data, not code hot reload.

`scroll::scroll_panels` is an exported system, not an auto-registered plugin; the
host schedules it after setting up Bevy UI/input and scrollable nodes.

All scene paths, animations, clock policy and profile bindings are supplied by
the app. See [ARCHITECTURE.md](../../docs/ARCHITECTURE.md) for ownership and deferred
runtime acceptance. Model rendering/audio have not been runtime revalidated after extraction.
