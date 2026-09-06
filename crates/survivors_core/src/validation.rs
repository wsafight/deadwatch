use std::{fmt, ops::RangeInclusive};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationError {
    pub field: &'static str,
    pub reason: &'static str,
}
impl ValidationError {
    pub const fn new(field: &'static str, reason: &'static str) -> Self {
        Self { field, reason }
    }
}
impl fmt::Display for ValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.field, self.reason)
    }
}
impl std::error::Error for ValidationError {}

pub fn validate_range(
    field: &'static str,
    value: f32,
    range: RangeInclusive<f32>,
) -> Result<(), ValidationError> {
    if value.is_finite() && range.contains(&value) {
        Ok(())
    } else {
        Err(ValidationError::new(
            field,
            "must be finite and within range",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invalid_numbers_include_the_field_name() {
        for value in [f32::NAN, f32::INFINITY, -1.0, 11.0] {
            assert_eq!(
                validate_range("radius", value, 0.0..=10.0)
                    .unwrap_err()
                    .field,
                "radius"
            );
        }
        assert!(validate_range("radius", 0.0, 0.0..=10.0).is_ok());
    }
}
