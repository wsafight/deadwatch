# Deadwatch Art Bible

> Authored via the `art-bible` workflow under Bevy 0.19.1 + Deadwatch adapter rules (`.agents/rules/bevy-game-studio.md`).
> Status: v1.0 (Gating document for final zombie-themed art replacement, VFX, UI, and WASM asset budgets).

---

## 1. Visual Identity Statement

- **One-Line Rule**: *Cold torchlit stone underfoot, hot lethal silhouettes above — every pixel serves 2.5D horde readability first.*
- **Supporting Visual Principles**:
  1. **Value-Separated Arena**: The dungeon floor and ruins stay low-contrast, desaturated cool slate (`#262423`–`#3E3B39`), so bright emissive projectiles, pickups, and character rims read instantly at 60 FPS. *(Design test: when a floor prop competes with an enemy projectile, mute the prop's value and saturation.)*
  2. **Readable Orthographic Silhouettes**: Under the fixed 2.5D orthographic camera (`offset (0, 680, 760)`, view height `820`), every hero, enemy archetype, and boss must be identifiable within 150 ms by outline + accent ring alone, without reading text. *(Design test: if two actors blur together in a 40-enemy horde, widen their silhouette or accent hue separation before adding detail.)*
  3. **Lean Low-Poly Craft**: Stylized faceted geometry with crisp baked/flat shading and minimal texture memory (`<= 512x512`), guaranteeing smooth native and WASM web performance within the 48-rig animation budget.

---

## 2. Mood & Atmosphere

| Game State | Lighting & Fog | Emotional Target |
|------------|----------------|------------------|
| **Main Menu / Camp** | Warm torch pools (`#FFDB9E`) against deep stone fog (`#141413`) | Grim shelter before the watch |
| **Active Wave (Early)** | Neutral directional moonlight + warm player lantern (`#FFDB9E`) | Controlled tension, crisp spatial awareness |
| **Swarm / Elite Pressure** | High-contrast emissive affixes & orange/violet telegraph beams | Escalating urgency without visual clutter |
| **Overseer Boss Fight** | Red-amber telegraph lanes (`#FF381A`), heavy bloom accents | Claustrophobic dread and decisive dodge windows |
| **Victory / Level-Up** | Emerald/gold radial burst (`#40FF7A` / `#FFC738`) | Earned relief and power spike |

---

## 3. Color Palette & Readability Hierarchy

| Layer | Role | Hex / sRGB | Notes |
|-------|------|------------|-------|
| **Ground** | Arena floor & ruins | `#292624` (`0.16, 0.15, 0.14`) | Roughness `0.96`, zero specular glare |
| **Fog** | Distance falloff (`1050–1900`) | `#141413` (`0.08, 0.08, 0.075`) | Frames arena edges cleanly |
| **Pickups** | XP Gem / Gold / Heal | `#59C7FF` / `#FFC738` / `#40FF7A` | High emissive (`7–10`) so drops pop through corpses |
| **Enemy Base** | Walker / Brute / Hunter | `#EB2E29` / `#941F75` / `#FF6E0F` | Distinct warm-hostile spectrum |
| **Elite Affixes** | Armored / Swift / Volatile / Commander | `#738CB8` / `#33D9E6` / `#F2D926` / `#B847E0` | Paired with emissive orange ground ring |
| **Telegraphs** | Enemy & Boss Charge | `#FF8C1F` / `#FF381A` | Unlit additive/blend, always above floor |

### 6-Hero Signature Accent Rings & Rim Lights

To guarantee instant player tracking in dense hordes — and visually separate `runner` vs `ghost` while both share `Rogue_Hooded.glb` during development — each hero carries a unique ground ring and lantern tint:

| Hero ID | Archetype | Ring Color (sRGB) | Lantern Tint | Fantasy Anchor |
|---------|-----------|-------------------|--------------|----------------|
| `survivor` | Balanced / Storm | `#29EB9F` (Emerald) | `#FFDB9E` (Warm Torch) | Stalwart watchman |
| `runner` | Mobility / Frost | `#4DE6FF` (Frost Cyan) | `#B8F2FF` (Ice Rim) | Wind-chilled scout |
| `medic` | Sustain / Ward | `#4DFF91` (Sanctuary Mint) | `#C9FFE0` (Clean Herb) | Field apothecary |
| `breaker` | Heavy / Fire | `#FF7326` (Forge Ember) | `#FFB880` (Furnace) | Demolitionist |
| `warden` | Armor / Shock | `#FFCC4D` (Bulwark Gold) | `#FFE6A3` (Bastion) | Iron sentinel |
| `ghost` | Crit / Execute | `#C266FF` (Spectral Violet) | `#E0B3FF` (Phantom) | Shadow assassin |

---

## 4. Character & Enemy Direction (Dev -> Final Zombie Theme)

- **Current Development Assets**: KayKit Adventurers 1.0 + KayKit Skeletons 1.0 + KayKit Dungeon Remastered 1.0 (CC0 1.0).
- **Final Target Direction (`ROADMAP.md`)**: Replace placeholder skeletons with **Deadwatch Undead / Zombie** silhouettes:
  - **Walker -> Shambler**: Hunched torso, tattered watch-coat, pale-ash skin, crimson-lit eyes.
  - **Brute -> Hulker**: Oversized asymmetric shoulder/arm mass, rusted iron shackles, heavy stomp silhouette.
  - **Hunter -> Stalker**: Low-crouched feral sprint posture, elongated claws, amber-orange eye trail.
  - **Ranged -> Spitter**: Bloated glowing bile sac on back/throat, hunched casting silhouette.
  - **Exploder -> Volatile Husk**: Cracked glowing ribcage pulsing `#F2D926` before detonation.
  - **Overseer (Boss)**: 2.2x scale armored plague-warden with horned helm, heavy cleaver, and shoulder braziers.

---

## 5. Asset Standards & File Size Budgets (WASM-Safe)

| Category | Format | Hard Size Budget | Technical Constraints |
|----------|--------|------------------|-----------------------|
| **Rigged Character / Enemy GLB** | `.glb` (glTF 2.0) | `<= 550 KiB` each | Strip to 3 active clips (`Idle`, locomotion, `Death_A`) via `checks/strip-glb-anims.py`; `< 4,000` tris |
| **Environment Prop GLB** | `.glb` (glTF 2.0) | `<= 100 KiB` each | Static mesh, shared palette texture, `< 1,200` tris |
| **Floor / Tile Textures** | `.png` (RGB/RGBA) | `<= 256 KiB` each | Power-of-two (`512x512` max for WASM) |
| **One-Shot SFX** | `.wav` (16-bit PCM) | `<= 32 KiB` each | Mono, `22.05 kHz`, normalized to `-1 dBFS` |
| **Total Asset Footprint** | All under `apps/deadwatch/assets/` | `<= 8.0 MiB` (WASM target) | Current measured after GLB strip: **~4.3 MiB** (COMPLIANT) |

### Naming Convention
- New assets MUST use `lowercase_with_underscores` (e.g., `sfx_combat_hit.wav`, `enemy_zombie_shambler.glb`, `hero_ghost.glb`).
- Legacy KayKit PascalCase GLBs (`Knight.glb`, `Dungeon_Torch.glb`, etc.) are grandfathered until replaced by final themed assets.
