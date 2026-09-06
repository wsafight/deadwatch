# Independent Framework Host

Independent Cargo workspace using only core/gameplay and its own content file.
No application, presentation, asset server or rendering dependency is required.

The source composes stable IDs, run attribute snapshots, upgrade offers,
metagame transactions, run reservation/settlement and optional session control.
Its profile is explicitly in memory; no files are written when the example runs.
Disk hosts supply their own SaveSchema and SaveStore path to StoredProfile::load.

```sh
cargo check --manifest-path checks/framework_host/Cargo.toml --target-dir target
cargo fmt --manifest-path checks/framework_host/Cargo.toml --check
```

Only compilation/static verification is performed in this development round.
The example has not been executed. It demonstrates framework integration, not a
complete game, cross-process account locking or mid-run save/resume.
