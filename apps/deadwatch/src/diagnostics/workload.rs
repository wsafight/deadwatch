use bevy::prelude::*;
use survivors_tools::diagnostics::workload::BenchmarkWorkload;

#[derive(Resource, Default)]
pub struct Benchmark(pub Option<BenchmarkWorkload>);
impl Benchmark {
    pub fn parse(value: &str) -> Result<Self, String> {
        let (level, maximum_skills) = value
            .strip_prefix("skills-")
            .map_or((value, false), |level| (level, true));
        let count =
            match level {
                "low" => 300,
                "medium" => 600,
                "high" => 1000,
                _ => return Err(
                    "Benchmark must be low, medium, high, skills-low, skills-medium or skills-high"
                        .into(),
                ),
            };
        Ok(Self(Some(BenchmarkWorkload {
            seed: 4242,
            enemy_budget: count,
            projectile_budget: count,
            duration_seconds: 90.0,
            physical_resolution: [1280, 720],
            maximum_skills,
        })))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn workloads_have_distinct_stable_metadata() {
        let mut ids = std::collections::BTreeSet::new();
        for name in [
            "low",
            "medium",
            "high",
            "skills-low",
            "skills-medium",
            "skills-high",
        ] {
            let workload = Benchmark::parse(name).unwrap().0.unwrap();
            assert!(ids.insert(workload.identity("deadwatch-v2").unwrap()));
            assert_eq!(workload.physical_resolution, [1280, 720]);
            assert_eq!(workload.maximum_skills, name.starts_with("skills-"));
        }
        assert!(Benchmark::parse("unknown").is_err());
    }
}
