//! Stable content identities and shared, serializable attribute effects.
use serde::{Deserialize, Serialize};
use std::{borrow::Borrow, fmt, str::FromStr};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ContentId(String);

impl ContentId {
    pub fn new(value: impl Into<String>) -> Result<Self, String> {
        let value = value.into();
        if value.is_empty()
            || value.len() > 128
            || !value
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"_.-".contains(&c))
        {
            return Err("content ID must contain 1..=128 ASCII letters, digits, _, . or -".into());
        }
        Ok(Self(value))
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
impl Borrow<str> for ContentId {
    fn borrow(&self) -> &str {
        &self.0
    }
}
impl fmt::Display for ContentId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}
impl FromStr for ContentId {
    type Err = String;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::new(value)
    }
}
impl TryFrom<String> for ContentId {
    type Error = String;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}
impl From<ContentId> for String {
    fn from(value: ContentId) -> Self {
        value.0
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModifierDefinition {
    pub attribute: ContentId,
    #[serde(default)]
    pub flat: f32,
    #[serde(default)]
    pub percent: f32,
    #[serde(default = "one")]
    pub multiplier: f32,
}
fn one() -> f32 {
    1.0
}
impl ModifierDefinition {
    pub fn validate(&self) -> Result<(), String> {
        if ![self.flat, self.percent, self.multiplier]
            .into_iter()
            .all(f32::is_finite)
            || self.multiplier < 0.0
        {
            return Err(format!("invalid modifier for {}", self.attribute));
        }
        Ok(())
    }
    /// Flat/percentage effects stack additively; multipliers stack multiplicatively.
    pub fn at_rank(&self, rank: u32) -> Result<Self, String> {
        self.validate()?;
        let result = Self {
            attribute: self.attribute.clone(),
            flat: self.flat * rank as f32,
            percent: self.percent * rank as f32,
            multiplier: f64::from(self.multiplier).powf(f64::from(rank)) as f32,
        };
        result.validate()?;
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_ids_reject_paths_and_empty_values() {
        for invalid in ["", "../player", "player name", "a/b"] {
            assert!(ContentId::new(invalid).is_err());
        }
        assert_eq!(
            ContentId::new("actor.runner").unwrap().as_str(),
            "actor.runner"
        );
    }
}
