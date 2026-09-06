# Survivors Starter Host

An independent Cargo workspace with three entry points and one small simulation.
It imports the libraries through path dependencies, never the game app. Source is
intended as a starting point, not as a second finished game.

| Entry | Features | Purpose |
| --- | --- | --- |
| `headless` | None | Automatic movement/shooting for two simulated seconds, then exit |
| `flat` | `flat` | 2D sprites, keyboard movement, automatic fire and XP pickups |
| `angled` | `angled` | Same simulation with orthographic 2.5D, model proxies and interpolation |

Compile from the repository root without executing:

```sh
cargo check --manifest-path checks/starter_host/Cargo.toml --bin headless --target-dir target
cargo check --manifest-path checks/starter_host/Cargo.toml --bin flat --features flat --target-dir target
cargo check --manifest-path checks/starter_host/Cargo.toml --bin angled --features angled --target-dir target
```

When runtime checks are authorized, substitute `run` for `check`. The rendered
hosts use WASD, Escape to pause and R to restart. Targets reset after defeat and
drop XP; this is an integration sandbox, not a wave/boss/progression implementation.
Do not run it as an approved performance benchmark.

## Integration Pattern

- Core supplies fixed stages, movement, spatial broad phase, swept collision and damage.
- Gameplay supplies pickup composition, target selection, projectile spawning,
  source/target authorization and a bounded two-hit piercing ledger.
- The host binds fresh attack state to each new/reused projectile. With `attacks`
  enabled, projectile release also removes those standard attack components.
- Presentation is selected by the executable: `SpriteViewPlugin` for XY sprites,
  or `ViewPlugin`/`ModelPlugin` for XZ simulation projection and animated rigs.
- The host owns input, pause/restart, actors, spawn budgets, visibility and content.

Both rendered hosts hide recycled entities and restore visuals on reuse. Root
run entities are removed on restart; model children follow their parent's lifetime.
Pools stay available between runs. Simulation requests and XP overflow are cleared.

The angled host currently uses existing licensed game assets at
`../../apps/deadwatch/assets`. A separate project must supply its own asset folder,
model catalog and attribution. See that folder's `models/ATTRIBUTION.md`. The flat
host uses procedural development sprites. Neither example's rendering/input was
runtime verified during this iteration.

To reuse outside this repository, retain/vendor the library workspace layout or
adjust inherited workspace dependencies and local paths. Keep the simulation in
`src/lib.rs` and swap only the chosen presentation entry point. No runtime feature
manager or dynamic library loading is required.
