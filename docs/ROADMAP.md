# Foundation And Game Roadmap

Status: P0-P2 implementation delivered; runtime acceptance remains deferred.
Compilation is not runtime acceptance. Development assets are not final themed art.
Rust sources must stay below 500 lines. Optional capabilities remain compile-time features.

## P0

- [x] Fixed simulation clock, explicit stages, pause/restart boundaries (compile checked).
- [x] Active pickup budgets, expiry and XP-preserving coalescing (compile checked).
- [x] Swept collision using Parry, hit ordering and recycling (compile checked).
- [ ] Runtime regression, hot reload, multiple frame rates and performance baseline.

## P1

- [x] Attributes: cached base/additive/percentage modifiers, bounds and ordering; game integration.
- [x] Effects: duration, stacking, refresh, removal and periodic damage; burning/chill integration.
- [x] Combat: allegiance masks, physical/fire/pure damage, armor, critical hits and knockback.
- [x] Persistence: versioned schemas, atomic writes, backup, migration and read-failure protection.
- [x] Input: serialized actions, validated keyboard rebinding, gamepad movement and upgrade selection.
- [x] Reuse/release: independent host, feature/API checks, changelog, internal packaging workflow.
- [x] Run goal: finite waves, boss stage, explicit death-based victory and once-per-run settlement.
- [x] Feedback: damage numbers, critical/player-hit distinction, bounded sound, knockback and boss telegraph.

## P2

- [x] 2.5D content infrastructure: licensed textured GLB models, animation, rig budget, occlusion, map, obstacles and shared pathfinding.
- [x] Builds/meta: four configurable evolutions, elemental synergy, character unlocks and persistent health ranks.
- [x] Authoring: paused in-game numeric editor, typed CLI edits, nominal balance preview, validation and export.
- [x] Diagnostics/replay: bounded input/choice records, config/profile snapshots, build identity, checksums and divergence reporting; rolling metrics, CSV trends and three benchmark presets.

## Performance Follow-Up

Performance follow-up implementation and limits are documented in [PERFORMANCE.md](PERFORMANCE.md).

- [x] Performance P0: reusable scratch, bounded candidate selection and change-aware presentation.
- [x] Performance P1: reusable crowd solver, static obstacle BVH and budgeted 5 Hz model selection.
- [x] Performance P2: amortized recording checksums, CPU stage reports, optional render timings and configurable gates.

## Layered Reuse

- [x] Keep `crates/` and enforce app -> upper libraries -> core dependencies.
- [x] Extract projectile/orbital behavior and pickup budgets/messages to gameplay.
- [x] Extract model/view/feedback/audio/scroll adapters with host-provided policy.
- [x] Extract capture/export/gates and transactional content editing to tools.
- [x] Add independent layered host, per-feature compile/docs matrix and boundary checks.
- [x] Include extracted library sources/manifests in the app replay build fingerprint.

Scope and remaining app-owned behavior are described in [ARCHITECTURE.md](ARCHITECTURE.md).

## Foundation Follow-Up

- [x] P0: typed setting validation, composition/system sets and terminal model-load diagnostics.
- [x] P1: targeting/attack contracts, configurable feedback/audio and budgeted/prewarmed pools.
- [x] P2: optional interpolation/XY sprites, structured baseline comparison and three starter entries.

Implementation boundaries and deferred acceptance are tracked in [FOUNDATION.md](FOUNDATION.md).

## Remaining Acceptance

The configurable gameplay framework follow-up is tracked separately in
[FRAMEWORK.md](FRAMEWORK.md): optional content/metagame/builds/loadouts/session,
UI request boundaries, profile migration and an independent no-render host.
The character, skill and camp expansion plan (design only) is
[PROGRESSION.md](PROGRESSION.md).

- [ ] Execute the written unit/regression tests, including startup/pause and Boss absence checks.
- [ ] Play through defeat, victory, restart, progression, save recovery and gamepad workflows.
- [ ] Verify hot reload, editor exports, recordings and reproduction at several frame rates.
- [ ] Inspect model framing, texture/animation loading, occlusion, small-window UI and audio on target platforms.
- [ ] Run low/medium/high release benchmarks, retain baseline reports and set regression thresholds.
- [ ] Replace development characters with final zombie-themed art and approve gameplay balance.

Internal package support is implemented. Public registry distribution additionally
requires the owner to select a code license and release/signing policy.

## Acceptance Policy

The previous user instruction deferred tests and game execution. Clarification has
been requested for runtime acceptance. Until that is explicitly resolved, do not
mark runtime validation or performance measurements complete.

No networking, dynamic Rust loading or runtime capability manager is in scope.
