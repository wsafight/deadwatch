# Deadwatch Per-Asset Visual Spec & Replacement Checklist

> Authored via `asset-spec` from [art-bible.md](art-bible.md), [PROGRESSION.md](../PROGRESSION.md), and [asset-audit-2026-11-30.md](../audits/asset-audit-2026-11-30.md).

## 1. Playable Heroes (6 Loadouts)

All hero rigs require exactly 3 clips (`Idle`, `Running_A`, `Death_A`), `<= 550 KiB` stripped GLB, and `< 4,000` triangles.

| Asset ID | Current Dev GLB | Measured Size | Status | Target Final Spec & Prompt Anchor |
|----------|-----------------|---------------|--------|-----------------------------------|
| `hero_survivor` | `Rogue.glb` | 449.3 KiB | Dev proxy (stripped) | Weathered watch-coat survivor, belt pistol, emerald `#29EB9F` accent scarf. *3D prompt: stylized low-poly dark-fantasy survivor watchman, weathered trenchcoat, pistol holstered, clean flat-shaded silhouette, T-pose, top-down readable.* |
| `hero_runner` | `Rogue_Hooded.glb` | 431.3 KiB | Dev proxy (stripped) | Sleek frost-cloak scout with twin chakram holster, cyan `#4DE6FF` trim. *3D prompt: stylized low-poly frost scout, wind-swept hooded cloak with ice-cyan trim, agile lean proportions, flat-shaded.* |
| `hero_medic` | `Mage.glb` | 423.4 KiB | Dev proxy (stripped) | Plague-lantern apothecary with satchel and mint `#4DFF91` vial glow. *3D prompt: stylized low-poly dark-fantasy field medic, lantern staff, apothecary satchel, mint glowing vials, readable wide coat silhouette.* |
| `hero_breaker` | `Barbarian.glb` | 446.4 KiB | Dev proxy (stripped) | Heavy-shouldered sapper with scattergun and forge-orange `#FF7326` pauldrons. *3D prompt: stylized low-poly heavy demolitionist, broad armored shoulders, dark iron coat, glowing ember furnace pack.* |
| `hero_warden` | `Knight.glb` | 491.2 KiB | Dev proxy (stripped) | Bastion vanguard with tower-crest helm and gold `#FFCC4D` trim. *3D prompt: stylized low-poly iron bastion knight, horned visor, thick tower pauldrons, weathered steel and warm gold trim.* |
| `hero_ghost` | `Rogue_Hooded.glb` *(shared with runner)* | 431.3 KiB | **Needs unique silhouette** (ring/light differentiated in code) | Tattered wraith-cowl assassin with twin needles and violet `#C266FF` eyes/shroud. *3D prompt: stylized low-poly phantom assassin, jagged tattered cowl, spectral violet glowing eyes and dagger sash, razor-sharp silhouette.* |

---

## 2. Enemies & Boss (Zombie Theme Replacement)

All enemy rigs require 3 clips (`Idle`, walk/run, `Death_A`), `<= 550 KiB` stripped GLB.

| Archetype | Current Dev GLB | Measured Size | Target Final Asset | Silhouette & Readability Spec |
|-----------|-----------------|---------------|--------------------|-------------------------------|
| `Walker` | `Skeleton_Minion.glb` | 446.8 KiB | `enemy_zombie_shambler.glb` | Hunched shoulders, outstretched arms, pale-ash skin, crimson eyes; scale `27.0` |
| `Brute` | `Skeleton_Warrior.glb` | 487.5 KiB | `enemy_zombie_hulker.glb` | Wide barrel torso, rusted chains, heavy club/fist; scale `29.0` |
| `Hunter` | `Skeleton_Rogue.glb` | 450.0 KiB | `enemy_zombie_stalker.glb` | Low forward-leaning sprint posture, elongated claws, orange eye glow; scale `26.0` |
| `Ranged` | `Skeleton_Rogue.glb` *(shared)* | 450.0 KiB | `enemy_zombie_spitter.glb` | Distinct hunched silhouette with glowing acid/bile sac on back |
| `Exploder` | `Skeleton_Minion.glb` *(shared)* | 446.8 KiB | `enemy_zombie_volatile.glb` | Swollen glowing `#F2D926` ribcage so players spot detonation risk instantly |
| `Boss (Overseer)` | `Skeleton_Warrior.glb` *(scaled)* | 487.5 KiB | `boss_overseer.glb` | Unique crowned plague-warden with shoulder braziers and heavy cleaver |

---

## 3. Environment Props (8 Active, 2 Orphans Removed)

All 8 active KayKit Dungeon props are `20–81 KiB` each (`~350 KiB` combined) and **COMPLIANT** with the `<= 100 KiB` WASM budget:
`Dungeon_Banner.glb`, `Dungeon_Barrel.glb`, `Dungeon_Broken_Floor.glb`, `Dungeon_Broken_Wall.glb`, `Dungeon_Chest.glb`, `Dungeon_Column.glb`, `Dungeon_Rubble.glb`, `Dungeon_Torch.glb`.
Removed confirmed orphans: `Dungeon_Floor_Tile.glb`, `Dungeon_Wall.glb`.

---

## 4. Audio Asset Spec (`apps/deadwatch/assets/audio/`)

Format: 16-bit mono PCM `.wav` @ `22.05 kHz`, normalized to `-1 dBFS`.

| Clip | Budget | Status |
|------|--------|--------|
| `sfx_combat_hit.wav`, `sfx_combat_hurt.wav`, `sfx_combat_crit.wav` | `<= 10 KiB` | Delivered (4.2 / 8.4 / 6.7 KiB) |
| `sfx_combat_shot.wav`, `sfx_combat_defeat.wav`, `sfx_combat_elite_defeat.wav`, `sfx_combat_skill.wav` | `<= 16 KiB` | Delivered (3.1 / 5.8 / 15.0 / 10.6 KiB) |
| `sfx_pickup_xp.wav`, `sfx_pickup_gold.wav`, `sfx_pickup_heal.wav` | `<= 12 KiB` | Delivered (3.6 / 5.3 / 11.1 KiB) |
| `sfx_ui_upgrade.wav`, `sfx_state_victory.wav`, `sfx_state_defeat.wav` | `<= 28 KiB` | Delivered (15.9 / 25.6 / 24.7 KiB) |
| `sfx_combat_boss_telegraph.wav` | `<= 24 KiB` | **Next (Step 3)** — low brass/horn warning sweep when Overseer begins charge telegraph |
| `sfx_ui_chest.wav` | `<= 18 KiB` | **Next (Step 3)** — metallic latch + shimmer chord when entering `ChestOpen` |
