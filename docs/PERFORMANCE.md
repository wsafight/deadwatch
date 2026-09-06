# Performance Follow-Up

The original compile-only work now has workspace regression coverage and native
Metal smoke checks. There is still no matched before/after performance acceptance
or speedup claim. Dense-crowd screenshots verify shape-preserving static fallback.
The benchmark config adapter now ignores asynchronous disk reloads so initial asset
events cannot silently replace workload presets.

## Library Ownership

The layered extraction in [ARCHITECTURE.md](ARCHITECTURE.md) preserves these
optimizations. Spatial algorithms, pool primitives and metric windows remain in
`survivors_core`; projectile/pickup mechanisms move to `survivors_gameplay`;
change-aware view sync and budgeted model selection move to
`survivors_presentation`. Sampling, limits and render reports now live in
`crates/survivors_tools/src/diagnostics`. The app diagnostics module provides
state/counters and workload policy; replay snapshot orchestration stays in the app.
Hosts configure capture via `CaptureControl` and supply their own build ID.
Splitting packages is an ownership improvement, not a measured runtime speedup.

Foundation follow-up adds projectile pool prewarming (up to 16 entities per fixed
step toward a 64-entity reserve) and a separate 64-new-projectile allocation limit.
All volleys still require sufficient active capacity; warmed entities do not count
as active shots. Counters report reuse, normal allocation, prewarm and refused
spawn requests, plus live rigs and prepared model kinds. Pool totals are reset
per capture and currently describe the app's projectile pool, not every pool.
These policies may trade startup allocation for retained memory and require measurement.

## P0: Repeated Work

- Enemy targeting index and damage ordering reuse scratch vectors. Damage target
  IDs are resolved once per message, not inside every sort comparison.
- Model selection reuses its candidate vector and rebalances current and waiting
  actors at 5 Hz, prioritizing player/Boss/elite detail and nearby enemies.
- Ready models remove their proxy once, including after pooled actor reactivation.
  Animation pause/resume is applied only on state transitions. Demotion restores
  shared baked static geometry with original materials once a model kind is cached.
  Geometric proxies remain only for loading/failure or uncached model kinds.
- Presentation sync uses changed logical components and only marks differing
  transforms changed. Gem bobbing is absolute, so skipped sync cannot cause drift.
- Percentile reporting shares caller-owned sorting scratch storage. CSV rows are
  not formatted or retained unless a report path was requested.

## P1: Spatial Work And Presentation Cadence

- `spatial` exports `SeparationSolver<T>`, `SeparationBody<T>`, settings and work
  counters. It retains snapshots, dense corrections and spatial buckets, avoiding
  per-neighbor ECS lookups and correction hash-map writes. Keys must be unique and
  stable. Input ordering is canonicalized; every unordered candidate pair is
  processed once. The game now uses current post-movement positions, including
  newly spawned enemies, instead of the previous tick's targeting index.
- `collision` exports `ObstacleIndex`, backed by Parry's static BVH. Movement,
  spawn recovery, line-of-sight, navigation-grid building and projectile wall hits
  all use the index. Geometry is immutable through the API. Replace the index to
  update a map. Sliding re-queries after trajectory changes; penetration recovery
  preserves insertion order and re-queries after each displacement.
- Model selection runs at most 5 Hz, with at most 8 new scene attachments per pass
  and 48 live rigs total. Existing 700/800-unit distance hysteresis remains. Inactive
  rigs are removed every presentation frame, without waiting for LOD selection.
- Enemy movement/contact remain 60 Hz. No neighbor truncation, low-frequency
  damage, or simulation decisions based on measured frame time were introduced.

Dense crowds can still approach quadratic neighbor counts. Rig scene hierarchies
are bounded but not pooled. Full sorts still occur for canonical simulation
ordering. These are future measurement candidates, not proven remaining bottlenecks.

## P2: Recording And Measurement

Recording retains one reusable final-tick snapshot, with no render components.
Actor sorting and hashing occur every 60 ticks, or once when saving a non-checkpoint
last tick. Playback locates checkpoints with binary search. The core checksum
streams the same JSON bytes through a 4 KiB stack buffer into BLAKE3. It does not
materialize a complete serialized byte vector. Recording still copies actor state
each tick to preserve the exact last-step state across upgrades, pause and exit.
Existing recordings require their original build, as before.

Frame and simulation observations skip the initial 5 seconds of playing time.
First frames after pause/upgrade transitions are skipped for frame sampling. A new
run resets windows and reports; resuming does not. Samples are bounded to 600 per
window, with at most 3600 CSV rows, one per second. Rows contain actual entity counts,
sample counts and latest-tick crowd candidate/overlap counts.

When `--perf-report` is set, CPU intervals bracket Prepare, Move, Index, Attack,
Resolve and Cleanup, including scheduling/deferred-command overhead between marks.
They are not individual-system self-time or GPU timings. P95 values for different
stages must not be added as if they describe one frame.

```sh
cargo run --release -- --benchmark high --perf-report /tmp/deadwatch-high.csv
```

Presets use seed 4242, deterministic automatic movement/upgrades, VSync disabled,
fixed 1280x720 physical pixels (scale override 1, resizing disabled), and stop after
90 simulated seconds. Low/medium/high mean 300/600/1000 enemy and
projectile budgets, not guaranteed simultaneous occupancy. Record machine, graphics
backend, resolution, build profile/features and content revision alongside results.
Benchmark minimum-size constraints are deliberately small because Winit applies
them in OS logical units on Retina displays. Captures reject a physical size that
does not match the workload instead of silently accepting a larger render target.

