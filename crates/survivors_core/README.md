# survivors_core

Reusable Bevy 0.19 logic for games running on a 2D simulation plane. Rendering,
input policy, game states, enemy definitions and weapon behavior belong to upper layers.
The crate enables Bevy's `std` feature and does not require 3D or UI features.
Optional capabilities are selected at compile time. There is no runtime capability
manager, dynamic library loader or code hot swapping.

Core has no dependency on the other workspace libraries. Optional behavior
compositions live in [survivors_gameplay](../survivors_gameplay/README.md), rendered
adapters in [survivors_presentation](../survivors_presentation/README.md), and capture/
authoring tools in [survivors_tools](../survivors_tools/README.md). Hosts may depend
on any combination without making core import them. See the workspace
[architecture](../../docs/ARCHITECTURE.md) for enforced dependency directions.

## Capabilities

Default features are empty. Components (`WorldPosition`, `Velocity`, `Facing`,
`Collider`, `Health`, `Lifetime`) and `SurvivorsCorePlugin` are always available.

| Cargo feature | API | Additional dependency |
| --- | --- | --- |
| `movement` | `integrate_velocity` | None |
| `collision` | Swept-circle queries/ordered hit collection, `Obstacle`, `ObstacleIndex`, sliding and layers | Parry 2D |
| `navigation` | `NavigationGrid`, `FlowField` | pathfinding |
| `flow-navigation` | `FlowNavigation2d`, bounded obstacle-aware routing/projection/motion | `navigation`, `collision` |
| `stats` | `Attribute`, `StatModifier` | None |
| `effects` | `Effects<K>`, `EffectSpec<K>`, `StackPolicy` | None |
| `persistence` | `SaveSchema`, `SaveStore<T>`, `atomic_write` | Serde, JSON, tempfile |
| `input` | `ActionMap<A>`, `ActionBinding<A>` | Serde, Bevy keyboard/gamepad/serialize |
| `replay` | `ReplayTape<I,M>`, `ReplayCursor`, checkpoints and `checksum` | Serde, JSON, BLAKE3 |
| `metrics` | `SampleWindow`, `Percentiles`, `LatencyBudget`, `BudgetVerdict` | None |
| `random` | `RunRng` | None |
| `spatial` | `SpatialHash2d<T>`, `SeparationSolver<T>` | None |
| `weapons` | `WeaponSlots<K>` | None |
| `pool` | `spawn_pooled`, `release_pooled`, `trim_pool` | None |
| `combat` | `DamageRequest<S>`, `DamageApplied<S>`, `apply_damage` | None |
| `progression` | `LevelCurve`, `Experience`, `ExperienceGain` | None |
| `waves` | `WaveSchedule`, `WaveTimeline`, `WaveCadence` | None |
| `loot` | `WeightedTable<T>`, `DropTable<T>` | `random` |
| `config` | Parsing/staging plus typed RON asset loading and change/failure messages | RON, Serde, Bevy assets |
| `hot-reload` | Native configuration file watching | `config`, Bevy file watcher |

Each capability is independent except `flow-navigation`, which includes
`navigation` and `collision`; `loot`, which includes `random`; and `hot-reload`,
which includes `config`.
The `prelude` exports only enabled APIs. Enabling a feature makes its API
available; the host still registers and schedules the systems it needs.

`ConfigStore` holds a live snapshot and an optional pending candidate. `stage`
validates and queues; identical values clear pending. `commit` installs pending
without re-running host bundle checks. `transact` clones, mutates and validates
before replacing the live value. Invalid candidates never change `current`.
Hosts still merge live-vs-structural fields, persist files and reject bundles
that fail extra profile/content checks.

`combat` also provides `Allegiance`, `Defense`, `DamagePacket` and `DamageKind`.
The always-available `SimulationStage` orders Prepare, Move, Index, Attack, Resolve,
Cleanup. `PreviousPosition` and `snapshot_positions` support swept queries.

