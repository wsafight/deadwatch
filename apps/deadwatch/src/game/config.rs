use bevy::prelude::*;
use serde::Deserialize;

use super::EnemyKind;

const DEFAULT_GAMEPLAY_CONFIG: &str = include_str!("../../assets/config/gameplay.ron");

#[derive(Resource, TypePath, Debug, PartialEq, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
#[derive(serde::Serialize)]
pub struct GameplayConfig {
    pub player: PlayerConfig,
    #[serde(default)]
    pub progression: ProgressionConfig,
    pub pickup: PickupConfig,
    #[serde(default)]
    pub pickup_budget: PickupBudgetConfig,
    pub waves: WaveConfig,
    pub spawning: SpawningConfig,
    pub enemies: EnemyRosterConfig,
    #[serde(default)]
    pub boss: BossConfig,
    pub spatial_cell_size: f32,
    pub run_seed: u64,
}

#[derive(Debug, PartialEq, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
#[derive(serde::Serialize)]
pub struct PickupBudgetConfig {
    pub gems: usize,
    pub healing: usize,
    #[serde(default = "default_gold_budget")]
    pub golds: usize,
    pub lifetime: f32,
}

impl Default for PickupBudgetConfig {
    fn default() -> Self {
        Self {
            gems: 1024,
            healing: 64,
            golds: 1024,
            lifetime: 90.0,
        }
    }
}

#[derive(Debug, PartialEq, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
#[derive(serde::Serialize)]
pub struct ProgressionConfig {
    pub first_cost: u64,
    pub second_cost: u64,
    pub growth: u64,
    pub maximum_level: u32,
}

impl Default for ProgressionConfig {
    fn default() -> Self {
        Self {
            first_cost: 30,
            second_cost: 48,
            growth: 12,
            maximum_level: 1_000_000,
        }
    }
}

impl ProgressionConfig {
    pub fn curve(&self) -> Result<survivors_core::LevelCurve, survivors_core::LevelCurveError> {
        survivors_core::LevelCurve::linear(
            self.first_cost,
            self.second_cost,
            self.growth,
            self.maximum_level,
        )
    }
}

impl WaveConfig {
    pub fn schedule(&self) -> Result<survivors_core::WaveSchedule, survivors_core::WaveError> {
        survivors_core::WaveSchedule::new(
            f64::from(self.duration),
            f64::from(self.intermission_duration),
            Some(self.count),
        )
    }
    pub fn elite_cadence(&self) -> Result<survivors_core::WaveCadence, survivors_core::WaveError> {
        survivors_core::WaveCadence::new(self.elite_first_wave, self.elite_every_waves)
    }
}

#[derive(Debug, PartialEq, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
#[derive(serde::Serialize)]
pub struct PlayerConfig {
    pub speed: f32,
    pub radius: f32,
    pub health: f32,
    pub contact_invulnerability: f32,
    #[serde(default = "default_dodge_charges")]
    pub dodge_charges: u32,
    #[serde(default = "default_dodge_recharge")]
    pub dodge_recharge: f32,
    #[serde(default = "default_dodge_distance")]
    pub dodge_distance: f32,
    #[serde(default = "default_overdrive_hit_threshold")]
    pub overdrive_hit_threshold: f32,
}

#[derive(Debug, PartialEq, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
#[derive(serde::Serialize)]
pub struct PickupConfig {
    pub collect_radius: f32,
    pub magnet_radius: f32,
    pub gem_speed: f32,
    pub heal_drop_frequency: u64,
    pub heal_amount: f32,
    pub heal_collect_radius: f32,
    pub recycle_distance: f32,
}

#[derive(Debug, PartialEq, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
#[derive(serde::Serialize)]
pub struct WaveConfig {
    #[serde(default = "default_wave_count")]
    pub count: u32,
    pub duration: f32,
    pub intermission_duration: f32,
    pub elite_first_wave: u32,
    pub elite_every_waves: u32,
    pub elite_health_multiplier: f32,
    pub elite_speed_multiplier: f32,
    pub elite_damage_multiplier: f32,
    pub elite_experience_multiplier: f32,
    pub elite_scale_multiplier: f32,
}

fn default_wave_count() -> u32 {
    17
}
fn default_gold_budget() -> usize {
    1024
}
fn default_dodge_charges() -> u32 {
    1
}
fn default_dodge_recharge() -> f32 {
    5.5
}
fn default_dodge_distance() -> f32 {
    165.0
}
fn default_overdrive_hit_threshold() -> f32 {
    40.0
}
fn default_ranged_start() -> f32 {
    90.0
}
fn default_ranged_frequency() -> u64 {
    11
}
fn default_exploder_start() -> f32 {
    150.0
}
fn default_exploder_frequency() -> u64 {
    13
}

