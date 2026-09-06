#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StackPolicy {
    Refresh,
    Extend,
    Stack,
}

#[derive(Debug, Clone)]
pub struct EffectSpec<K> {
    pub kind: K,
    pub duration: f32,
    pub period: Option<f32>,
    pub maximum_stacks: u32,
    pub policy: StackPolicy,
}

impl<K> EffectSpec<K> {
    pub fn validate(&self) -> Result<(), &'static str> {
        if !self.duration.is_finite()
            || self.duration <= 0.0
            || self.maximum_stacks == 0
            || self.period.is_some_and(|p| !p.is_finite() || p <= 0.0)
        {
            return Err("invalid effect definition");
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct ActiveEffect<K> {
    pub kind: K,
    remaining: f64,
    period: Option<f64>,
    phase: f64,
    stacks: u32,
}
impl<K> ActiveEffect<K> {
    pub fn remaining(&self) -> f64 {
        self.remaining
    }
    pub fn stacks(&self) -> u32 {
        self.stacks
    }
}

#[derive(Debug, Clone, Copy)]
pub struct EffectPulse<K> {
    pub kind: K,
    pub count: u32,
    pub stacks: u32,
}

#[derive(Debug, Clone)]
pub struct Effects<K> {
    entries: Vec<ActiveEffect<K>>,
}
impl<K> Default for Effects<K> {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
        }
    }
}

impl<K: PartialEq + Copy> Effects<K> {
    pub fn apply(&mut self, spec: EffectSpec<K>) -> Result<(), &'static str> {
        spec.validate()?;
        if let Some(active) = self.entries.iter_mut().find(|e| e.kind == spec.kind) {
            active.stacks = active.stacks.min(spec.maximum_stacks);
            match spec.policy {
                StackPolicy::Extend => {
                    active.remaining =
                        (active.remaining + f64::from(spec.duration)).min(f64::from(f32::MAX))
                }
                StackPolicy::Refresh => active.remaining = f64::from(spec.duration),
                StackPolicy::Stack => {
                    active.remaining = f64::from(spec.duration);
                    active.stacks = active.stacks.saturating_add(1).min(spec.maximum_stacks);
                }
            }
            let period = spec.period.map(f64::from);
            if active.period != period {
                active.period = period;
                active.phase = 0.0;
            }
        } else {
            self.entries.push(ActiveEffect {
                kind: spec.kind,
                remaining: f64::from(spec.duration),
                period: spec.period.map(f64::from),
                phase: 0.0,
                stacks: 1,
            });
        }
        Ok(())
    }
    pub fn get(&self, kind: K) -> Option<&ActiveEffect<K>> {
        self.entries.iter().find(|e| e.kind == kind)
    }
    pub fn remove(&mut self, kind: K) {
        self.entries.retain(|e| e.kind != kind);
    }
    pub fn clear(&mut self) {
        self.entries.clear();
    }
    /// Pulses are batched, not emitted in an unbounded per-period loop. Expiry includes its last pulse.
    pub fn tick(&mut self, delta: f32, output: &mut Vec<EffectPulse<K>>) {
        output.clear();
        if !delta.is_finite() || delta <= 0.0 {
            return;
        }
        for active in &mut self.entries {
            let step = f64::from(delta).min(active.remaining);
            active.remaining -= step;
            if let Some(period) = active.period {
                active.phase += step;
                let count = (active.phase / period).floor();
                active.phase = active.phase.rem_euclid(period);
                if count >= 1.0 {
                    output.push(EffectPulse {
                        kind: active.kind,
                        count: count.min(f64::from(u32::MAX)) as u32,
                        stacks: active.stacks,
                    });
                }
            }
        }
        self.entries.retain(|e| e.remaining > 0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stacking_refresh_and_expiry_are_bounded() {
        let mut effects = Effects::default();
        let spec = EffectSpec {
            kind: 1,
            duration: 2.0,
            period: Some(0.5),
            maximum_stacks: 2,
            policy: StackPolicy::Stack,
        };
        for _ in 0..3 {
            effects.apply(spec.clone()).unwrap();
        }
        let mut pulses = Vec::new();
        effects.tick(3.0, &mut pulses);
        assert_eq!(pulses[0].count, 4);
        assert_eq!(pulses[0].stacks, 2);
        assert!(effects.get(1).is_none());
    }
}