## New Capability Contracts

`Attribute` caches `(base + sum(flat)) * max(1 + sum(percent), 0) * product(multiplier)`
within explicit bounds. Stable source IDs replace/remove their own modifiers.
`Effects<K>` implements Refresh/Extend/Stack and batches periodic pulses; the host
applies the pulses and chooses effect meanings. `remove` and `clear` are explicit.

`DamagePacket::resolve` takes a host-supplied random sample in `[0,1)`. Physical
armor uses `100/(100+armor)`, fire uses resistance in `[0,1]`, pure damage bypasses
mitigation. `Allegiance::can_damage` checks explicit hostile masks, not entity type.

`Obstacle` uses axis-aligned rectangles on the simulation plane. `slide_circle`
uses Parry shape casting, at most three sliding iterations and penetration recovery.
`NavigationGrid` has at most 65536 four-connected cells. A reverse Dijkstra search
produces one reusable field; the host supplies geometry inflation and refresh policy.
`FlowNavigation2d` composes those APIs for one bounded static map: it rebuilds
blocked cells when actor clearance changes, refreshes a field when the goal cell
changes, bypasses the field for unobstructed paths, and constrains actor motion.
The host still supplies obstacle layout, clearance and goal-update cadence.

`SaveStore` validates a versioned JSON envelope, bounds reads/writes to 16 MiB,
atomically replaces files and retains the previous valid snapshot as a backup.
Schema migration is owned by `SaveSchema`. Newer versions are never overwritten;
backup recovery does not silently downgrade a newer primary. It is a single-writer
API, not a multi-process database. `atomic_write` alone has no backup policy.

`ActionMap::validate` rejects ambiguous bindings. `rebind` rejects keys occupied by
other actions. Stick input uses a radial deadzone. Register the host's InputPlugin
and native gamepad backend as appropriate; this feature does not add a window.

`ReplayTape` bounds input via the caller's frame limit and validates ordered
checkpoints. `checksum` hashes serialized values; canonical ordering and full-state
coverage belong to the host. It is not a deterministic simulation engine.
`ReplayCursor` shares frame/choice positions, checkpoint scheduling and completion
checks between recording and playback. The host captures snapshots, compares or
persists digests, and performs state transitions.
`SampleWindow` bounds memory and calculates nearest-rank percentiles on demand.

## Performance APIs

Always-available `ValidationError`/`validate_range` provide field-specific finite
numeric validation without requiring configuration assets or Serde. Upper-layer
settings expose their own `validate` methods using this error type.

With `pool`, `PoolBatch` shares one exact-size inactive iterator, active capacity
and allocation allowance for a whole fixed step. Check `can_spawn(count)` before
multi-entity operations; accepted spawns decrement the same budgets and update
`PoolStats`. `prewarm_pool` creates only a bounded inactive batch. Its factory must
not return active simulation components. Calls assume one batch/prewarm owner per
pool and that earlier deferred commands have been flushed. These are helpers,
not a resource registry or runtime capability manager.

Statistics distinguish normal allocations, reuses, prewarming and rejected spawn
requests. `reuse_ratio` excludes prewarming and is absent before any actual spawn.
Reset statistics separately from entities when starting a new capture. Custom
components retained by `release_pooled` must be reset by the host before reuse.

`SeparationSolver<T>` takes a snapshot of `SeparationBody<T>` with unique, stable
keys, positions and radii. `solve` retains its arrays and spatial buckets;
`corrections()` returns nonzero, bounded displacements to apply after the entire
snapshot has been processed. `work()` exposes candidate-pair and overlap counts.
The host supplies padding/strength/maximum step and controls update cadence.
The solver does not truncate dense neighborhoods or own movement systems.

`ObstacleIndex::new` validates and owns static rectangles in a Parry BVH. Use
`cast`, `blocked`, `overlaps` and `slide_circle` for indexed queries. `obstacles()`
returns an immutable slice for host inspection. Replace the whole index when map
geometry changes; never maintain a separate mutable list that can invalidate it.
The existing slice-based `slide_circle` remains available for small/simple callers.

