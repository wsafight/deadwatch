use bevy::prelude::*;
use serde::Deserialize;

use super::EnemyKind;

const DEFAULT_GAMEPLAY_CONFIG: &str = include_str!("defaults/gameplay.ron");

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
    pub spatial_cell_size: f32,
    pub run_seed: u64,
}

#[derive(Debug, PartialEq, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
#[derive(serde::Serialize)]
pub struct PickupBudgetConfig {
    pub gems: usize,
    pub healing: usize,
    pub lifetime: f32,
}

impl Default for PickupBudgetConfig {
    fn default() -> Self {
        Self {
            gems: 1024,
            healing: 64,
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

#[derive(Debug, PartialEq, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
#[derive(serde::Serialize)]
pub struct PlayerConfig {
    pub speed: f32,
    pub radius: f32,
    pub health: f32,
    pub contact_invulnerability: f32,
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
    10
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
    pub health_growth_per_second: f32,
    pub recycle_distance: f32,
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

impl Default for GameplayConfig {
    fn default() -> Self {
        survivors_core::parse_config(DEFAULT_GAMEPLAY_CONFIG.as_bytes())
            .expect("bundled defaults/gameplay.ron must be valid")
    }
}

impl GameplayConfig {
    pub fn enemy(&self, kind: EnemyKind) -> &EnemyArchetypeConfig {
        match kind {
            EnemyKind::Walker => &self.enemies.walker,
            EnemyKind::Brute => &self.enemies.brute,
            EnemyKind::Hunter => &self.enemies.hunter,
        }
    }

    pub fn spawn_interval(&self, elapsed: f32) -> f32 {
        (self.spawning.interval_start - elapsed * self.spawning.interval_decay_per_second)
            .clamp(self.spawning.minimum_interval, self.spawning.interval_start)
    }

    pub fn spawn_batch(&self, elapsed: f32) -> usize {
        ((elapsed / self.spawning.batch_growth_seconds) as usize)
            .saturating_add(1)
            .min(self.spawning.maximum_batch)
    }

    pub fn max_enemy_radius(&self) -> f32 {
        let max_scale = self
            .enemies
            .walker
            .scale
            .max(self.enemies.brute.scale)
            .max(self.enemies.hunter.scale);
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

        assert_eq!(config.spawn_batch(0.0), 1);
        assert_eq!(config.spawn_batch(500.0), 4);
        assert!((config.spawn_interval(500.0) - 0.16).abs() < f32::EPSILON);
    }
}
