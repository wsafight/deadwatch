# Deadwatch Sound Bible & Combat/Progression Audio Plan

> Generated via the `team-audio` workflow (collapsed solo/individual run: `sound-designer` active; `audio-director`, `technical-artist`, `gameplay-programmer`, and `accessibility-specialist` lenses applied inline).
> Engine mapping: Bevy `0.19.1` (`bevy_audio` + `wav`), layered crates (`apps/deadwatch` -> `survivors_presentation` -> `survivors_gameplay` -> `survivors_core`).

## 1. Sonic Identity

- **Tone**: Gritty, tactile, dark-fantasy / post-collapse survival action. Crisp high-frequency transients cut through dense horde combat without fatiguing the ear over a 20-minute run.
- **Clarity over noise**: In survivors-likes, 10–60 events fire per second. Every SFX must be short (`45–450 ms`), frequency-separated by role, and strictly gated by per-category cooldowns and voice caps.
- **Accessibility & Visual Fallback**: Every critical audio cue already has or pairs with visual feedback (`HitFeedback` damage numbers + hit particles, `BossBar` + ground telegraph lines, `UpgradeResponse` burst, pickup flashes), and global mute is wired to `Profile.data().sound` via `SoundSettings.enabled`.

## 2. Format, Naming & Budget Standards

- **Directory**: `apps/deadwatch/assets/audio/`
- **Naming**: `sfx_<category>_<name>.wav` (lowercase + underscores, matching `asset-audit` standard)
- **Format**: PCM WAV (`.wav`), mono, `22.05 kHz`, 16-bit (uses Bevy `"wav"` feature in `apps/deadwatch/Cargo.toml`; zero extra codec overhead, native + WASM compatible)
- **Size Budget**: `<= 26 KiB` per one-shot SFX; `<= 250 KiB` total for the core SFX pack (measured: **136.9 KiB** across 13 files)
- **Voice Budget**:
  - `survivors_presentation::sound::SoundPlugin`: `max_voices = 4`, `cooldown = 0.08 s` for `HitFeedback` (`SoundBank` slots 0/1/2)
  - `apps/deadwatch` extended `GameAudioPlugin`: `max_voices = 8` for non-hit gameplay SFX, with per-cue cooldowns (`0.05–0.30 s`) so rapid fire or mass XP vacuum never clips or saturates.

## 3. Core SFX Catalog (Phase 1 Implementation)

| File | Category | Trigger (Bevy Message / State) | Duration | Cooldown | Volume Scale | Design Notes |
|------|----------|--------------------------------|----------|----------|--------------|--------------|
| `sfx_combat_hit.ogg` | Combat (`SoundBank[0]`) | `HitFeedback` (normal enemy hit) | ~90 ms | `SoundSettings.cooldown` (80 ms) | 1.0x | Punchy mid-low thud + crisp filtered noise transient |
| `sfx_combat_hurt.ogg` | Combat (`SoundBank[1]`) | `HitFeedback` (`player == true`) | ~180 ms | `SoundSettings.cooldown` (80 ms) | 1.25x | Heavy downward sub-drop + gritty crunch for unmistakable danger |
| `sfx_combat_crit.ogg` | Combat (`SoundBank[2]`) | `HitFeedback` (`critical == true`) | ~140 ms | `SoundSettings.cooldown` (80 ms) | 1.15x | Bright metallic ring + sharp snap |
| `sfx_combat_shot.ogg` | Combat | `WeaponFired` | ~65 ms | 75 ms | 0.55x | Tight dry transient pop; subtle so auto-fire stays pleasant |
| `sfx_combat_defeat.ogg` | Combat | `ActorDefeated` (`importance == 0`) | ~120 ms | 60 ms | 0.70x | Soft downward percussive pop |
| `sfx_combat_elite_defeat.ogg` | Combat | `ActorDefeated` (`importance > 0`) | ~320 ms | 200 ms | 1.15x | Deep resonant boom + shimmering decay for elites/boss |
| `sfx_combat_skill.ogg` | Combat | `SkillFeedback` / `AbilityPulse` | ~220 ms | 180 ms | 0.90x | Sweeping energetic whoosh + harmonic chord |
| `sfx_pickup_xp.ogg` | Pickup | `ExperienceCollected` | ~75 ms | 55 ms | 0.65x | Light crystalline upward blip (pitch-friendly for rapid chains) |
| `sfx_pickup_gold.ogg` | Pickup | `GoldCollected` | ~110 ms | 65 ms | 0.75x | Dual-tone metallic coin clink |
| `sfx_pickup_heal.ogg` | Pickup | `HealingCollected` | ~240 ms | 200 ms | 0.90x | Warm ascending triad shimmer |
| `sfx_ui_upgrade.ogg` | Progression | `UpgradeResponse` (`is_ok()`) / `ChooseChest` | ~340 ms | 250 ms | 1.00x | Confident rising arpeggio chime |
| `sfx_state_victory.ogg` | State | Transition -> `GameState::Victory` | ~550 ms | 500 ms | 1.10x | Bright major fanfare chord |
| `sfx_state_defeat.ogg` | State | Transition -> `GameState::GameOver` | ~520 ms | 500 ms | 1.05x | Somber descending minor resolve |

## 4. Architecture & Layering Compliance

- **No changes required to `crates/survivors_core` or `crates/survivors_gameplay`**: All needed messages (`HitFeedback`, `WeaponFired`, `ActorDefeated`, `ExperienceCollected`, `GoldCollected`, `HealingCollected`, `UpgradeResponse`, `SkillFeedback`, `AbilityPulse`, `ChooseChest`) already exist.
- **`apps/deadwatch/Cargo.toml`**: Add `"vorbis"` to Bevy features so `.ogg` files decode natively on macOS/Linux/Windows/WASM.
- **`apps/deadwatch/src/presentation/audio.rs`** (new, `< 200` lines):
  - Loads `SoundBank` slots `[0, 1, 2]` on `Startup` so `survivors_presentation::sound::SoundPlugin` automatically plays real OGG assets instead of sine waves (keeping sine waves intact as a safe fallback if assets are ever missing).
  - Registers `GameAudioPlugin` in `apps/deadwatch/src/presentation.rs` to play bounded, cooldown-gated SFX for weapons, defeats, pickups, skills, upgrades, chests, and victory/defeat state transitions, respecting `SoundSettings.enabled` and `SoundSettings.volume`.
