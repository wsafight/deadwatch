# Layered Libraries

Keep `crates/`: these packages are Rust libraries in a Cargo workspace. The name
does not impose a flat architecture. `apps/` contains executable hosts, while
`checks/` contains independent compile fixtures. No directory rename is needed.

## Dependency Direction

Arrows mean "depends on". Direct dependencies on lower layers are allowed.

```text
deadwatch -> survivors_presentation -> survivors_gameplay -> survivors_core
deadwatch -> survivors_ui ------------------------------> survivors_core
deadwatch -> survivors_tools ---------------------------> survivors_core
deadwatch -> survivors_gameplay / survivors_core
survivors_presentation -> survivors_core
```

`survivors_core` depends on none of the other workspace packages. Gameplay may
depend only on core. Presentation may depend on gameplay and core. UI (`survivors_ui`)
and tools (`survivors_tools`) are sibling capability libraries depending only on core,
not on 3D presentation or the application. The app is the composition root and may
depend directly on all five libraries.

## Ownership

| Package | Reusable responsibility | Does not own |
| --- | --- | --- |
| `survivors_core` | Logical components, fixed stages, algorithms, pools, collision/navigation composition, replay/configuration primitives, progression, persistence and metrics | Player identity, concrete game states or rendering |
| `survivors_gameplay` | Gameplay contracts, weapons/pickups, spawn/wave directors, optional content schemas, builds/loadouts, metagame transactions and session control | Concrete characters, prices, catalog instances, enemy roster, UI or asset paths |
| `survivors_presentation` | XY/XZ mapping, interpolation, camera, model diagnostics/animation, configurable feedback and sound | GLB paths, game state, map, Boss UI or character profiles |
| `survivors_tools` | Performance sampling/export/gates, bounded content reads and validated JSON edits | Benchmark workload, content schema, CLI commands or replay orchestration |
| `deadwatch` | Configuration/assets, UI, composition and remaining game-specific adapters | Copies of extracted progression, purchase, loadout or session mechanisms |

The simulation plane remains independent of rendering. Core, gameplay and the
app's `src/game` do not reference `Transform`, `Mesh3d`, `Camera3d` or `Sprite`.
They exchange `WorldPosition`, `Facing` and messages with presentation. Camera
markers now belong to presentation, not game components.

## Capability Selection

All libraries have empty default features. Select capabilities through Cargo;
there is no runtime capability manager, dynamic Rust loader or code hot swapping.
Normal game-state gates and content settings are still runtime data.

- Core: see its [capability table](../crates/survivors_core/README.md).
- Gameplay: `weapons`, `pickups`, `targeting`, `attacks`, `content`, `metagame`,
  `combat`, `quests`, `abilities`, `skills`, `builds`, `loadouts`, `session`, `director`.
- Presentation: `view`, `interpolation`, `sprite-view`, `models`, `feedback`, `audio`,
  `ui`, `ability-fx`, `particles`, `skill-fx`.
- Tools: `diagnostics`, `render-timing`, `content`.

The application's `hot-reload` forwards to core configuration watching.
`render-timing` forwards to tools. A host can use gameplay without presentation,
view mapping without full models/audio, or content tools without diagnostics.
Bevy features are additive within a build; feature selection does not unregister
another dependency's enabled features.

## Host Contracts

The app explicitly schedules simulation systems in core's ordered stages:
Prepare, Move, Index, Attack, Resolve, Cleanup. Gameplay's `PickupPlugin` registers
resources and messages only; it does not silently install simulation systems.
The host supplies playing-state gates and chains producers before consumers so
deferred pool releases are applied before another system queries those entities.

Pickup settings are synchronized before budget enforcement. Damage/death resolution
precedes pickup collection. XP messages feed app-owned progression; effective heal
messages feed statistics. A new run clears messages, overflow and run IDs. Resume
does not reset a run. Projectile volleys share one inactive iterator and one budget
per step, preserving deferred-command pooling behavior.

Core orders swept-circle contacts and composes static obstacle routing, but the host
still filters targets and owns map construction. Gameplay admits spawn counts and
publishes weapon impacts; the host chooses enemies and translates impacts into its
damage policy. Replay cursors schedule checkpoint work while host snapshots and
state transitions remain app-owned. Typed configuration watchers publish candidates;
the app retains bundle validation and live-versus-next-run merge policy.

