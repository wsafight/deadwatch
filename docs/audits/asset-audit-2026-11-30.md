# Asset Audit Report -- All -- 2026-11-30

> Generated with the `asset-audit` skill under Bevy + Deadwatch adapter rules (`.agents/rules/bevy-game-studio.md`).
> All file sizes, dates, and formats below were measured directly via `stat` and `file` on `apps/deadwatch/assets/`.

## Inputs Checked

| Input | Status | Location |
|-------|--------|----------|
| Art Bible (`docs/art/art-bible.md`) | ABSENT | Not yet authored (`/art-bible`) |
| Asset root (`apps/deadwatch/assets/`) | FOUND | 25 files across `config/`, `fonts/`, `models/`, `textures/` |
| Code root (`apps/deadwatch/src/`, `crates/`) | FOUND | Rust source files scanned via `grep` |
| Audio directory (`apps/deadwatch/assets/audio/`) | ABSENT | 0 audio files (runtime uses sine-wave fallback in `crates/survivors_presentation/src/sound.rs`) |

## Summary

- **Total assets scanned**: 25 (3 RON configs, 1 TTF font + 1 license, 18 GLB models + 1 attribution doc, 1 PNG texture, 0 audio files)
- **Total asset footprint**: ~32.87 MB (`32.58 MB` models, `131 KB` texture, `98 KB` font, `55 KB` configs)
- **Naming violations**: 18 (PascalCase GLB filenames; no Art Bible naming rule yet — flagged as warning against lowercase-underscore convention)
- **Size violations**: `NOT ASSESSED — no size budget set` (requires `/art-bible` Section 8; however 8 character/enemy GLBs at `3.4–4.6 MiB` each are an explicit WASM download risk noted in `.agents/rules/bevy-game-studio.md`)
- **Format violations**: 0 measured format errors (`stone_floor.png` is power-of-two `512x512` RGB PNG; all 18 `.glb` files are valid glTF 2.0 binary)
- **Orphaned assets**: 2 (`Dungeon_Floor_Tile.glb`, `Dungeon_Wall.glb`)
- **Missing assets**: 0 broken code references (but `apps/deadwatch/assets/audio/` is completely absent and `SoundBank` is unpopulated)
- **Sections not assessed**:
  - Size Violations: `NOT ASSESSED — no size budget set` (run `/art-bible` to lock per-category size budgets)
  - Audio Format / Sample Rate / Duration: `NOT ASSESSED — no audio assets under apps/deadwatch/assets/audio/`

## Inventory & Footprint Breakdown

| Category | Count | Measured Bytes | Notes |
|----------|-------|----------------|-------|
| Hero GLBs (`Knight`, `Mage`, `Rogue`, `Rogue_Hooded`, `Barbarian`) | 5 | 18,075,976 (~17.24 MiB) | `3.59–3.66 MB` each; `runner` and `ghost` both reuse `Rogue_Hooded.glb` |
| Enemy GLBs (`Skeleton_Minion`, `Skeleton_Warrior`, `Skeleton_Rogue`) | 3 | 14,504,940 (~13.83 MiB) | `4.81–4.86 MB` each; placeholder skeleton pack (`ROADMAP.md` calls for final zombie-themed art) |
| Environment GLBs (`Dungeon_*`) | 10 | 434,056 (~424 KiB) | `20–81 KB` each; lean and WASM-friendly |
| Textures (`stone_floor.png`) | 1 | 134,648 (~131 KiB) | `512 x 512`, 8-bit RGB, power-of-two |
| Fonts (`NotoSansSC-UI.ttf`) | 1 | 100,204 (~98 KiB) | Subsetted UI font + `OFL.txt` (4,388 B) |
| Configs (`framework.ron`, `gameplay.ron`, `weapons.ron`) | 3 | 56,325 (~55 KiB) | Valid RON configs |
| Audio (`apps/deadwatch/assets/audio/`) | 0 | 0 | **GAP**: `SoundBank` never loaded; only 3 sine-wave beeps |

## Naming Violations

| File | Expected Pattern | Issue |
|------|-----------------|-------|
| `apps/deadwatch/assets/models/*.glb` (18 files) | `lowercase_with_underscores.glb` | Upstream KayKit PascalCase preserved (`Knight.glb`, `Dungeon_Torch.glb`, etc.) |

## Size Violations

`NOT ASSESSED — no size budget set`. Run `/art-bible` to establish formal budgets.

**Measured WASM Risk (informational):**
- 8 rigged character/enemy GLBs account for **99.1% (`32.58 MB`)** of total asset size because each KayKit GLB embeds ~70+ unused animations and uncompressed textures, while `apps/deadwatch/src/presentation/adapters.rs` only plays **3 clips** per model (`Idle`, `Running_A`/`Walking_*`, `Death_A`).

## Format Violations

None measured among existing files. Audio is `NOT ASSESSED` (0 files).

## Orphaned Assets (no code references found)

| File | Last Modified | Size | Recommendation |
|------|---------------|------|----------------|
| `apps/deadwatch/assets/models/Dungeon_Floor_Tile.glb` | 2026-09-08 | 28,100 B | Remove from repo (and Git LFS) or wire into `apps/deadwatch/src/presentation/map.rs`; also missing from `ATTRIBUTION.md` |
| `apps/deadwatch/assets/models/Dungeon_Wall.glb` | 2026-09-08 | 53,132 B | Remove from repo (and Git LFS) or wire into `apps/deadwatch/src/presentation/map.rs`; also missing from `ATTRIBUTION.md` |

## Missing Assets (referenced but not found)

None — all 16 referenced GLBs, 1 texture, 1 font, and 3 RON configs exist on disk.

## Recommendations (Prioritized)

1. **Populate `apps/deadwatch/assets/audio/` (`team-audio`)**: Replace the 3 sine-wave placeholders in `SoundBank` and add core combat/progression SFX (`sfx_combat_*`, `sfx_pickup_*`, `sfx_ui_*`) in lean OGG Vorbis format (`< 250 KiB` total).
2. **Clean up 2 orphaned environment GLBs**: Delete `Dungeon_Floor_Tile.glb` and `Dungeon_Wall.glb` (or reference them in `map.rs` and document them in `ATTRIBUTION.md`).
3. **Author `docs/art/art-bible.md` (`/art-bible`)**: Lock down the zombie-themed art direction, per-category file size budgets (target `<= 500 KB` per rigged GLB for WASM), and naming standard.
4. **Strip unused animations & compress textures in the 8 rigged GLBs**: Retain only the 3 clips used per character (`Idle`, locomotion, `Death_A`) and re-pack textures — expected reduction from `32.58 MB` to `< 5 MB`.
5. **Give `ghost` a distinct visual silhouette/model** so `runner` and `ghost` do not share identical `Rogue_Hooded.glb` presentation.

## Verdict: WARNINGS (with sections NOT ASSESSED: Size budgets, Audio)
