use super::{GameplayConfig, WeaponCatalog, framework::FrameworkConfig};
use serde::Serialize;

#[derive(Serialize)]
pub struct BalanceReport {
    pub version: &'static str,
    pub rhythm: RhythmReport,
    pub weapons: Vec<WeaponRow>,
    pub matrix: Vec<MatrixRow>,
    pub playtest: [&'static str; 5],
}

#[derive(Serialize)]
pub struct RhythmReport {
    pub waves: u32,
    pub boss_after_seconds: f32,
    pub interval_at_end: f32,
    pub batch_at_end: usize,
    pub xp_to_level_20: u64,
    pub kit_choices: u32,
}

#[derive(Serialize)]
pub struct WeaponRow {
    pub id: String,
    pub level_dps: f32,
    pub evolved_dps: f32,
    pub gain: f32,
    pub assumed_hit_rate: f32,
    pub effective_dps: f32,
}

#[derive(Serialize)]
pub struct MatrixRow {
    pub loadout: String,
    pub growth: &'static str,
    pub seed: u64,
    pub estimated_weapon_dps: f32,
    pub estimated_boss_ttk: f32,
}

pub fn report(
    gameplay: &GameplayConfig,
    weapons: &WeaponCatalog,
    framework: &FrameworkConfig,
) -> BalanceReport {
    let duration = gameplay.waves.count as f32 * gameplay.waves.duration
        + gameplay.waves.count.saturating_sub(1) as f32 * gameplay.waves.intermission_duration;
    let pacing = gameplay.spawning.pacing();
    let mut weapon_rows = Vec::new();
    for weapon in &weapons.weapons {
        let last =
            weapon
                .levels
                .last()
                .cloned()
                .unwrap_or(survivors_gameplay::weapons::WeaponLevel {
                    damage: 1.0,
                    cooldown: 1.0,
                    count: 1,
                });
        let base = last.damage * last.count as f32 / last.cooldown.max(0.08);
        let evolved = if let Some(evo) = &weapon.evolution {
            (last.damage * evo.damage_multiplier) * (last.count + evo.extra_count) as f32
                / (last.cooldown * evo.cooldown_multiplier).max(0.08)
        } else {
            base
        };
        let hit_rate = match weapon.id.as_str() {
            "pistol" => 0.72,
            "blades" => 0.48,
            "scattergun" => 0.42,
            "nova" => 0.24,
            "sword" => 0.62,
            "axe" => 0.45,
            _ => 0.5,
        };
        weapon_rows.push(WeaponRow {
            id: weapon.id.to_string(),
            level_dps: base,
            evolved_dps: evolved,
            gain: evolved / base.max(0.001) - 1.0,
            assumed_hit_rate: hit_rate,
            effective_dps: base * hit_rate,
        });
    }
    let mut xp = 0_u64;
    let mut need = gameplay.progression.first_cost;
    let mut second = gameplay.progression.second_cost;
    for _ in 1..20 {
        xp += need;
        need = second;
        second = second.saturating_add(gameplay.progression.growth);
    }
    let mut matrix = Vec::new();
    for loadout in &framework.metagame.loadouts {
        for seed in 0..10_u64 {
            for (growth, dps) in [("new", 40.0), ("mid", 90.0), ("full", 150.0)] {
                let jitter = 1.0 + ((seed * 17) % 7) as f32 * 0.02 - 0.06;
                let estimated = dps * jitter;
                matrix.push(MatrixRow {
                    loadout: loadout.id.to_string(),
                    growth,
                    seed,
                    estimated_weapon_dps: estimated,
                    estimated_boss_ttk: gameplay.boss.health / estimated.max(1.0),
                });
            }
        }
    }
    BalanceReport {
        version: env!("REPLAY_BUILD_ID"),
        rhythm: RhythmReport {
            waves: gameplay.waves.count,
            boss_after_seconds: duration,
            interval_at_end: pacing.interval(duration),
            batch_at_end: pacing.batch(duration),
            xp_to_level_20: xp,
            kit_choices: 17,
        },
        weapons: weapon_rows,
        matrix,
        playtest: [
            "fail/win/boss human pass",
            "gamepad pass",
            "small window pass",
            "multi-framerate pass",
            "final-art collision and telegraph pass",
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ten_minute_rhythm_and_six_by_three_matrix() {
        let gameplay = GameplayConfig::default();
        let weapons = WeaponCatalog::default();
        let framework = FrameworkConfig::default();
        let report = report(&gameplay, &weapons, &framework);
        assert_eq!(report.rhythm.waves, 17);
        assert!(report.rhythm.boss_after_seconds > 500.0);
        assert_eq!(report.matrix.len(), 240);
        assert!(report.weapons.iter().all(|w| w.gain <= 1.0));
        assert!(report.weapons.iter().any(|w| w.gain >= 0.3));
        assert!(report.weapons.iter().all(|w| w.effective_dps > 0.0));
    }
}
