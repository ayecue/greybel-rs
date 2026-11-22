mod error;
mod pattern;
mod validatable;

pub use error::{Requirement, ValidationError};
pub use pattern::Pattern;
pub use validatable::Validatable;

/// The requirements of a declared type's value: its length and pattern, its bounds, its items' requirements, or its
/// entries' key and value requirements.
#[doc(hidden)]
#[derive(Debug, Clone, Copy)]
pub enum Validation {
    Any,
    Length {
        min: u32,
        max: u32,
        pattern: Option<&'static Pattern>,
    },
    Integer {
        min: i128,
        max: i128,
    },
    Float {
        min: f64,
        max: f64,
    },
    Items {
        min: u32,
        max: u32,
        item: &'static Validation,
    },
    Entries {
        min: u32,
        max: u32,
        key: &'static Validation,
        value: &'static Validation,
    },
}

impl Validation {
    /// `requirement` of a value of this validation, with the bound it names.
    #[must_use]
    pub fn describe(&self, requirement: Requirement) -> String {
        let bound = match (*self, requirement) {
            (
                Self::Length { min, .. } | Self::Items { min, .. } | Self::Entries { min, .. },
                Requirement::MinLength,
            ) => min.to_string(),
            (
                Self::Length { max, .. } | Self::Items { max, .. } | Self::Entries { max, .. },
                Requirement::MaxLength,
            ) => max.to_string(),
            (Self::Integer { min, .. }, Requirement::Minimum) => min.to_string(),
            (Self::Integer { max, .. }, Requirement::Maximum) => max.to_string(),
            (Self::Float { min, .. }, Requirement::Minimum) => min.to_string(),
            (Self::Float { max, .. }, Requirement::Maximum) => max.to_string(),
            _ => return requirement.to_string(),
        };

        requirement.describe_bound(bound)
    }

    /// Checks a length of bytes, items or entries against the minimum and maximum.
    ///
    /// # Errors
    ///
    /// Returns an error for a length out of the bounds.
    pub fn verify_length(&self, length: usize) -> Result<(), ValidationError> {
        let (Self::Length { min, max, .. }
        | Self::Items { min, max, .. }
        | Self::Entries { min, max, .. }) = *self
        else {
            return Ok(());
        };

        if length < min as usize {
            return Err(ValidationError::new(Requirement::MinLength));
        }

        if length > max as usize {
            return Err(ValidationError::new(Requirement::MaxLength));
        }

        Ok(())
    }

    /// Checks a length against the maximum only, for a value whose length is still growing.
    ///
    /// # Errors
    ///
    /// Returns an error for a length above the maximum.
    pub fn verify_max_length(&self, length: usize) -> Result<(), ValidationError> {
        match *self {
            Self::Length { max, .. } | Self::Items { max, .. } | Self::Entries { max, .. }
                if length > max as usize =>
            {
                Err(ValidationError::new(Requirement::MaxLength))
            }
            _ => Ok(()),
        }
    }

    /// Checks text bytes against the pattern.
    ///
    /// # Errors
    ///
    /// Returns an error for bytes the pattern doesn't match.
    pub fn verify_pattern(&self, bytes: &[u8]) -> Result<(), ValidationError> {
        match self {
            Self::Length {
                pattern: Some(pattern),
                ..
            } if !pattern.matches(bytes) => Err(ValidationError::new(Requirement::Pattern)),
            _ => Ok(()),
        }
    }

    /// The requirements of each item.
    #[must_use]
    pub fn item(&self) -> &Self {
        match self {
            Self::Items { item, .. } => item,
            _ => &Self::Any,
        }
    }

    /// The requirements of each entry key.
    #[must_use]
    pub fn key(&self) -> &Self {
        match self {
            Self::Entries { key, .. } => key,
            _ => &Self::Any,
        }
    }

    /// The requirements of each entry value.
    #[must_use]
    pub fn value(&self) -> &Self {
        match self {
            Self::Entries { value, .. } => value,
            _ => &Self::Any,
        }
    }

    fn verify_text(&self, text: &str) -> Result<(), ValidationError> {
        self.verify_length(text.len())?;

        self.verify_pattern(text.as_bytes())
    }

    fn verify_integer(&self, value: i128) -> Result<(), ValidationError> {
        match *self {
            Self::Integer { min, .. } if value < min => {
                Err(ValidationError::new(Requirement::Minimum))
            }
            Self::Integer { max, .. } if value > max => {
                Err(ValidationError::new(Requirement::Maximum))
            }
            _ => Ok(()),
        }
    }

    fn verify_float(&self, value: f64) -> Result<(), ValidationError> {
        match *self {
            Self::Float { min, .. } if value.is_nan() || value < min => {
                Err(ValidationError::new(Requirement::Minimum))
            }
            Self::Float { max, .. } if value > max => {
                Err(ValidationError::new(Requirement::Maximum))
            }
            _ => Ok(()),
        }
    }
}
