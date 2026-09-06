# Changelog

## 0.1.0 (Unreleased)

- Add `EffectQuality` / `EffectPriority` so hosts can drop low-priority bursts and
  scale counts without changing simulation. Default High quality preserves counts.

- Add stable system sets, View/Model composition plugins and model load state messages.
- Validate policies and expose configurable feedback styles and host audio banks.
- Add opt-in position interpolation and XY sprite view, with independent starter hosts.
- Manual model hosts now register the load report and message channel; do not duplicate plugin systems.

- Extract optional view, model, feedback, audio and scroll adapters.
- Replace app state/assets/profile dependencies with host-supplied resources.
- Preserve change-aware transforms, bounded LOD selection and sound budgets.
- Snapshot model definitions at startup to keep async loading consistent.

Provisional workspace/path API. Runtime rendering/audio acceptance is deferred.
