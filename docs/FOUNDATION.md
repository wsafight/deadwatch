# Foundation Follow-Up

Scope: strengthen the existing four-layer foundation without adding runtime
capability management or moving game-specific progression/Boss policy into core.
All implementation below is subject to deferred runtime acceptance.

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
- [x] All 18 isolated upper-layer feature combinations and API docs compile.
- [x] Headless/flat/angled starters, existing independent hosts and minimal core compile.
- [x] Final default workspace build, all-feature Clippy, docs, formatting and
  dependency/source-boundary checks pass; largest Rust source is 471 lines.
- [ ] Execute regression tests, exercise starter/game pause/restart/asset failures,
  and inspect rendering/audio on target platforms.
- [ ] Record comparable release baselines and approve actual performance gains.

The final two items require lifting the existing instruction to defer execution.
CPU/GPU bottlenecks, model hierarchy pooling and more aggressive crowd optimization
remain measurement-driven follow-ups, not claimed results of this work.
