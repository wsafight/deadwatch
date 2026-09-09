# Changelog

## Unreleased (0.1)

- Add deterministic swept-circle hit collection with an optional blocker cutoff.
- Add `flow-navigation`, composing static obstacle indexing, flow fields,
  fallback waypoints, boundary projection and constrained motion.
- Add `ReplayCursor` for frame/choice progression, checkpoint actions and
  completion checks while keeping snapshots and state changes host-owned.
- Add `RonConfigWatchPlugin<T>` with typed valid-candidate and load-failure
  messages for the common one-file-per-type asset workflow.

- Add `ConfigStore<T>` for clone/validate/stage/commit configuration snapshots.
  Invalid candidates leave the live snapshot unchanged; hosts still own disk I/O
  and extra bundle/profile checks.

- Preserve corrupt-backup read errors when the primary save is missing; hosts must
  not treat that case as a new account and silently overwrite its recovery data.

- Add shared typed numeric validation and explicit teleport/history reset.
- Add `PoolBatch`, independent active/allocation limits, prewarm and pool statistics.

- Explicit fixed simulation stages and previous-position snapshots.
- Parry continuous circle/obstacle queries and bounded sliding.
- Shared navigation flow fields backed by `pathfinding`.
- Bounded cached attributes with stable modifier source IDs.
- Timed/stacked effects and batched periodic pulses.
- Allegiance, armor/resistance and critical-damage calculation.
- Versioned atomic save envelopes, migration, backups and newer-version protection.
- Serializable keyboard/gamepad action maps and collision-safe rebinding.
- Bounded replay tapes, checkpoint validation and BLAKE3 content hashes.
- Bounded rolling measurements and on-demand percentiles.
- Reusable deterministic crowd snapshots, dense corrections and pair-work counters (`spatial`).
- Immutable Parry BVH obstacle queries with insertion-order slide recovery (`collision`).
- Buffered streaming checksums, reusable percentile scratch and absolute/relative latency gates.
- Independent host fixture, feature-isolated CI and expanded prelude.

These APIs do not own game rules, UI, rendering, state transitions or runtime
capability activation. Full simulation determinism and save migrations require
host-level acceptance, beyond compiling this crate.
