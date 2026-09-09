# Configurable Gameplay Framework

Scope: strengthen the existing four libraries and supply configurable playable
content in the host. The current follow-up adds abilities, milestone quests,
permanent training and shape-preserving model fallback. No runtime capability
manager, networking or script engine is introduced.

## Delivery

- [x] Library request/result/query contracts; UI no longer mutates growth balances.
- [x] Stable content IDs, validated definitions, host-owned configuration instances.
- [x] Optional metagame: purchases, prerequisites, unlocks, rewards, durable run IDs,
  save transactions, migration and immutable run modifiers.
- [x] Optional builds/loadouts/session: configurable upgrades, candidate selection,
  weapon catalog/slots/evolution mechanics and
  composable state/request handling; current game integration.
- [x] Independent no-render host, isolated feature compilation, documentation and CI configuration.

## Boundaries

Core owns primitives. Gameplay owns optional mechanisms and lifecycle contracts.
Presentation owns visual adapters. Tools owns authoring and diagnostics. The app
supplies configuration/assets, UI and host adapters. Features remain opt-in.

New behaviors require Rust systems; configuration composes existing mechanisms.
The original compile-only milestone has now been followed by workspace regression tests.

## Capability Contracts

| Feature | Ownership |
| --- | --- |
| content | Stable IDs and serializable modifier definitions |
| metagame | Counter/rank All/Any prerequisites, loadouts, permanent upgrades, purchases, rewards, profile transactions |
| builds | Run-local attribute catalog, cached modifiers/ranks, bounded revisioned upgrade offers |
| loadouts | Weapon definitions, initial slots, live-compatible merge, evolution prerequisites/effective stats |
| session | Optional run-state ownership and guarded control requests |
| abilities | Regeneration, lifesteal, defense parameters and timed pulse messages |
| quests | Configurable milestone requirements, completion/claim state, durable reward receipts |
| director | Bounded spawn timing/batches and wave/elite transition state |

All features default off. Metagame currently models one configurable currency,
linear upgrade costs and outcome-plus-metric rewards, matching the existing app.
It does not claim arbitrary economy rules, refunds, multiplayer, cloud saves or
runtime code loading. Attribute/effect IDs can be expanded without choosing a
specific character roster or progression tree now.

## UI And Persistence

1. UI reads profile/build/offer state and submits MetaRequest, ChooseUpgrade or
   SessionRequest. It does not directly mutate balances, builds or run state.
2. Host adapters gate commands by run state and apply them through library APIs.
   ChooseUpgrade includes an offer revision, rejecting stale input across rerolls.
3. StoredProfile transactions clone and validate the candidate, persist it, then
   replace memory. Disk failures freeze writes; gameplay can continue without rewards.
4. A rewarded run reserves and persists a monotonic ID before starting. Settlement
   writes wallet/counters and its receipt watermark together, preventing repeated
   settlement against the current single-writer profile without growing a ledger.
5. The next run copies permanent/loadout modifiers into a run-local BuildState.
   Paused purchases do not retroactively change the current build.

One profile supports one active rewarded run; new reservations supersede unfinished
ones. Replay and benchmark orchestration skips both reservation and rewards.
Backup restoration rolls back the complete account, including its watermark; this
is crash recovery, not tamper-proof accounting. Mid-run resume is not implemented.

## Configuration And Migration

`apps/deadwatch/assets/config/framework.ron` defines the existing three loadouts,
six permanent upgrade tracks, reward conversion, ten passive upgrades and six
cross-run quests. Independent
fallback data remains under `src/game/defaults`. These are host content, not
hard-coded defaults inside gameplay. Schema versions currently accept version 1.

The app validates known attribute ranges, effect references and evolution prerequisites.
With hot-reload enabled, framework changes queue for the next run. Pending config
files are merged, cross-validated and committed together; incompatible profile/content
changes reject the candidate rather than silently clamping or deleting owned progress.
The content CLI and editor exports include all three files. The current editor UI
still exposes its existing numeric controls; arbitrary framework fields use the CLI.

Profile schema v4 migrates v1/v2/v3 currency, completed runs/wins, health rank, character,
bindings and sound, defaulting new quest receipts to empty. Purchases, quest claims
and preferences save immediately. The Camp / Profile panel also exposes manual save,
save errors and the local file path. Missing/unknown owned content is not silently removed. A missing primary
with a corrupt backup is a read failure, not a new account.

Weapon evolution prerequisites now use stable strings (`passive: "power"`) rather
than enum tokens (`passive: Power`). External older weapon files need that conversion;
the checked-in config/fallback pair is updated. Raw slot indices remain per-run-only
simulation internals, never the upgrade request or new profile identity.

New recordings use payload v2 and include framework/profile snapshots and stable
upgrade IDs. Old recordings are not migrated; playback still requires its original
build. Performance content fingerprints now include framework definitions, so old
captures with different fingerprints cannot be treated as identical workloads.

## Acceptance

- [x] Default workspace all-target compilation, all-feature/all-target Clippy with
  warnings denied, and all-feature workspace docs with warnings denied.
- [x] All listed upper-library feature combinations compile independently with API docs;
  minimal core, core/layer/framework hosts and headless/flat/angled starters compile.
- [x] Workspace regression suite: 184 tests passed, including old-save migration,
  reward replay protection, disk reload, ability clocks, static-model switching and camp tabs.
- [x] Formatting and dependency/UI boundaries; Rust source files remain below 500 lines.
- [x] Execute the independent host.
- [ ] Exercise upgrades, pause/profile changes, restart, save failures and replay.

The latest extraction adds ordered swept impacts, obstacle-aware flow navigation,
bounded spawn/wave directors, a shared replay cursor and typed configuration asset
notifications. App map/enemy/Boss logic, elemental synergy, damage policy, replay
snapshots and platform adapters remain host-owned; the host is thinner, but not yet
exclusively configuration and UI.
CI configuration was updated; no remote workflow was started by this work.