`collect_swept_circle_hits` tests moving circles and writes contacts into a reused
vector in time/stable-ID order; stable IDs must be unique. An optional maximum time
excludes contacts at or behind an earlier blocker, and an invalid supplied cutoff
rejects the query. It does not decide hostility, piercing or damage.

`checksum` streams canonical JSON through a bounded stack buffer into BLAKE3,
without allocating an entire encoded document. Hosts still own snapshot lifetime,
ordering and checkpoint frequency.

`teleport_position` updates current/previous logical positions together and rejects
nonfinite destinations. This avoids sweeping a collision or interpolating a visual
across an intentional teleport without making core depend on a renderer.

`SampleWindow::summary_with_scratch` reuses a caller-owned `Vec<f64>` across refreshes.
`LatencyBudget::new` validates absolute P95/P99 limits and a minimum sample count;
`from_baseline` derives relative limits from sufficiently populated observations.
`evaluate` distinguishes Passed, Exceeded and InsufficientSamples. Hosts own workload
qualification, reporting and failure policy; the library sets no hardware targets.

## Integration

```toml
[dependencies]
bevy = { version = "0.19.1", default-features = false, features = ["std"] }
survivors_core = { path = "../bevy-rouge/crates/survivors_core", default-features = false, features = ["movement", "spatial", "weapons"] }
```

Register `MinimalPlugins` (headless) or `DefaultPlugins` (rendered), then
`SurvivorsCorePlugin::default()`. The core plugin sets a 60 Hz fixed timestep.
`SurvivorsCorePlugin::new(hz)` selects another positive finite frequency.

Add `integrate_velocity` to `FixedUpdate`, gated by your game's playing state.
The plugin does not register movement automatically, so the host can order
steering, movement, spatial indexing and collisions explicitly.

See [examples/headless.rs](examples/headless.rs) for a minimal host application.

## Public API

- `WorldPosition`, `Velocity`, `Facing`: simulation coordinates and movement.
- `Collider`: circle radius; broad/narrow collision rules belong to the host.
- `Health::damage` and `Health::heal`: clamped changes returning the applied amount.
  Nonpositive or nonfinite amounts are ignored. Invalid starting health becomes
  zero; valid operations normalize externally modified fields to `0 <= current <= max`.
  The host decides whether dead entities can be healed or revived.
- `Lifetime`: remaining duration; the host chooses how expiry releases an entity.
- `RunRng`: resettable seeded random stream; reproducible with the same call order.
  `below(upper)` uses unbiased rejection sampling in `0..upper`; `upper` must be
  positive. `one_in(0)` is false and `one_in(1)` is true. Float range bounds must
  be finite and ordered. Sequences are not a cross-version replay format.
- `SpatialHash2d<T>`: allocation-reusing spatial broad phase for copyable IDs.
  Rebuild after movement; `nearby` returns cell candidates, requiring exact distance checks.
  It visits the smaller of the requested grid rectangle and the occupied-cell list,
  with no per-query allocation. Candidate order is unspecified. Invalid positions
  are skipped during rebuild; invalid query centers/radii return no candidates.
  Cell sizes below one clamp to one; nonfinite cell sizes use 96.
- `WeaponSlots<K>`: bounded unique weapon IDs, levels and independent cooldowns.
  `equip_or_upgrade` returns `Full` or `MaxLevel` without changing the loadout.
  Call `tick` only while playing; call `trigger` after firing. The host supplies
  each weapon's maximum level and owns its configured stats and firing pattern.
  Invalid cooldown intervals and nonfinite/negative time deltas leave cooldowns unchanged.

## Experience Progression

