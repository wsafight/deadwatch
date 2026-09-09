# survivors_gameplay

Reusable survivors-style ECS behavior above `survivors_core`. No rendering or
application dependency. Default features are empty; shared component/message
contracts are always available. Pickup helpers assume a single `Player`; skill
casting supports multiple actors ordered by stable simulation ID.

| Feature | API | Enables |
| --- | --- | --- |
| `weapons` | Projectile definitions/volleys, release/lifetime systems, orbital movement/cooldowns | Core `pool`, Serde |
| `pickups` | Pickup settings/plugin, budgets, XP consolidation, collection/release systems | Core `pool` |
| `targeting` | `TargetQuery`, `TargetCandidate`, `select_target` | Core `combat` |
| `attacks` | `AttackSource`, `TargetFilter`, `HitPolicy`, `HitLedger` | Core `combat` |
| `combat` | Generic combatants, barriers, authorized hit resolution and attribution | Core `combat`, `effects` |
| `content` | `ContentId`, `ModifierDefinition`, `ContentMigration` | Serde |
| `metagame` | Catalog/progress, conditions, purchase/select requests, settlement, `StoredProfile`, `ProfileSlots` | `content`, core `persistence` |
| `quests` | Validated milestone catalog, multi-stage claims, loadout unlocks and receipts | `metagame` |
| `abilities` | Regeneration, lifesteal, armor parameters, timed area pulse messages | Core `combat` |
| `skills` | Validated levels, composable targeting/payloads, persistent cooldowns, optional scheduler | `content`, `targeting`, `combat` |
| `builds` | `BuildCatalog`, cached `BuildState`, revisioned `UpgradeOffer`, choice messages | `content`, core `stats`, `random` |
| `loadouts` | Weapon catalog validation/live merge, `Arsenal`, evolution computation | `content`, `weapons`, core `weapons` |
| `session` | `RunState`, menu/start/pause/resume/restart/return commands, `SessionPlugin` | Bevy state/log support |
| `director` | `SpawnDirector`, `SpawnPacing`, wave/elite event state | Core `waves` |

## Abilities And Quests

`skills` is an independent optional module. `SkillCatalog` defines up to 16 skills
with 1-10 levels each; each skill retains one visual preset across levels. Effects
include chain lightning (range, jumps and damage falloff), a frost area, targeted
meteor area and a periodic barrier. IDs are host-owned and do not require the
current game's upgrades. `SkillBook::synchronize` takes a rank lookup and cooldown
multiplier; call it only when the build changes. It preserves remaining cooldowns
when ranks change, clamps them to the new interval and removes unlearned skills.
Invalid synchronization leaves the old book unchanged.

`SkillEffect::Composed` combines `SkillTargeting`, `SkillPayload` and a visual
`SkillKind`. The original Lightning/Frost/Meteor forms remain supported and map to
the same targeting/payload executor, preserving their parameters, caps, status
intents and successive chain-damage rounding. Barrier remains a separate self
refill; it is not an offensive composition or a damage visual preset.

Targeting supports `Single`, caster-centered `Area`, nearest-enemy-centered
`TargetArea`, and nearest-neighbor `Chain`. Area caps are configurable from 1 to
64; chain caps from 1 to 8. Radius/range measure target centers and include their
boundary. `SkillPayload` independently specifies Physical/Fire/Pure damage and an
optional Burning/Chilled status with duration. Defaults are physical damage, no
status, zero duration. Damage must be positive; status requires a positive duration
up to 10 seconds, while no status requires zero duration. Chain falloff changes
damage, not status duration. `SkillDamage` converts into core `DamageKind`.

```ron
Composed(
    targeting: Chain(range: 200.0, jump_range: 50.0, targets: 3, falloff: 0.75),
    payload: (damage: 20.0, damage_kind: Fire, status: Some(Chilled), duration: 2.0),
    visual: Lightning,
)
```

`SkillHit.kind` and `SkillEffect::kind()` identify appearance only. Resolve hits
using `damage_kind`, `status`, `duration` and effective `damage`; never infer fire
or slowing from the visual. `is_offensive()` distinguishes attacks from barriers.
Hosts retain critical chance, status strength/stacking, invulnerability and damage
resolution policy. The current built-in presentation presets can be reused; hosts
choose a style suitable for their targeting shape.

