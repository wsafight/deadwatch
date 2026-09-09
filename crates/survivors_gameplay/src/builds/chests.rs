use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChestCatalog {
    pub first_delay: f32,
    pub interval: f32,
    pub elite_chance: f32,
    pub spawn_inner: f32,
    pub spawn_outer: f32,
    #[serde(default)]
    pub rare_times: Vec<f32>,
}

impl Default for ChestCatalog {
    fn default() -> Self {
        Self {
            first_delay: 120.0,
            interval: 60.0,
            elite_chance: 0.25,
            spawn_inner: 220.0,
            spawn_outer: 420.0,
            rare_times: vec![360.0, 720.0, 1080.0],
        }
    }
}

impl ChestCatalog {
    pub fn validate(&self) -> Result<(), String> {
        if ![
            self.first_delay,
            self.interval,
            self.elite_chance,
            self.spawn_inner,
            self.spawn_outer,
        ]
        .into_iter()
        .all(f32::is_finite)
            || self.first_delay < 0.0
            || self.interval < 1.0
            || !(0.0..=1.0).contains(&self.elite_chance)
            || self.spawn_inner <= 0.0
            || self.spawn_outer <= self.spawn_inner
            || self.rare_times.len() > 16
            || self.rare_times.iter().any(|t| !t.is_finite() || *t < 0.0)
        {
            return Err("invalid chest catalog".into());
        }
        Ok(())
    }
    pub fn is_rare(&self, elapsed: f32) -> bool {
        self.rare_times
            .iter()
            .any(|t| (elapsed - t).abs() <= self.interval * 0.5)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChestRarity {
    Normal,
    Rare,
}

#[derive(Debug, Clone)]
pub struct ChestClock {
    pub next_at: f32,
    pub spawned: u32,
}

impl ChestClock {
    pub fn new(catalog: &ChestCatalog) -> Self {
        Self {
            next_at: catalog.first_delay,
            spawned: 0,
        }
    }
    pub fn due(&self, elapsed: f32) -> bool {
        elapsed >= self.next_at
    }
    pub fn advance(&mut self, catalog: &ChestCatalog) {
        self.spawned = self.spawned.saturating_add(1);
        self.next_at += catalog.interval;
    }
}