`skills-low`, `skills-medium` and `skills-high` use the same respective budgets but
start with every configured skill at maximum rank. They use a fresh in-memory run
build, do not change the selected save, and remain separate workload identities.
They exercise real combat FX, not a guarantee of maximum active particle occupancy.
Workload metadata now uses `deadwatch-v2` and includes seed, budgets, duration,
resolution and skill mode; do not compare these with older `survivors-v1` captures.

Collect all six Release scenarios to a new temporary directory without overwriting
earlier reports:

```sh
bash checks/capture-benchmarks.sh workstation-a
```

This command opens each native game sequentially for 90 simulated seconds. A
successful exit means collection completed, not that 60 FPS or a speedup passed.
Keep background/thermal conditions stable and repeat runs before approving a baseline.
Resident memory and GPU bottlenecks still require platform profiling.

### Gates

`metrics` exports `LatencyBudget` and `BudgetVerdict`. Budgets may be absolute, or
derived from a measured baseline with an explicit allowed relative increase.
Insufficient samples are a separate verdict and never count as a pass.

```sh
cargo run --release -- --benchmark high --perf-report /tmp/deadwatch-high.csv --perf-limits docs/performance-limits.example.json
```

The supplied JSON is illustrative, not an approved target. Calibrate it using
measurements on the intended hardware. `minimum_samples` applies to both rolling
windows. A row qualifies only when its sampled active enemy count is at least
`minimum_enemies`; this is not a guarantee that the entire rolling window had that
population. At least `minimum_windows` qualified rows must be observed, and none
may exceed either frame or simulation P95/P99 limits. Insufficient load/samples,
violations and report-write errors produce a nonzero process exit. Report data is
still written when a gate fails. Limits are only accepted with a benchmark/report.
Overlapping rolling windows are not statistically independent trials.

Limits and comparison settings optionally accept `minimum_activity`, for example
`{"projectiles":20,"learned_skills":4,"particles":100}`. Missing fields default
to zero for compatibility. Qualification requires all configured counts in the
sampled row. CSV and JSON now include learned skills, active/peak particles and
dropped particle bursts. These counts separate real activity from configured
capacities; they do not establish sustained load across the whole rolling window.

### Render Timings

```sh
cargo run --release --features render-timing -- --benchmark high --perf-report /tmp/deadwatch-render.csv
```

This compile-time opt-in adds Bevy render diagnostics only when a report is requested.
Per-pass latest available CPU/GPU observations are sampled once per report row into
`/tmp/deadwatch-render.csv.render.json`. Unchanged observations are not repeated. The
sidecar is capped at 100000 observations and explicitly marks truncation. Render
readback is asynchronous; these are not exact same-frame pairs with the main CSV.
Nested render spans must not be summed. GPU values are absent when unavailable,
not reported as zero. Bevy 0.19 documents GPU queries on Vulkan/DX12, with CPU-only
fallback on Metal/WebGPU/WebGL2. No platform support was runtime verified here.
Compare like-for-like builds: render instrumentation has its own cost.

## Structured Captures And Comparison

Each CSV now has a version-1 `.capture.json` sidecar with full-precision structured
rows, capture errors and environment metadata. Original CSV columns remain in
place, with pool/rig counters appended. The app supplies native OS/architecture,
GPU/backend, physical resolution, build profile/features, fixed rate, workload and
a content fingerprint. Content combines runtime configuration with build-time
GLB/texture fingerprints. Rebuild after changing model files; changing packaged
assets without rebuilding invalidates that assumption. Use a stable explicit
machine label when collecting captures intended for comparison:

```sh
cargo run --release -- --benchmark high --perf-report /tmp/deadwatch-base.csv --perf-machine workstation-a
cargo run --release -- --benchmark high --perf-report /tmp/deadwatch-candidate.csv --perf-machine workstation-a
cargo run -- perf compare /tmp/deadwatch-base.csv.capture.json /tmp/deadwatch-candidate.csv.capture.json docs/performance-comparison.example.json
```

The comparison command only reads existing captures/settings and prints JSON; it
does not start Bevy, collect data, overwrite reports or run a benchmark. A changed
environment after sampling starts invalidates the capture. Comparisons reject
missing/mismatched environments, errors, insufficient samples/windows/load and
invalid values. Build IDs may differ so code changes can be compared.

The example allows 10% increase and requires five qualified windows, each with
120 frame and simulation samples and at least 100 sampled enemies. These are
illustrative settings, not approved performance targets. The comparison uses the
maximum P95/P99 among qualified rolling windows for each capture; it does not
pool raw samples or claim statistical significance. Repeat runs under comparable
thermal/background load. Every frame/simulation P95/P99 comparison must pass.
Excessive regression or unusable input returns a nonzero process exit status.

The workload/gate implementation alone does not establish a baseline or speedup.

## Deferred Acceptance

- Verify pause/restart, pooled-model reuse, proxy appearance and high-refresh sync.
- Repeat release captures for each workload; retain baseline and instrumented runs.
- Verify replay checksums at several render frame rates with the same executable.
- Set hardware-specific gates and decide whether dense-crowd pair reduction, rig
  hierarchy pooling, per-system tracing or GPU batching needs further work.
