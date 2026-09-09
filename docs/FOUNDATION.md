# Foundation Follow-Up

Scope: strengthen the existing four-layer foundation without adding runtime
capability management or moving game-specific progression/Boss policy into core.
Functional checks and hardware performance acceptance are tracked separately.

## P0: Reliable Integration

- [x] Shared typed `ValidationError` and finite-range validation.
- [x] Pickup, model, sound, feedback, camera and interpolation setting validation.
- [x] Safe rejection of invalid pickup settings/amounts; dead players cannot revive.
- [x] `PickupSet`, optional `PickupSystemsPlugin`, `PresentationSet`, `ViewPlugin`
  and `ModelPlugin`; host-owned state gates remain explicit.
- [x] Model loading/ready/failed reports and transition messages, terminal failure
  caching, proxy fallback and one-time app warnings.
- [x] Integrate the new scheduling boundaries into the game.

## P1: Reusable Behavior

- [x] Feature-gated nearest/lowest-health selection with range/allegiance filtering,
  host visibility checks and stable tie breaking; integrate game auto-targeting.
- [x] Feature-gated `AttackSource`, `TargetFilter`, bounded `HitLedger` and hit policy
  for piercing/repeat intervals; demonstrate composition in the independent starter.
- [x] `FeedbackSettings` with host font/colors/lifetime/budgets and `SoundBank` with
  optional host audio resources, retaining synthesized defaults.
- [x] `PoolBatch`, per-step active/allocation budgets, `PoolStats` and bounded prewarm.
  The app tracks its projectile pool and prewarms at most 16 entities per fixed step.
- [x] Preserve atomic volleys and reset standard attack components on projectile release.

## P2: Presentation And Delivery

- [x] Optional fixed-step position interpolation for 2.5D visuals, camera following
  rendered player position and a simulation-only teleport helper.
- [x] Optional XY sprite adapter and headless/flat/angled independent starter entries.
- [x] Versioned structured capture sidecars, host environment metadata, pool/rig
  counters and CLI comparison of qualified rolling-window P95/P99 maxima.
- [x] Reject missing/mismatched environments, insufficient samples/load, invalid
  captures and excessive regression; retain existing absolute performance gates.
- [x] Add independent capability/docs and starter compilation checks to CI.

## Verification

- [x] Workspace all-target/all-feature compilation and Clippy during implementation.
- [x] Headless starter compilation.
- [x] Isolated upper-layer feature combinations and API documentation compile.
- [x] Headless/flat/angled starters, existing independent hosts and minimal core compile.
- [x] Final default workspace build, all-feature Clippy, docs, formatting and
  dependency/source-boundary checks pass; CI enforces Rust sources below 500 lines.
- [x] Execute workspace regressions, including game pause/restart and skill/shield lifecycle.
- [ ] Complete cross-platform rendering/audio and asset-failure acceptance.
- [ ] Record comparable release baselines and approve actual performance gains.

CPU/GPU bottlenecks, model hierarchy pooling and more aggressive crowd optimization
remain measurement-driven follow-ups, not claimed results of this work.

## Current Reuse Sequence

- [x] P0: Generic authorized damage, barrier/status ordering and attributed results.
- [x] P0: Opt-in skill scheduling over a host-supplied spatial index and state gates.
- [x] P0: Reproducible workload descriptors, fixed physical benchmark resolution,
  maximum-skill presets, particle counters and observed-activity performance gates.
- [ ] P0 acceptance: Matched Release captures at 300/600/1000 enemies, repeated
  normal/maximum-skill runs and approved hardware-specific limits.
- [x] P1: Composable instant hostile attacks: Single/Area/TargetArea/Chain targeting,
  independent damage/status payloads and visual presets, bounded reusable selection.
- [x] P1: Reusable configuration transactions and explicit content-ID migration.
- [x] P1: Effect priority/quality policy that drops low-priority bursts and scales
  counts. Not a measured frame-time improvement.
- [x] P2: Multi-stage quests and generalized rewards/content unlocks.
- [x] Independent host exercises skill casting and the combat resolver without Deadwatch.
- [x] P2: Extend independent host coverage as the remaining mechanisms land.
- [x] Extract swept-hit ordering, flow navigation, spawn/wave pacing, replay cursor
  state and typed configuration watching while retaining host policies.

### Current Verification

The current all-feature workspace suite completes 184 tests. All-feature Clippy,
formatting, documentation and source-size checks pass. The independent framework
host compiles and executes multi-stage quest claims, loadout grants, ID remapping
and spawn pacing.

A native Metal Debug `skills-low` run completed 90 simulated seconds with 84
capture rows, no capture error, actual 1280x720 physical resolution, four learned
skills, up to 300 sampled enemies and 768 active particles. The first smoke run
exposed Retina minimum-size clamping; the window constraint and resolution check
were corrected before repeating the run. This verifies integration and capture,
not Release performance, sustained maximum occupancy or a measured speedup.

The P1 skill pass keeps shipped configs and account saves unchanged. The app now
uses explicit damage/status intents and catalog-index ordering, so visual changes
cannot change damage type or reorder critical rolls. The independent host uses
its own RON compositions and status keys. Arbitrary status catalogs, persistent
hazards, healing and recursive on-hit triggers remain future capabilities, not
part of the instant attack composition delivered here.

Configuration transactions live in core `ConfigStore`. Deadwatch stages pending
files through it and commits the three-file bundle only after extra catalog and
optional ID-migration checks. `ContentMigration` is one-hop and fails on
collisions. Existing single-stage quests remain readable; `campaign` is an added
two-stage quest. Presentation quality defaults to High. Map, enemy roster, Boss
policy and elemental synergy still live in the app. Their host-neutral collision
ordering, routing, pacing and cursor mechanics now live in core/gameplay;
map/content/damage/snapshot policy stays local.
