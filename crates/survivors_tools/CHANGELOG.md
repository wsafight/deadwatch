# Changelog

## 0.1.0 (Unreleased)

- Add versioned structured capture sidecars, host environment metadata and baseline comparison.
- Extend counters to pool/rig diagnostics; invalid/mismatched/insufficient captures cannot pass.
- Migration: entity/crowd counts move to `CaptureControl.counters`; CSV appends new columns.

- Extract diagnostics, gates and optional render timing behind Cargo features.
- Accept host counters, capture flags and build IDs; reset captures explicitly.
- Extract bounded reads and transactional typed content edits.
- Keep benchmark workload, content schema and replay orchestration in the app.

Provisional workspace/path API. No measured performance improvement is claimed.
