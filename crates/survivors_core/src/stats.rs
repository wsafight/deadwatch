use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy)]
pub struct StatModifier {
    pub flat: f32,
    pub percent: f32,
    pub multiplier: f32,
}

impl Default for StatModifier {
    fn default() -> Self {
        Self {
            flat: 0.0,
            percent: 0.0,
            multiplier: 1.0,
        }
    }
}

/// Stable source IDs replace their own modifier. Recalculation occurs only on mutation.
#[derive(Debug, Clone)]
pub struct Attribute {
    base: f32,
    min: f32,
    max: f32,
    value: f32,
    modifiers: BTreeMap<u64, StatModifier>,
}

impl Attribute {
    pub fn new(base: f32, min: f32, max: f32) -> Result<Self, &'static str> {
        if ![base, min, max].into_iter().all(f32::is_finite) || min > max {
            return Err("invalid attribute bounds");
        }
        Ok(Self {
            base,
            min,
            max,
            value: base.clamp(min, max),
            modifiers: BTreeMap::new(),
        })
    }
    pub fn base(&self) -> f32 {
        self.base
    }
    pub fn value(&self) -> f32 {
        self.value
    }
    pub fn set_base(&mut self, base: f32) -> Result<(), &'static str> {
        if !base.is_finite() {
            return Err("nonfinite base");
        }
        self.base = base;
        self.recalculate();
        Ok(())
    }
    pub fn set(&mut self, source: u64, modifier: StatModifier) -> Result<(), &'static str> {
        if ![modifier.flat, modifier.percent, modifier.multiplier]
            .into_iter()
            .all(f32::is_finite)
            || modifier.multiplier < 0.0
        {
            return Err("invalid modifier");
        }
        self.modifiers.insert(source, modifier);
        self.recalculate();
        Ok(())
    }
    pub fn remove(&mut self, source: u64) {
        self.modifiers.remove(&source);
        self.recalculate();
    }
    pub fn remove_from(&mut self, min_source: u64) {
        let count = self.modifiers.len();
        self.modifiers.retain(|source, _| *source < min_source);
        if self.modifiers.len() != count {
            self.recalculate();
        }
    }
    fn recalculate(&mut self) {
        let (mut flat, mut percent, mut multiplier) = (0.0_f64, 0.0_f64, 1.0_f64);
        for modifier in self.modifiers.values() {
            flat += f64::from(modifier.flat);
            percent += f64::from(modifier.percent);
            multiplier *= f64::from(modifier.multiplier);
        }
        let value = (f64::from(self.base) + flat) * (1.0 + percent).max(0.0);
        let value = if value == 0.0 || multiplier == 0.0 {
            0.0
        } else {
            value * multiplier
        };
        self.value = if value.is_nan() {
            self.base.clamp(self.min, self.max)
        } else {
            value.clamp(f64::from(self.min), f64::from(self.max)) as f32
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn modifiers_have_defined_order_and_replace_by_source() {
        let mut stat = Attribute::new(100.0, 0.0, 1000.0).unwrap();
        stat.set(
            1,
            StatModifier {
                flat: 20.0,
                percent: 0.5,
                multiplier: 2.0,
            },
        )
        .unwrap();
        assert_eq!(stat.value(), 360.0);
        stat.set(1, StatModifier::default()).unwrap();
        assert_eq!(stat.value(), 100.0);
        assert!(stat.set_base(f32::NAN).is_err());
        stat.remove(1);
    }
}
