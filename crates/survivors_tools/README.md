# survivors_tools

Optional tools above `survivors_core`. No gameplay, presentation or app dependency.
Default features are empty. Hosts may use these tools without a rendered game.

| Feature | API | Enables |
| --- | --- | --- |
| `content` | `read_bounded`, `edit_validated` | Serde, JSON |
| `diagnostics` | `DiagnosticsPlugin`, `CaptureControl`, `PerformanceReport`, limits | Core metrics/persistence, Bevy log, Serde/JSON |
| `render-timing` | Optional render CPU/GPU sidecar | `diagnostics`, Bevy renderer |

## Diagnostics

Register Bevy time plugins and `SurvivorsCorePlugin` for ordered simulation stages.
Insert `PerformanceReport::with_output(path, build_id)` before adding
`DiagnosticsPlugin`; an absent output path keeps bounded in-memory summaries but
does not collect CSV rows or stage timings. The host supplies its build ID.

The plugin initializes `CaptureControl`. Set `tick_active` before `start_tick` in
FixedUpdate, and set `frame_active`/entity/crowd counters before `sample_frame` in
Last. These flags describe eligible work; they do not pause the host simulation.
Counts now live in `CaptureControl.counters` (`CaptureCounters`), including optional
pool totals and model/rig counts. The library never queries gameplay entities.
Additional counters track learned skills, active/peak particles and dropped
particle bursts. These fields default to zero when loading older captures.
The plugin brackets core's Prepare through Cleanup stages. Update benchmark input
before `start_tick`; schedule completion policy after `end_tick`.

Call `PerformanceReport::reset()` when starting a new run, not on pause/resume.
It resets windows, rows, errors, gate observations and optional render samples,
retaining output/build/limit configuration. Sampling skips 5 seconds of active
frame time and the first frame after each inactive transition. Each percentile
window holds 600 observations; CSV retains at most 3600 one-second rows.

`set_limits` validates host-provided performance gates. Insufficient samples/load
do not pass a gate. On `AppExit`, the plugin writes the report and changes the exit
status to failure on write/gate errors. No output file is created without a path.
Give each capture its own path when retaining prior results; report writes replace
that target atomically. Direct fields should be configured before the plugin runs.

With `render-timing`, the plugin registers render diagnostics only when output
is configured at plugin construction. Register Bevy render plugins first. The
`.render.json` sidecar caps observations at 100000 and marks truncation. Missing
GPU measurements remain absent. CPU stage and asynchronous render timings have
different scopes; see [PERFORMANCE.md](../../docs/PERFORMANCE.md).

Workloads, automatic movement/upgrades, benchmark duration and target thresholds
are host responsibilities. This crate neither imports enemy/projectile types nor
decides when the host is playing.

`workload::BenchmarkWorkload` validates host-selected seed, budgets, duration,
physical resolution and maximum-skill mode. `identity(host_revision)` includes
every field in comparable metadata. The app, not this crate, supplies presets and
implements their behavior. Increment the host policy revision when changing
automatic input, initialization or upgrade selection.
Use `verify_resolution` against actual physical window dimensions; platform DPI
and window constraints must not silently change the intended workload.

## Baseline Comparison

CSV export also writes `<csv-path>.capture.json` (version 1). Rows are structured
and retain full-precision summaries, unlike rounded CSV display values. Configure
`CaptureEnvironment` through `PerformanceReport::configure_environment`; use
`environment()` to read it. Changing metadata after the first row invalidates
the capture rather than relabeling earlier measurements. Reset permits a new run.

`capture::CaptureFile::load` bounds input to 16 MiB and validates version, ordered
timestamps and summaries. `baseline::compare` requires matching nonempty machine,
OS/architecture, GPU/backend, resolution, profile/features, workload, content
revision and fixed rate. Build IDs may differ. The host supplies truthful metadata;
these checks cannot prove the workloads were representative or thermally stable.

`ComparisonSettings` selects minimum samples/windows/enemies and allowed relative
increase. Comparison uses the worst qualified rolling-window P95/P99 for frame
and simulation time, not a percentile calculated over pooled raw observations.
Insufficient data and mismatched/failed captures return errors; exceeding a valid
budget returns `Comparison { passed: false, ... }`. Relative increases are fractions
(0.1 means 10%). The game provides `perf compare`; see
[PERFORMANCE.md](../../docs/PERFORMANCE.md) for commands and remaining acceptance.

Both comparison settings and absolute limits accept optional `minimum_activity`:
`{"projectiles":20,"learned_skills":4,"particles":100}`. Each field defaults to
zero. A row must meet all configured floors as well as enemy/sample requirements.
These are sampled counts, not proof of sustained occupancy or maximum particle
stress. Older captures with missing counters cannot pass positive new floors.

## Content

`read_bounded(path, maximum_bytes)` reads at most the limit plus one byte and
rejects oversized content. `edit_validated<T>` edits an existing JSON Pointer in a
temporary serialized document, deserializes it back to `T`, then validates it.
Only a successful result replaces the draft. Unknown paths, wrong types and
validation failures preserve the original value.

The validator should be side-effect free; the helper protects only the in-memory
draft, not external state. It does not write files. The host owns schemas, cross-file
constraints, balance previews, output formats and overwrite/export policy.

See [checks/layer_host](../../checks/layer_host/src/main.rs) for an independent
diagnostics host and [ARCHITECTURE.md](../../docs/ARCHITECTURE.md) for dependency rules.
Functional regressions run with workspace tests. Matched Release benchmark
acceptance remains a separate hardware-specific check.
