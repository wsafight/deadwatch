# survivors_gameplay

Reusable survivors-style ECS behavior above `survivors_core`. No rendering or
application dependency. Default features are empty; shared component/message
contracts are always available. This library currently assumes a single `Player`.

| Feature | API | Enables |
| --- | --- | --- |
| `weapons` | Projectile definitions/volleys, release/lifetime systems, orbital movement/cooldowns | Core `pool`, Serde |
| `pickups` | Pickup settings/plugin, budgets, XP consolidation, collection/release systems | Core `pool` |
| `targeting` | `TargetQuery`, `TargetCandidate`, `select_target` | Core `combat` |
| `attacks` | `AttackSource`, `TargetFilter`, `HitPolicy`, `HitLedger` | Core `combat` |
| `content` | `ContentId`, `ModifierDefinition` | Serde |
| `metagame` | Catalog/progress, conditions, purchase/select requests, settlement, `StoredProfile`, `ProfileSlots` | `content`, core `persistence` |
| `quests` | Validated milestone catalog, completion state and one-time reward receipts | `metagame` |
| `abilities` | Regeneration, lifesteal, armor parameters, timed area pulse messages | Core `combat` |
| `builds` | `BuildCatalog`, cached `BuildState`, revisioned `UpgradeOffer`, choice messages | `content`, core `stats`, `random` |
| `loadouts` | Weapon catalog validation/live merge, `Arsenal`, evolution computation | `content`, `weapons`, core `weapons` |
| `session` | `RunState`, menu/start/pause/resume/restart/return commands, `SessionPlugin` | Bevy state support |

## Abilities And Quests

Shared feedback contracts remain rendering-independent: `HitFeedback` carries
effective damage and a logical position, `WeaponFired` carries an accepted volley's
origin/direction, and `ActorDefeated` snapshots a defeated actor's position before
recycling (importance 0/1/2 for normal/elite/boss). Hosts register the message
channels and emit once at the corresponding simulation boundary; presentation
consumers choose their own visuals/audio. Clear pending feedback on a new run.

`AbilityPlugin` registers messages, not a simulation schedule. Give actors
`AbilityStats`, `AbilityClock`, `Health` and `WorldPosition`; schedule `tick_abilities`
in a playing-only fixed stage. Hosts resolve `AbilityPulse` through their own
hostility/collision/damage pipeline, copy armor into defense and call `steal` with
effective weapon damage. Healing never revives dead actors. Pulse intervals have a
0.1-second minimum and do not produce unbounded catch-up bursts.

`QuestCatalog` defines at most 256 one-time milestones using metagame conditions.
Completion derives from durable counters/ranks, not render frames. Persist
`QuestProgress` beside `MetaProgress` and call `claim` inside one `StoredProfile`
transaction. Wallet reward and receipt commit together; incomplete, duplicate and
overflowing claims fail without changing either. Keep quest IDs stable across
content updates. Removed quest receipts remain preserved. The app counts completed
runs and kills only at settlement; these are not daily/resettable quests.

`StoredProfile::save`, `saves` and `path` support an explicit save command and
host-owned status UI. Disk writes continue to use atomic replacement and backups.

`ProfileSlots<T>::new` takes explicit, distinct primary/backup paths chosen by the
host. `inspect` reads empty/ready/recovered/blocked previews without creating files;
`open` reloads a slot from disk into a `StoredProfile`. Invalid or future saves stay
read-only. Keep the original profile path as the first slot to preserve existing
accounts. The host owns active selection, catalog validation and UI summaries;
only switch at the menu boundary. This remains single-writer local storage, not
cloud sync or battle snapshots.

`RunState` still defaults to `Playing` for existing hosts. Frontend hosts opt in
with `app.insert_state(RunState::Menu)` and submit `SessionCommand::Start` after
validating the selected profile. `ReturnToMenu` is accepted only while paused or
terminal, removes `RunEntity` entities including nested descendants, and does not
settle rewards. Hosts confirm abandonment and clear their run-local resources.

## Weapons

`spawn_volley` takes a `ProjectileVolley`, one mutable exact-size inactive iterator and
one remaining active/spawn budget. Reuse both across all volleys in a simulation
step: Bevy commands are deferred. A rejected volley consumes neither budget nor
pool entries. Successful volleys may reuse entities or spawn new ones.

`spawn_volley_budgeted` accepts core's `PoolBatch` for independent active/allocation
limits and statistics. A whole volley must fit both limits before any entity is
changed. The app permits at most 64 new projectile entities per fixed step and
prewarms up to 16 inactive entities toward a 64-entity reserve; those are host
policies, not library-wide constants. `ProjectilePoolStats` holds host-visible totals.

The host validates content definitions, chooses targets, computes effective stats,
and triggers its weapon cooldown only after successful spawning. The library
rejects zero count, insufficient budget and nonfinite/nonpositive basic shot data.
Range/targeting rules and practical count/angle limits remain host policy.
`weapon: usize` refers to the host's stable per-run catalog index, not a library ID.

Schedule `tick_lifetimes` in Prepare, `move_orbiting_weapons` and
`tick_orbital_hit_cooldowns` in Move. The host supplies movement integration and
collision/damage resolution, creates orbitals, assigns unique `SimId`s and decides
when to call `release_projectile`. Release clears simulation state, preserving
unlisted presentation components for reuse.
With `attacks` enabled, standard source/filter/ledger components are removed too.
Other custom extension components still require host reset/release logic.

## Pickups

Register `PickupPlugin` to initialize `PickupSettings`, `OverflowExperience` and
the `ExperienceCollected`/`HealingCollected` message channels. It schedules no
systems. Register core/time plugins separately and gate simulation by host state.

