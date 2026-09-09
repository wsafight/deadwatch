# Independent Framework Host

Independent Cargo workspace using only core/gameplay and its own content file.
No application, presentation, asset server or rendering dependency is required.

The source composes stable IDs, run attribute snapshots, upgrade offers,
metagame transactions, run reservation/settlement, multi-stage quest claims with
loadout grants, explicit content-ID remapping, bounded spawn pacing and optional
session control.
Its profile is explicitly in memory; no files are written when the example runs.
It loads [skills.ron](skills.ron), casts a fire chain, pure-damage chilling shot
and physical shockwave through `SkillPlugin<Targets>`, then resolves the hits
through the generic combat pipeline, without app source reuse. Assertions cover
chain falloff, damage types against armor/resistance, host status keys and catalog
identity when several effects share a visual preset.
Disk hosts supply their own SaveSchema and SaveStore path to StoredProfile::load.

```sh
cargo check --manifest-path checks/framework_host/Cargo.toml --target-dir target
cargo run --manifest-path checks/framework_host/Cargo.toml --target-dir target
cargo fmt --manifest-path checks/framework_host/Cargo.toml --check
```

The example is also executed in CI. It demonstrates framework integration, not a
complete game, cross-process account locking or mid-run save/resume.
