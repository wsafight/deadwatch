//! Reusable 2D simulation primitives for Bevy hosts, with no renderer or game-state ownership.
//!
//! Default features are empty. Enable `movement`, `random`, `spatial`, `weapons`, `pool`,
//! `combat`, `progression`, `waves`, `loot`, `config`, or `hot-reload` as needed.
//! `loot` includes `random`; `hot-reload` includes `config`. The host owns system ordering,
//! data definitions, presentation, active budgets and configuration application policy.

#[cfg(feature = "collision")]
mod collision;
#[cfg(feature = "combat")]
mod combat;
mod components;
#[cfg(feature = "config")]
mod config;
#[cfg(feature = "combat")]
mod damage;
#[cfg(feature = "effects")]
mod effects;
#[cfg(feature = "flow-navigation")]
mod flow_navigation;
#[cfg(feature = "input")]
mod input;
#[cfg(feature = "metrics")]
mod latency_budget;
#[cfg(feature = "loot")]
mod loot;
#[cfg(feature = "metrics")]
mod metrics;
#[cfg(feature = "movement")]
mod movement;
#[cfg(feature = "navigation")]
mod navigation;
#[cfg(feature = "collision")]
mod obstacle_index;
#[cfg(feature = "collision")]
mod obstacles;
#[cfg(feature = "persistence")]
mod persistence;
#[cfg(feature = "pool")]
mod pool;
#[cfg(feature = "pool")]
mod pool_batch;
#[cfg(feature = "pool")]
pub use pool_batch::*;
#[cfg(feature = "progression")]
mod progression;
#[cfg(feature = "random")]
mod random;
#[cfg(feature = "replay")]
mod replay;
#[cfg(feature = "spatial")]
mod separation;
mod simulation;
mod validation;
pub use validation::*;
#[cfg(feature = "spatial")]
mod spatial;
#[cfg(feature = "stats")]
mod stats;
#[cfg(feature = "waves")]
mod waves;
#[cfg(feature = "weapons")]
mod weapons;

#[cfg(feature = "collision")]
pub use collision::*;
#[cfg(feature = "combat")]
pub use combat::*;
pub use components::*;
#[cfg(feature = "config")]
pub use config::*;
#[cfg(feature = "combat")]
pub use damage::*;
#[cfg(feature = "effects")]
pub use effects::*;
#[cfg(feature = "flow-navigation")]
pub use flow_navigation::*;
#[cfg(feature = "input")]
pub use input::*;
#[cfg(feature = "metrics")]
pub use latency_budget::*;
#[cfg(feature = "loot")]
pub use loot::*;
#[cfg(feature = "metrics")]
pub use metrics::*;
#[cfg(feature = "movement")]
pub use movement::*;
#[cfg(feature = "navigation")]
pub use navigation::*;
#[cfg(feature = "collision")]
pub use obstacle_index::*;
#[cfg(feature = "collision")]
pub use obstacles::*;
#[cfg(feature = "persistence")]
pub use persistence::*;
#[cfg(feature = "pool")]
pub use pool::*;
#[cfg(feature = "progression")]
pub use progression::*;
#[cfg(feature = "random")]
pub use random::*;
#[cfg(feature = "replay")]
pub use replay::*;
#[cfg(feature = "spatial")]
pub use separation::*;
pub use simulation::*;
#[cfg(feature = "spatial")]
pub use spatial::*;
#[cfg(feature = "stats")]
pub use stats::*;
#[cfg(feature = "waves")]
pub use waves::*;
#[cfg(feature = "weapons")]
pub use weapons::*;

use bevy::prelude::*;

pub struct SurvivorsCorePlugin {
    fixed_hz: f64,
}

impl SurvivorsCorePlugin {
    pub fn new(fixed_hz: f64) -> Self {
        assert!(fixed_hz.is_finite() && fixed_hz > 0.0);
        Self { fixed_hz }
    }
}

impl Default for SurvivorsCorePlugin {
    fn default() -> Self {
        Self::new(60.0)
    }
}

impl Plugin for SurvivorsCorePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Time::<Fixed>::from_hz(self.fixed_hz))
            .configure_sets(
                FixedUpdate,
                (
                    SimulationStage::Prepare,
                    SimulationStage::Move,
                    SimulationStage::Index,
                    SimulationStage::Attack,
                    SimulationStage::Resolve,
                    SimulationStage::Cleanup,
                )
                    .chain(),
            );
    }
}

pub mod prelude {
    #[cfg(feature = "random")]
    pub use crate::RunRng;
    #[cfg(feature = "spatial")]
    pub use crate::SpatialHash2d;
    #[cfg(feature = "movement")]
    pub use crate::integrate_velocity;
    #[cfg(feature = "input")]
    pub use crate::{ActionBinding, ActionMap};
    #[cfg(feature = "effects")]
    pub use crate::{ActiveEffect, EffectPulse, EffectSpec, Effects, StackPolicy};
    #[cfg(feature = "combat")]
    pub use crate::{
        Allegiance, DamageApplied, DamageKind, DamageOutcome, DamagePacket, DamageRequest, Defense,
        apply_damage,
    };
    #[cfg(feature = "stats")]
    pub use crate::{Attribute, StatModifier};
    #[cfg(feature = "metrics")]
    pub use crate::{BudgetVerdict, LatencyBudget, Percentiles, SampleWindow};
    #[cfg(feature = "replay")]
    pub use crate::{Checkpoint, CheckpointAction, ReplayCursor, ReplayStep, ReplayTape, checksum};
    pub use crate::{
        Collider, Facing, Health, Lifetime, SurvivorsCorePlugin, Velocity, WorldPosition,
    };
    #[cfg(feature = "collision")]
    pub use crate::{
        CollisionLayers, Obstacle, ObstacleIndex, SweptCircleHit, SweptCircleTarget,
        collect_swept_circle_hits, slide_circle, sweep_circles,
    };
    #[cfg(feature = "config")]
    pub use crate::{
        ConfigData, ConfigStore, RonConfig, RonConfigChanged, RonConfigLoadFailed, RonConfigPlugin,
        RonConfigWatchPlugin, RonConfigWatchSet, parse_config,
    };
    #[cfg(feature = "loot")]
    pub use crate::{DropTable, LootTableError, WeightedTable};
    #[cfg(feature = "progression")]
    pub use crate::{Experience, ExperienceGain, LevelCurve, LevelCurveError};
    #[cfg(feature = "navigation")]
    pub use crate::{FlowField, NavigationGrid};
    #[cfg(feature = "flow-navigation")]
    pub use crate::{FlowNavigation2d, FlowNavigationSettings};
    #[cfg(feature = "persistence")]
    pub use crate::{LoadedSave, SaveSchema, SaveStore, atomic_write};
    #[cfg(feature = "pool")]
    pub use crate::{PoolBatch, PoolStats, prewarm_pool};
    pub use crate::{PreviousPosition, SimulationStage, snapshot_positions, teleport_position};
    #[cfg(feature = "spatial")]
    pub use crate::{SeparationBody, SeparationSettings, SeparationSolver, SeparationWork};
    pub use crate::{ValidationError, validate_range};
    #[cfg(feature = "waves")]
    pub use crate::{WaveCadence, WaveError, WavePhase, WaveSchedule, WaveSnapshot, WaveTimeline};
    #[cfg(feature = "weapons")]
    pub use crate::{WeaponSlot, WeaponSlotError, WeaponSlots};
    #[cfg(feature = "pool")]
    pub use crate::{release_pooled, spawn_pooled, trim_pool};
}