Alternatively add `PickupSystemsPlugin`, which installs the resource plugin and
default systems. Do not register the same systems again manually. `PickupSet`
exposes Budget (Prepare), Attract (Move), then Consolidate, Healing, Experience,
Consume (Resolve). Synchronize settings before Budget, resolve damage/drops before
Consolidate and read XP messages in Consume. State gates belong on core stages.

Recommended ordering within core's `SimulationStage` sets:

1. Prepare: synchronize validated settings, then `enforce_pickup_budgets`.
2. Move: `attract_experience`, followed by the host's other movement work.
3. Resolve: damage/deaths/drops, `consolidate_experience`, collection, message
   consumers, then game-over and cleanup policy. Chain related systems to flush commands.

Active pickups need their pickup component, `WorldPosition` and `PickupAge`; use
`RunEntity` for host restart cleanup. Pools use the exported inactive markers.
Expired/excess gems accumulate overflow XP; consolidation transfers it to a stable
`SimId` target or creates a gem at the player when none remain. If no gem fits and
no player exists, overflow is retained. Arithmetic saturates at `u64` limits.
Consolidation may create one recovery gem even with a zero ordinary gem budget.

Collection requires one living player with logical position and `Health`. XP emits
the gem's value; the host owns level curves, choices and state changes. Healing
emits actual applied HP, never revives a dead player and does not consume pickups
when already at full health. Supply positive finite pickup amounts, finite
nonnegative radii/speed and positive lifetime through the host's content validator.
`PickupSettings::validate` additionally requires the magnet radius to cover the
collection radius. Invalid settings suspend budget/attraction/collection work;
invalid healing amounts do not consume a pickup or emit a zero-heal message.

On a new run, clear pickup/feedback messages, `OverflowExperience` and `RunIds`,
then clean up active `RunEntity` entities. Do not reset on pause/resume.

## Targeting And Attacks

`select_target` consumes candidate records from the host's spatial index. It
rejects invalid/dead/out-of-range targets, optionally requires hostile allegiance,
then applies a caller-supplied visibility predicate. Nearest/lowest-health ordering
uses stable IDs for ties. It owns no index, obstacle map or enemy type. The game
retains its existing policy: walls block shots but do not block acquisition.

`TargetFilter` defaults to excluding the owner and non-hostile targets. `HitLedger`
is per attack: `max_hits` counts all accepted impacts, including repeats, while
`max_tracked_targets` bounds memory. `repeat_interval: None` means once per target;
otherwise records expire on later hit attempts. Use nonnegative, monotonic
simulation seconds, not render/wall-clock time. Full history refuses new hits
rather than evicting still-protected targets. Call `reset` or replace the component
when reusing an attack; neither this ledger nor the source/filter performs collision
or emits damage automatically. See [the starter](../../checks/starter_host/README.md).

## Integration

See [checks/layer_host](../../checks/layer_host/src/main.rs) for independently
compiled API composition and [the architecture](../../docs/ARCHITECTURE.md) for
the one-way dependency contract. The low-level plugins still do not own enemy
types, catalog instances, drop tables, choices or states. Higher-level mechanisms
are opt-in: `BuildsPlugin` and `MetagamePlugin` register resources/messages;
`SessionPlugin` additionally installs the provided run-state controller.

## Configurable Framework

Use [checks/framework_host](../../checks/framework_host/README.md) for an independent
no-render integration with its own content. Detailed boundaries and acceptance
status are in [FRAMEWORK.md](../../docs/FRAMEWORK.md).

- IDs are case-sensitive validated ASCII strings, not vector positions or filenames.
- Validate catalog and cross-catalog references before installation. The host owns
  RON/JSON paths, content schema versions, labels, costs and concrete effects.
- `MetaProgress::apply` validates a purchase/selection and mutates only after all
  checks succeed. `upgrades` returns read projections for UI; `snapshot` copies
  selected/permanent modifiers for the next run.
- `MetaView` caches indexed loadout/upgrade/counter projections. Refresh it only
  when profile/catalog changes, so an open settings view does not reevaluate the
  prerequisite graph or clone the entire catalog every frame.
- Wrap persisted data in `StoredProfile<T>`, providing `SaveSchema`, a valid fallback
  and `SaveStore`. `transact` clones, validates, saves and only then commits memory.
  Failed storage freezes writes until reload; `memory` is an explicit alternative.
- Persist `reserve_run` before rewarded play, then persist `settle` in the same
  transaction as its receipt watermark. One account has one active rewarded run.
  Older reservations expire. Replay/benchmark hosts must skip reservation/settlement.
- `BuildState` owns a run-local catalog snapshot and cached attributes. Effects
  stack through core attributes; no catalog scans or modifier rebuilds occur when
  reading values. Upgrade availability and mutations are cold-path operations.
- `UpgradeOffer` keeps unique bounded candidates and monotonic revisions across
  rerolls/restarts. Requests carry the revision and stable choice ID. Hosts validate
  `accepts`, execute once, then clear/reroll the offer; never reset its revision.
- `SessionPlugin` needs `StatesPlugin` (included in Bevy default plugins). Send
  inputs in `SessionSet::Input`; control executes afterward in PreUpdate. It accepts
  at most one transition per frame and only removes `RunEntity` on valid terminal
  restarts. Hosts still spawn/reset their simulation and gate core stages.

Storage assumes a single writer. There is no cross-process lock, cloud sync,
mid-run continuation or tamper resistance. Restoring an older backup also restores
its older progress/receipt watermark. New behavior types still require Rust code.

```sh
cargo check -p survivors_gameplay --all-targets --no-default-features --features weapons,pickups
```

Regression cases are present and compile checked; execution remains deferred.