#[derive(Debug, PartialEq, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
#[derive(serde::Serialize)]
pub struct SpawningConfig {
    pub max_enemies: usize,
    pub spawn_distance: f32,
    pub distance_wobble: f32,
    pub initial_delay: f32,
    pub interval_start: f32,
    pub interval_decay_per_second: f32,
    pub minimum_interval: f32,
    pub batch_growth_seconds: f32,
    pub maximum_batch: usize,
    pub brute_start_seconds: f32,
    pub brute_frequency: u64,
    pub hunter_start_seconds: f32,
    pub hunter_frequency: u64,
    #[serde(default = "default_ranged_start")]
    pub ranged_start_seconds: f32,
    #[serde(default = "default_ranged_frequency")]
    pub ranged_frequency: u64,
    #[serde(default = "default_exploder_start")]
    pub exploder_start_seconds: f32,
    #[serde(default = "default_exploder_frequency")]
    pub exploder_frequency: u64,
    pub health_growth_per_second: f32,
    pub recycle_distance: f32,
}

impl SpawningConfig {
    pub fn pacing(&self) -> survivors_gameplay::director::SpawnPacing {
        survivors_gameplay::director::SpawnPacing {
            active_limit: self.max_enemies,
            initial_delay: self.initial_delay,
            interval_start: self.interval_start,
            interval_decay_per_second: self.interval_decay_per_second,
            minimum_interval: self.minimum_interval,
            batch_growth_seconds: self.batch_growth_seconds,
            maximum_batch: self.maximum_batch,
        }
    }
}

#[derive(Debug, PartialEq, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
#[derive(serde::Serialize)]
pub struct EnemyRosterConfig {
    pub base_radius: f32,
    pub separation_padding: f32,
    pub separation_strength: f32,
    pub maximum_separation_step: f32,
    pub walker: EnemyArchetypeConfig,
    pub brute: EnemyArchetypeConfig,
    pub hunter: EnemyArchetypeConfig,
    #[serde(default)]
    pub ranged: EnemyArchetypeConfig,
    #[serde(default)]
    pub exploder: EnemyArchetypeConfig,
}

#[derive(Debug, PartialEq, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
#[derive(serde::Serialize)]
pub struct EnemyArchetypeConfig {
    pub health: f32,
    pub speed: f32,
    pub speed_growth_per_second: f32,
    pub contact_damage: f32,
    pub experience: u32,
    pub scale: f32,
}

impl Default for EnemyArchetypeConfig {
    fn default() -> Self {
        Self {
            health: 28.0,
            speed: 70.0,
            speed_growth_per_second: 0.08,
            contact_damage: 10.0,
            experience: 10,
            scale: 1.0,
        }
    }
}

#[derive(Debug, PartialEq, Clone, Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct BossConfig {
    pub health: f32,
    pub armor: f32,
    pub contact_damage: f32,
    pub speed: f32,
    pub phase2: f32,
    pub phase3: f32,
}

impl Default for BossConfig {
    fn default() -> Self {
        Self {
            health: 4000.0,
            armor: 32.0,
            contact_damage: 22.0,
            speed: 55.0,
            phase2: 0.60,
            phase3: 0.30,
        }
    }
}

impl Default for GameplayConfig {
    fn default() -> Self {
        survivors_core::parse_config(DEFAULT_GAMEPLAY_CONFIG.as_bytes())
            .expect("bundled config/gameplay.ron must be valid")
    }
}

impl GameplayConfig {
    pub fn enemy(&self, kind: EnemyKind) -> &EnemyArchetypeConfig {
        match kind {
            EnemyKind::Walker => &self.enemies.walker,
            EnemyKind::Brute => &self.enemies.brute,
            EnemyKind::Hunter => &self.enemies.hunter,
            EnemyKind::Ranged => &self.enemies.ranged,
            EnemyKind::Exploder => &self.enemies.exploder,
        }
    }

    pub fn max_enemy_radius(&self) -> f32 {
        let max_scale = self
            .enemies
            .walker
            .scale
            .max(self.enemies.brute.scale)
            .max(self.enemies.hunter.scale)
            .max(self.enemies.ranged.scale)
            .max(self.enemies.exploder.scale);
        (self.enemies.base_radius * max_scale * self.waves.elite_scale_multiplier)
            .max(self.enemies.base_radius * 3.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_gameplay_config_is_valid() {
        let config = GameplayConfig::default();

        assert!(config.player.health > 0.0);
        let catalog = crate::game::WeaponCatalog::default();
        assert!(catalog.validate().is_ok());
        assert!(config.spatial_cell_size > 0.0);
        assert!(config.max_enemy_radius() >= config.enemies.base_radius * 3.0);
    }

    #[test]
    fn difficulty_is_bounded() {
        let config = GameplayConfig::default();

        let pacing = config.spawning.pacing();
        assert_eq!(pacing.batch(0.0), 1);
        assert_eq!(pacing.batch(500.0), config.spawning.maximum_batch);
        assert!((pacing.interval(500.0) - config.spawning.minimum_interval).abs() < 0.001);
    }
}