`select_skill_targets` is available without damage or presentation. It writes
unique, stably ordered `SkillTarget`s into fixed-capacity `SkillTargets`, including
chain links and damage multipliers. Invalid input clears previous output. Areas
use bounded sorted insertion, not one whole-candidate scan per selected target.
`cast` uses stack selection scratch; `cast_with_targets` lets hot loops reuse it.
The scheduled plugin reuses that buffer plus hit/feedback vectors. No target
selection heap allocation, recursive casts or per-target status allocation is
introduced. Instant patterns hit each entity once; persistent hazards/projectiles
still use separate host scheduling and `HitLedger` policies.

This is a bounded set of instant hostile attack mechanisms, not a script engine.
Healing, summons, persistent fields, arbitrary status catalogs and hit-triggered
recasting are not implemented by this composition. See the independent
[skills.ron](../../checks/framework_host/skills.ron) for runnable examples with
host-owned IDs and different damage/status/visual combinations.

The host advances each `SkillSlot` in a playing-only fixed stage, queries candidates
from its spatial index using `SkillEffect::reach`, and calls `skills::cast` with
reusable hit/feedback vectors. It filters self, dead, invalid and nonhostile targets,
uses stable IDs for distance ties, and visits each chain target once. Lightning is
capped at 8 targets; areas select at most 64 nearest targets. Area radius measures
target centers. Candidates must have unique entity IDs and consistent snapshots.
Target acquisition ignores walls; a host requiring visibility should filter its
candidates before casting. Damage, duration and coordinates use host simulation
units. The library returns hits/status intent and never changes actor health.

After a successful cast, `slot.trigger(true)` starts its cooldown. A missed cast
uses `trigger(false)` for a 100 ms target retry without catch-up bursts. For the
barrier kind, the host configures `Barrier` from `book.barrier_capacity()`, calls
`refill()` at the slot interval and triggers the slot even when the barrier is full.
It absorbs post-defense damage through `absorb`, passing only the remainder to
health; refills do not stack. Hosts must reject casts and damage for dead actors.
Keep books/barriers on run-owned entities, clear `SkillFeedback` on run changes,
and include ranks, cooldowns and shield state in replay snapshots.

Alternatively install `SkillPlugin::<HostIndex>::default()`, implementing
`SkillSpatialIndex` on the host's index resource. Insert that resource before
running FixedUpdate. Casters need `SkillBook`, `Health`, `WorldPosition`,
`Allegiance` and unique `SimId`; inserting a book also inserts a default barrier.
The plugin configures barrier capacity, handles cooldown/retry/refill and emits
`SkillCastHit` (including owner/allegiance/catalog index) and `SkillFeedback`. It does not apply
damage. Candidate entities need position, health, allegiance and a stable ID.
Only ready offensive slots query the spatial provider; all scratch vectors are
reused. Long steps cause at most one cast per slot, not catch-up bursts.

`SkillSlot.catalog_index` and `SkillCastHit.skill` refer to the synchronized
catalog, not the compact learned-slot position. Resolve them through the caster's
per-run catalog when attributing hits; different skills can share one visual.
Keep that catalog stable while hits are pending and clear messages before replacing
it at a run boundary. Do not use visual presets for deterministic damage ordering.

Register core's stage ordering and gate `SkillSet::Cast` or the enclosing Attack
stage with the host's playing condition. Prepare books in Prepare, rebuild the
index in Index, and consume hits after Cast or in Resolve. Do not also schedule
`tick_skills` manually when using the plugin. Dead actors do not tick or cast.
On new runs clear both message channels and replace/remove run-owned books and
barriers; pause preserves them. See the independent framework host for composition.

## Combat Resolution

`combat::resolve_hit` takes `HitTarget`, `HitSource`, `CombatImpact` and a
host-supplied random sample. It validates before mutation, rejects self/friendly
and dead-target hits, resolves defense/critical damage, consumes the barrier,
damages health, then applies an optional validated status and bounded impulse.
Fully absorbed hits do not apply a status/impulse. Fatal health damage is reported
only on the living-to-dead edge; overkill is clamped to actual HP lost.

