# Balance & Content Audit Report -- 2026-11-30

> Generated with `balance-check` and `content-audit` under Bevy + Deadwatch adapter rules (`.agents/rules/bevy-game-studio.md`).

## Inputs Checked

| Input | Status | Location |
|-------|--------|----------|
| Gameplay RON config | FOUND | `apps/deadwatch/assets/config/gameplay.ron` |
| Weapons RON config | FOUND | `apps/deadwatch/assets/config/weapons.ron` |
| Framework RON config | FOUND | `apps/deadwatch/assets/config/framework.ron` |
| Embedded fallback RONs | FOUND | `apps/deadwatch/src/game/defaults/{gameplay,weapons,framework}.ron` (byte-identical to assets/config) |
| Balance baseline report | FOUND | `docs/balance-report.json` |
| Progression & roadmap docs | FOUND | `docs/PROGRESSION.md`, `docs/ROADMAP.md` |
| Formal GDD registry (`design/registry/entities.yaml`) | ABSENT | Using `docs/PROGRESSION.md` + `docs/balance-report.json` as source of truth |

---

## Part 1: Combat & Progression Balance (`balance-check`)

### Weapon DPS & Effective DPS Comparison (Before -> After Tuning)

| Weapon | Pattern | Assumed Hit Rate | L4 Raw DPS (Before) | L4 Eff DPS (Before) | L4 Raw DPS (After) | L4 Eff DPS (After) | Evo Eff DPS (After) |
|--------|---------|------------------|---------------------|---------------------|--------------------|--------------------|---------------------|
| `pistol` | Aimed | 0.72 | 173.7 | 125.1 | 173.7 | 125.1 | 206.1 |
| `blades` | Orbital | 0.48 | 418.2 | 200.7 | 418.2 | 200.7 | 318.8 |
| `scattergun` | Aimed spread | 0.42 | 293.3 | 123.2 | 293.3 | 123.2 | 220.5 |
| `nova` | Radial | 0.24 | **220.0** | **52.8** (outlier low) | **366.9** | **88.1** | **150.2** (+burn zone) |
| `sword` | Short melee | 0.62 | **375.0** | **232.5** (outlier high) | **311.1** | **192.9** | **306.9** (+qi wave) |
| `axe` | Orbital | 0.45 | 300.0 | 135.0 | 300.0 | 135.0 | 222.4 |

### Outliers Detected & Fixed

1. **`nova` severely undertuned (FIXED)**:
   - Prior L4 effective DPS was `52.8` (4.4x below `sword`), and L3 -> L4 added `0` projectiles (`12 -> 12`).
   - Tuned `nova` levels to `(18/2.1/8) -> (24/1.9/10) -> (30/1.7/12) -> (38/1.45/14)` in both `assets/config/weapons.ron` and `src/game/defaults/weapons.ron`.
2. **`sword` L4 effective DPS over-dominant (FIXED)**:
   - Prior L4 effective DPS was `232.5` (nearly 2x `pistol`/`scattergun`).
   - Tuned L3/L4 to `(24/0.19/1) -> (28/0.18/2)`, keeping melee risk-reward strong (`192.9` eff DPS) while narrowing the top-to-bottom spread from `4.4x` to `2.2x`.
3. **Evolution passive overlap (NOTED — non-breaking)**:
   - Both `nova` and `sword` require `haste` rank 2; consider reassigning one evolution passive (e.g., `nova` -> `area`/`crit`) in a future balance pass once `docs/balance-report.json` is regenerated.
4. **Enemy speed vs player speed at 590s (HEALTHY)**:
   - Fastest enemy (`hunter`) scales from `125` to `184` at Boss spawn (`590s`), safely below player base speed (`250`) so kiting remains viable without degenerate unavoidable contact.
5. **Boss TTK across growth tiers (HEALTHY)**:
   - `4000 HP` + `32 armor`, estimated TTK `~95–106s` (new), `~42–47s` (mid), `~25–28s` (full).

---

## Part 2: Content Audit (`content-audit`)

| Content Category | Implemented (`framework.ron` / `weapons.ron` / `gameplay.ron`) | Status | Notes |
|------------------|----------------------------------------------------------------|--------|-------|
| Weapons & Evolutions | 6 weapons, 6 evolutions | COMPLETE | All 6 have full L1–L4 + evolution definitions |
| Playable Loadouts | 6 (`survivor`, `runner`, `medic`, `breaker`, `warden`, `ghost`) | COMPLETE | All 6 wired; `ghost` & `runner` now have distinct ground aura colors |
| Enemy Archetypes | 5 (`walker`, `brute`, `hunter`, `ranged`, `exploder`) | COMPLETE | Plus 4 elite affixes + 3-phase `OVERSEER` Boss |
| Waves & Pacing | 17 waves × 30s + 5s intermission (`590s` to Boss) | COMPLETE | Matches `balance-report.json` |
| Active Skills | 30 skills + 12 evolutions + 10 augments | COMPLETE | Data-driven in `framework.ron` |
| Items & Quests | 70 item entries, 13 quest definitions | COMPLETE | Data-driven in `framework.ron` |
| Audio Assets | 15 SFX WAV files (`apps/deadwatch/assets/audio/`) | COMPLETE | Added via `team-audio`; BGM loop queued in polish pass |
| Final Zombie Art | 0/6 final heroes, 0/5 final zombies (dev KayKit GLBs in use) | GAP | Tracked in `docs/art/asset-spec.md`; GLBs stripped -88.6% for WASM |

## Verdict
- **Balance**: **PASS (after tuning `nova` & `sword`)** — regenerate `docs/balance-report.json` when running full verification.
- **Content**: **PASS WITH KNOWN ART GAP** — gameplay systems & data catalogs are complete; final art replacement is gated by `docs/art/art-bible.md` and `docs/art/asset-spec.md`.
