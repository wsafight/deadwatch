# Changelog

## 0.1.0 (Unreleased)

- Add opt-in `content`, `metagame`, `builds`, `loadouts` and `session` framework capabilities.
- Add stable IDs, bounded requirements, durable single-run settlement and transactional profile storage.
- Extract catalog/recipe and upgrade mechanisms; UI sends revisioned choices and profile intent.
- Add independent framework host, isolated feature compilation and compiled regression sources.
- Host migration: evolution prerequisites now use string content IDs, not game enums;
  new app profiles are v3 with v1/v2 migration, new replay payloads are v2.

- Add validated pickup settings, stable scheduling sets and optional composition plugin.
- Add opt-in target selection and bounded source/filter/piercing/repeat-hit contracts.
- Add allocation-aware volleys and projectile pool counters; release standard attack extensions.
- Migration: `spawn_volley` now requires an exact-size inactive iterator.

- Extract shared run/player/feedback contracts from the game.
- Add opt-in projectile/orbital behavior and pickup budget/collection systems.
- Preserve host-owned scheduling, state gates, catalog and progression rules.
- Add independent compilation and focused regression source (not executed).

Provisional workspace/path API; not published to a registry.