`HitResolution` retains owner and host source tag, effective health damage,
absorbed damage, critical and fatal flags. Shield-only results remain observable;
only forward `amount > 0` to health-damage consumers such as lifesteal/statistics.
Keep attribution on delayed requests even if their owner has despawned. The host
still owns invulnerability, request ordering, RNG consumption, elemental synergy,
status periodic damage/movement rules and event emission. The resolver is a pure
call over supplied state, not another automatically scheduled damage consumer.
`skills::Barrier` re-exports `combat::Barrier` for source compatibility.

`UpgradeOffer::roll_with_guaranteed` optionally reserves one valid candidate in
the first slot while sampling the others uniquely. An unavailable guaranteed
choice rejects the update without changing the existing offer or RNG. Hosts can
use this for early skill discovery without changing all subsequent upgrade rolls.

Shared feedback contracts remain rendering-independent: `HitFeedback` carries
effective damage and a logical position, `WeaponFired` carries an accepted volley's
origin/direction, and `ActorDefeated` snapshots a defeated actor's position before
recycling (importance 0/1/2 for normal/elite/boss). Hosts register the message
channels and emit once at the corresponding simulation boundary; presentation
consumers choose their own visuals/audio. Clear pending feedback on a new run.

`RunIds::allocate` returns monotonically increasing `SimId`s with checked overflow;
call `reset` only at a run boundary. `tick_invulnerability` decreases the shared
`Invulnerability` component on Bevy's fixed clock and ignores invalid deltas.

`AbilityPlugin` registers messages, not a simulation schedule. Give actors
`AbilityStats`, `AbilityClock`, `Health` and `WorldPosition`; schedule `tick_abilities`
in a playing-only fixed stage. Hosts resolve `AbilityPulse` through their own
hostility/collision/damage pipeline, copy armor into defense and call `steal` with
effective weapon damage. Healing never revives dead actors. Pulse intervals have a
0.1-second minimum and do not produce unbounded catch-up bursts.

`QuestCatalog` defines at most 256 milestones using metagame conditions, with at
most eight stages each. A missing `stages` list keeps the original single
`requirement`/`credits` form. Completion derives from durable counters/ranks, not
render frames. Persist `QuestProgress` beside `MetaProgress` and call `claim`
inside one `StoredProfile` transaction. Each claim pays one stage: credits and
optional loadout grants land with the receipt; incomplete, duplicate and
overflowing claims fail without changing either. `MetaProgress::grant` unlocks a
loadout even when its counter requirement is unmet. Keep quest IDs stable across
content updates. Removed quest receipts remain preserved. `ContentMigration`
applies explicit one-hop aliases to owned IDs; collisions fail instead of merging.
The app counts completed runs and kills only at settlement; these are not
daily/resettable quests.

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
Hit detection can emit `WeaponImpact`, carrying the target, amount, weapon index and
orbital flag without selecting a damage/status policy. The host translates impacts
into its own authorized damage request after applying any weapon-specific rules.

Schedule `tick_lifetimes` in Prepare, `move_orbiting_weapons` and
`tick_orbital_hit_cooldowns` in Move. The host supplies movement integration and
collision/damage resolution, creates orbitals, assigns unique `SimId`s and decides
when to call `release_projectile`. Release clears simulation state, preserving
unlisted presentation components for reuse.
With `attacks` enabled, standard source/filter/ledger components are removed too.
Other custom extension components still require host reset/release logic.

## Spawn And Wave Directors

Enable `director` for bounded spawn pacing and once-consumable elite-wave state.
`SpawnPacing` validates the active limit, initial delay, decaying interval and
batch growth. `SpawnDirector::poll` returns only the number of slots admitted for
the current step; the host chooses enemy kinds, positions, pools and randomness.
Disabled spawning preserves a minimum cooldown instead of accumulating bursts.

`WaveDirector` wraps core's `WaveTimeline` and `WaveCadence`, exposing the current
snapshot, active-phase spawn gate and one pending elite signal per qualifying wave.
The host supplies validated schedules, advances it only while playing, and decides
whether a completed timeline triggers victory or another game-specific objective.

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

Workspace regressions and the independent framework host are executable checks.
Performance acceptance remains separate from functional tests.
