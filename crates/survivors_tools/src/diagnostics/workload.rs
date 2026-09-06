use super::CaptureCounters;
use serde::{Deserialize, Serialize};

/// Snapshot load requirements, not a guarantee of occupancy throughout a rolling window.
#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct ActivityFloor {
    pub projectiles: usize,
    pub learned_skills: usize,
    pub particles: usize,
}
impl ActivityFloor {
    pub fn satisfied(self, counters: CaptureCounters) -> bool {
        counters.projectiles >= self.projectiles
            && counters.learned_skills >= self.learned_skills
            && counters.particles >= self.particles
    }
}

/// Reproducible host-defined benchmark inputs. Entity limits are capacities, not occupancy.
#[derive(Debug, Clone, Copy)]
pub struct BenchmarkWorkload {
    pub seed: u64,
    pub enemy_budget: usize,
    pub projectile_budget: usize,
    pub duration_seconds: f32,
    pub physical_resolution: [u32; 2],
    pub maximum_skills: bool,
}
impl BenchmarkWorkload {
    pub fn verify_resolution(self, observed: [u32; 2]) -> Result<(), &'static str> {
        self.validate()?;
        if observed != self.physical_resolution {
            return Err("benchmark physical resolution does not match its workload");
        }
        Ok(())
    }
    pub fn validate(self) -> Result<(), &'static str> {
        if self.enemy_budget == 0
            || self.projectile_budget == 0
            || self.physical_resolution.contains(&0)
            || !self.duration_seconds.is_finite()
            || !(10.0..=3600.0).contains(&self.duration_seconds)
        {
            return Err("invalid benchmark workload");
        }
        Ok(())
    }
    /// Include all knobs in metadata so changed workloads cannot share a baseline.
    pub fn identity(self, host_revision: &str) -> Result<String, &'static str> {
        self.validate()?;
        if host_revision.trim().is_empty() {
            return Err("benchmark requires a host policy revision");
        }
        Ok(format!(
            "{host_revision}:seed={}:enemies={}:projectiles={}:seconds={}:resolution={}x{}:max-skills={}",
            self.seed,
            self.enemy_budget,
            self.projectile_budget,
            self.duration_seconds,
            self.physical_resolution[0],
            self.physical_resolution[1],
            self.maximum_skills,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn activity_requires_actual_observed_counts() {
        let floor = ActivityFloor {
            projectiles: 20,
            learned_skills: 4,
            particles: 200,
        };
        let mut counters = CaptureCounters {
            projectiles: 20,
            learned_skills: 4,
            ..Default::default()
        };
        assert!(!floor.satisfied(counters));
        counters.particles = 200;
        assert!(floor.satisfied(counters));
        assert!(ActivityFloor::default().satisfied(CaptureCounters::default()));
    }
    #[test]
    fn workload_identity_changes_when_any_input_changes() {
        let work = BenchmarkWorkload {
            seed: 42,
            enemy_budget: 300,
            projectile_budget: 100,
            duration_seconds: 90.0,
            physical_resolution: [1280, 720],
            maximum_skills: false,
        };
        let original = work.identity("host-v1").unwrap();
        assert!(work.verify_resolution([1280, 720]).is_ok());
        assert!(work.verify_resolution([1440, 960]).is_err());
        for altered in [
            BenchmarkWorkload { seed: 43, ..work },
            BenchmarkWorkload {
                enemy_budget: 600,
                ..work
            },
            BenchmarkWorkload {
                projectile_budget: 200,
                ..work
            },
            BenchmarkWorkload {
                duration_seconds: 120.0,
                ..work
            },
            BenchmarkWorkload {
                physical_resolution: [1920, 1080],
                ..work
            },
            BenchmarkWorkload {
                maximum_skills: true,
                ..work
            },
        ] {
            assert_ne!(original, altered.identity("host-v1").unwrap());
        }
        assert_ne!(original, work.identity("host-v2").unwrap());
        assert!(
            BenchmarkWorkload {
                duration_seconds: f32::NAN,
                ..work
            }
            .validate()
            .is_err()
        );
    }
}