Enable `progression`. `LevelCurve::linear(first, second, growth, maximum_level)`
uses the first two advancement costs, then adds `growth` per subsequent level.
`LevelCurve::from_costs` supports arbitrary positive per-level costs; an empty
table is already capped at level one. Constructors reject zero costs/level limits
and totals that overflow `u64`.

```rust,ignore
let curve = LevelCurve::linear(30, 48, 12, 100)?;
let mut experience = Experience::new(curve);
let gained = experience.grant(100);
assert_eq!(gained.levels, 2);
assert_eq!(experience.level(), 3);
assert_eq!(experience.current(), 22);
assert_eq!(experience.required(), Some(60));
```

`grant` returns accepted/discarded XP and the number of levels gained. Ordinary
non-leveling awards are O(1); multi-level awards use integer binary search in
O(log maximum_level), with no loop proportional to the number of levels gained.
Experience and its curve stay together so changing a curve cannot silently corrupt
the level. `reset` starts that curve again; construct a new value to use a new curve.
At the cap, extra XP is discarded, `required()` is `None`, and `fraction()` is one.
Upgrade selection, rewards, persistence and maximum level policy belong to the host.

## Wave Timing

Enable `waves`. Construct `WaveSchedule::new(active_seconds, break_seconds, count)`
and pass it to `WaveTimeline::new`. `Some(count)` creates a finite schedule;
`None` runs until the `u32` wave counter ceiling. The last wave ends after its
active phase, with no trailing break. Durations use `f64`; zero breaks are allowed.
Invalid durations, count zero and overflowing schedule durations are rejected.

Call `advance(delta_seconds)` only while playing. It returns whether the wave or
phase changed; inspect `snapshot()` for `wave`, `Active`/`Intermission`/`Complete`
and remaining seconds. It skips elapsed phases in O(1), does not emit catch-up
spawns, ignores invalid deltas and stays complete after the schedule ends.
`reset()` restores the first wave.

`WaveCadence::new(3, 3)?.contains(wave)` identifies waves 3, 6, 9, etc. It is a
predicate, not a once-only event source. The host records wave transitions and
consumption, chooses spawn composition, and decides when a completed schedule
means victory. There are no enemy, elite or boss types in the core.

## Weighted Drops

Enable `loot` (automatically enables `random`). `WeightedTable::new` compiles
`(value, u64_weight)` entries into cumulative weights. Zero weights are disabled;
empty/all-zero tables and overflowing totals are rejected. Sampling uses unbiased
integer tickets and binary search, without per-roll allocation. `select(ticket)`
also supports an external random source with tickets in `0..total_weight()`.

`DropTable::new(guaranteed, groups)` combines guaranteed values with independent
`WeightedTable<Option<T>>` groups. `None` explicitly means no item. Each group
rolls once, in declaration order, with replacement; equal results are not deduplicated.

```rust,ignore
let healing = WeightedTable::new([(Some("healing"), 1), (None, 17)])?;
let drops = DropTable::new(vec!["experience"], vec![healing]);
let mut output = Vec::new();
drops.roll_into(&mut rng, &mut output);
```

`roll_into` clears the previous results but retains the output buffer's capacity.
Guaranteed drops and single-outcome groups consume no random draws. Cache tables
and rebuild them only when their definitions change. Item quantities, spawn positions,
entity pooling, pick-up rules and rarity presentation belong to the host.

## Entity Pools

Use a host-defined inactive marker and a query for available entity IDs:

```rust,ignore
let mut available = inactive_query.iter();
for bundle in spawn_batch {
    spawn_pooled::<InactiveProjectile, _>(&mut commands, &mut available, bundle);
}
```

Share one iterator across the entire batch, including different weapons, because
Bevy commands are deferred. Separate spawning systems sharing a pool must be
chained so deferred changes apply between them. Supply a complete reset bundle.
The host owns active-entity limits; the helper does not enforce a spawn budget.