Presentation reads app-injected `PresentationClock`, `ModelCatalog`, `ModelPolicy`
and `SoundSettings`. Catalog paths/clip names/scales are snapshotted at startup;
this is not asset-catalog hot reload. The app retains map, meshes, colors, occlusion,
weapon visuals, Boss telegraphs and profile-to-sound adapters.

Diagnostics receives `CaptureControl` before its tick/frame sampling systems.
The app owns workload setup, automatic input, upgrade selection and exit timing.
`PerformanceReport::reset` starts a new capture, including optional render samples;
the build ID is provided by the host. The app's build fingerprint includes all
four libraries' source/manifests and app features, preserving same-build replay checks.

See the library READMEs for exact plugin prerequisites and scheduling requirements.

## Enforcement And Verification

From the repository root:

```sh
bash checks/check-layers.sh
cargo check --manifest-path checks/core_host/Cargo.toml --target-dir target
cargo check --manifest-path checks/layer_host/Cargo.toml --target-dir target
cargo check --workspace --all-targets --all-features
cargo clippy --workspace --all-targets --all-features -- -D warnings
```

The dependency check parses Cargo metadata with `jq`, checking all declared local
dependencies, including optional/dev/build dependencies. Unknown workspace packages
must first be classified in the allowlist. `rg` also guards source boundaries.
CI enforces these checks, individual feature compilation/docs and Rust files below
500 lines. Independent hosts are separate Cargo workspaces, preventing app feature
unification from masking missing library dependencies.

Focused regression source covers volley atomicity/pool reuse, dead/full player
pickup behavior, effective healing, XP preservation and transactional content edits.
Workspace tests execute these cases; the independent framework host is also run
in CI. Extraction preserves the existing performance techniques; no FPS or
speedup is claimed. Hardware performance acceptance remains separate.

## Further Extraction

The framework follow-up moves arsenal/recipe mechanisms, data-defined upgrades,
account transactions and opt-in session requests into gameplay. App wrappers now
select content files, perform game-specific cross-validation and connect UI,
input preferences, persistence paths and replay/performance adapters.

Enemy composition/drop policy, map construction, Boss behavior, elemental synergy,
damage authorization, replay snapshots and platform adapters remain in the app.
Host-neutral hit ordering, navigation mechanics, spawn/wave pacing, replay cursor
state and typed configuration watching now live below it. This is an incremental
migration toward a thin host, not a claim that app contains only UI. Libraries never
import the application; APIs remain provisional workspace/path interfaces.

See [FRAMEWORK.md](FRAMEWORK.md) for contracts, configuration/save migration and
the independent `checks/framework_host` fixture. UI submits commands and reads
projections; dependency checks reject direct UI mutation of profiles/builds/loadouts
or run state. Optional `SessionPlugin` owns `RunState` and restart cleanup when
selected; lower-level users can continue supplying their own state machine.

## Foundation Follow-Up

[FOUNDATION.md](FOUNDATION.md) tracks the P0-P2 reliability/reuse work. Optional
composition plugins and stable system sets now reduce manual wiring; plugins do
not take over host state gates. Libraries validate incoming settings and report
model loading failures. Gameplay adds opt-in targeting/attack contracts; core adds
pool budgets/statistics/prewarm and a teleport helper. Presentation adds optional
position interpolation and XY sprites; tools adds structured captures and comparison.

`checks/starter_host` is an independent headless/2D/2.5D starting point, not a
dependency of the app or a benchmark. See its [README](../checks/starter_host/README.md).
No new workspace layer or runtime capability manager was introduced.

The combat follow-up adds `combat::resolve_hit` and `SkillPlugin<HostIndex>`.
Deadwatch retains packet/status definitions and its event adapter, while gameplay
owns authorization, mitigation, barrier/health/effect ordering and skill scheduling.
Tools exposes workload descriptors and observed activity floors without depending
on gameplay. The independent framework host exercises these interfaces with its
own IDs and in-memory state.

Skill definitions may now compose target pattern, damage/status intent and visual
preset. Gameplay owns bounded selection and casting; hosts still own mitigation
policy, status strength, stacking and damage ordering. Visual presets never serve
as damage semantics or source identity. The app retains its four shipped skills,
while the independent host demonstrates different RON-defined combinations.

Core `ConfigStore` is the in-memory configuration transaction. Gameplay
`ContentMigration` remaps owned IDs with an explicit alias table. Quests may list
stages and grant loadouts through `MetaProgress::grant`. Presentation particle
quality/priority only changes visual admission, never damage or simulation.
