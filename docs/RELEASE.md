# Internal Release

The supported release is currently an internal/path-dependency release. No crate
registry publication, remote release, signing, notarization or upload is performed.
The owner must select a source-code license before public distribution. Third-party
model licenses are recorded in `apps/deadwatch/assets/models/ATTRIBUTION.md`.

## Checks

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo check --manifest-path checks/core_host/Cargo.toml --target-dir target
cargo check --manifest-path checks/layer_host/Cargo.toml --target-dir target
cargo check --manifest-path checks/framework_host/Cargo.toml --target-dir target
cargo check --manifest-path checks/starter_host/Cargo.toml --bin headless --target-dir target
cargo check --manifest-path checks/starter_host/Cargo.toml --bin flat --features flat --target-dir target
cargo check --manifest-path checks/starter_host/Cargo.toml --bin angled --features angled --target-dir target
bash checks/check-layers.sh
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --all-features --no-deps
```

Independent fixtures/starters are separate workspaces, so application features cannot
hide missing optional dependencies. CI also checks capabilities in isolation and
enforces the dependency graph in [ARCHITECTURE.md](ARCHITECTURE.md).
The 0.1 APIs are provisional: pin a repository revision or vendor the needed crates
together with root workspace manifests/lockfile, preserving relative paths.
Breaking API/data changes require a changelog and migration review.

## Foundation API Migration

- `spawn_volley` now requires an `ExactSizeIterator`; use a single query iterator
  per batch. `spawn_volley_budgeted` accepts the new `PoolBatch` budgets/counters.
- Prefer `ViewPlugin` and `ModelPlugin` for default composition. Remove manually
  registered copies of those systems. Advanced manual model hosts must register
  `ModelLoadReport` and `ModelLoadChanged` in addition to catalog/policy/clock.
- `PickupPlugin` remains resource-only; `PickupSystemsPlugin` is the opt-in default
  schedule. Hosts own core stage gates and do not register both paths' systems.
- `CaptureControl` entity/crowd fields move under `.counters`, which also accepts
  pool and rig statistics. Reports add `.capture.json`; CSV columns are appended.
- Validate settings before installing them. Invalid settings now suspend the
  corresponding work; invalid healing pickups are no longer consumed.
- New `targeting`, `attacks`, `interpolation` and `sprite-view` features default off.
  Current gameplay enables targeting and player/enemy visual interpolation explicitly.

## Framework Migration

- Enable gameplay `content`, `metagame`, `builds`, `loadouts`, `session` as needed.
  Existing low-level hosts do not need the optional state machine.
- UI sends MetaRequest/ChooseUpgrade/SessionRequest and reads library projections.
  Keep UpgradeOffer revisions monotonic across runs and reject stale selections.
- App profile v3 migrates older v1/v2 progress and preferences. Failed writes freeze
  profile mutations until reload; reward receipts are stored with the account.
- Include `assets/config/framework.ron` in packaged/exported content. Evolution
  `passive` now uses lowercase content-ID strings instead of enum tokens.
- New replay payload v2 includes framework snapshots and stable upgrade IDs. Old tapes
  are not migrated and remain tied to their original build.
- See [FRAMEWORK.md](FRAMEWORK.md) for single-writer persistence limits and deferred
  runtime acceptance. These changes do not imply measured performance improvements.

## Packaging

`cargo package -p survivors_core --allow-dirty --no-verify` creates the internal
`.crate` archive. `--no-verify` does not execute the packaged code or its tests.
The new gameplay/presentation/tools crates are supported through workspace/path
dependencies. Their local dependencies are not registry releases; do not assume
`cargo package` can produce standalone installable archives for them yet.
After runtime acceptance, build the game with `cargo build --release -p deadwatch`
and distribute its executable with the entire `apps/deadwatch/assets` directory
beside it. Config files and embedded fallback snapshots have separate ownership.

The manual packaging workflow builds per operating system and uploads artifacts
only when the repository owner explicitly starts the workflow. macOS builds are
unsigned and Windows executables are not Authenticode-signed.