`release_pooled::<Marker, GameplayBundle>` removes the specified gameplay
components and inserts `Marker::default()`. It preserves all other components,
including rendering. The host hides inactive visuals and restores them on reuse.
`trim_pool` despawns excess inactive entities; schedule it after deferred releases
and pass only inactive IDs. Decide the retention limit and trimming cadence in
the host.

## Damage Pipeline

Choose a small `Copy + Send + Sync` source type (such as a game-specific enum),
register both `DamageRequest<Source>` and `DamageApplied<Source>` messages, and
schedule `apply_damage::<Source>` after hit detection. It clamps damage to current
health, ignores missing/dead targets and nonpositive/nonfinite amounts, and emits
only effective hits. `DamageApplied::fatal` marks the living-to-dead transition;
`amount` is actual health lost, not requested overkill damage.

Faction authorization, invulnerability, resistances and modifiers belong before
this system. Schedule statistics, death handling, drops and feedback after it.
The core does not despawn targets or decide which entities may damage each other.

## Configuration

With `config`, derive Serde `Deserialize` and Bevy `TypePath` on the host's
configuration type and implement `ConfigData::validate`. Prefer
`#[serde(deny_unknown_fields)]` to catch misspelled settings. Add Serde to the host's
dependencies if it uses the derive macro.

`parse_config::<T>(&bytes)` synchronously parses and validates one snapshot.
For Bevy's async asset loading, register `AssetPlugin` first, then
`RonConfigPlugin::<T>::default()`, and keep a typed handle from
`AssetServer::load::<RonConfig<T>>("config/gameplay.ron")`. Typed handles select
the appropriate loader, so multiple configuration types can share `.ron`.
Headless hosts need `AssetPlugin` in addition to `MinimalPlugins` for this path.

For the common one-path-per-type case, add
`RonConfigWatchPlugin::<T>::new("config/gameplay.ron")`. It installs the loader,
retains the handle and publishes cloned validated candidates as
`RonConfigChanged<T>` in `RonConfigWatchSet`; failures become
`RonConfigLoadFailed<T>` so logging remains host-owned. Schedule consumers after
the set. Use the lower-level plugin and asset events when one type needs several
simultaneous paths. Neither plugin mutates the host's active snapshot, selects a
fallback, or guarantees transactions across configuration files.

`hot-reload` enables Bevy's native watcher for platforms that support it. Set
`AssetPlugin::watch_for_changes_override` explicitly to select whether a build
watches files. Use `Some(false)` for non-watching builds. For a host-level opt-in:

```toml
[features]
default = []
hot-reload = ["survivors_core/hot-reload"]
```

Then set `watch_for_changes_override: Some(cfg!(feature = "hot-reload"))` and
start that host with `cargo run --features hot-reload`. Without `hot-reload`,
configuration can still be read at startup or explicitly reloaded by the host;
no file watcher is compiled through this crate.

## Build

From the workspace root:

```bash
cargo check -p survivors_core --all-targets --no-default-features
cargo check -p survivors_core --all-targets --no-default-features --features config
cargo check -p survivors_core --all-targets --all-features
cargo check -p survivors_core --example headless --features movement,spatial,weapons
cargo check -p survivors_core --example simulation --features progression,waves,loot
RUSTDOCFLAGS="-D warnings" cargo doc -p survivors_core --all-features --no-deps
```

The headless example requires `movement`, `spatial` and `weapons`; a minimal check
skips it. These commands compile without starting the example or executing tests.
CI also checks each feature independently of the rendered game's dependencies.

[examples/simulation.rs](examples/simulation.rs) composes progression, finite waves
and drops in a headless Bevy host. It is a wiring example, not a performance benchmark.
Run-time behavior and performance still require executing the regression suite and
profiling a representative host. This crate does not claim deterministic full-game
replays, arbitrary-body physics, host save migrations or a stable network protocol.

See [CHANGELOG.md](CHANGELOG.md), the independent `checks/core_host` workspace,
and `docs/RELEASE.md` in the repository for internal release checks.
