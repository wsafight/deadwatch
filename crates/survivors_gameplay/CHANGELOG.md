# Changelog

## 0.1.0 (Unreleased)

- Add opt-in `director` spawn pacing and wave/elite state while leaving spawn
  composition, locations, pooling and objectives in the host.
- Add the host-neutral `WeaponImpact` message for collision-to-damage adapters.
- Add checked `RunIds` allocation/reset and a shared fixed-clock invulnerability tick.

- Add `ContentMigration` one-hop aliases and `MetaProgress::remap_ids` / `grant`.
- Quests accept optional `stages` with per-stage credits and loadout unlocks;
  legacy single-requirement definitions stay readable.

- Add `SkillEffect::Composed`, independent Single/Area/TargetArea/Chain targeting
  and explicit Physical/Fire/Pure damage with optional Burning/Chilled intent.
- Route legacy offensive skills through the same bounded executor and preserve
  chain arithmetic, target order, cooldown behavior and existing serialized forms.
- Add fixed-capacity target selection scratch and reuse it in the skill scheduler.
- Skill hit consumers now read `damage_kind`/`status`; `kind` is visual only.
  Runtime messages carry the caster's catalog index for attribution. These are
  source API additions; existing content files and account saves remain readable.
- Exercise RON-authored compositions in the independently executed framework host.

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
