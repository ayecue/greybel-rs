use std::fmt::{self, Display, Formatter};

/// Requirement of a declared type that a value violated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Requirement {
    /// Fewer bytes, items or entries than required.
    MinLength,
    /// More bytes, items or entries than allowed.
    MaxLength,
    /// Below the minimum, or not a number.
    Minimum,
    /// Above the maximum.
    Maximum,
    /// Doesn't match the pattern.
    Pattern,
}

/// A value that violates a requirement of its declared type, and where it is.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{requirement} at {path:?}")]
pub struct ValidationError {
    /// Value location: each field index within its container, list item index or record entry index, from outermost to
    /// innermost. Empty for the validated value itself.
    pub path: Vec<u32>,
    /// The violated requirement.
    pub requirement: Requirement,
}

impl ValidationError {
    /// The error of the validated value itself.
    #[must_use]
    pub fn new(requirement: Requirement) -> Self {
        Self {
            path: Vec::new(),
            requirement,
        }
    }

    /// The error of the value at `position` of its container: a field index, list item index or record entry index.
    #[must_use]
    pub fn prepend_position(mut self, position: usize) -> Self {
        self.path
            .insert(0, u32::try_from(position).unwrap_or(u32::MAX));

        self
    }
}

impl Requirement {
    /// The requirement with the minimum or maximum `bound` it names, such as "below the minimum of 1000".
    #[must_use]
    pub fn describe_bound(self, bound: impl Display) -> String {
        match self {
            Self::MinLength => format!("fewer bytes, items or entries than the {bound} required"),
            Self::MaxLength => format!("more bytes, items or entries than the {bound} allowed"),
            Self::Minimum => format!("below the minimum of {bound}"),
            Self::Maximum => format!("above the maximum of {bound}"),
            Self::Pattern => self.to_string(),
        }
    }
}

impl Display for Requirement {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::MinLength => "fewer bytes, items or entries than required",
            Self::MaxLength => "more bytes, items or entries than allowed",
            Self::Minimum => "below the minimum",
            Self::Maximum => "above the maximum",
            Self::Pattern => "doesn't match the pattern",
        })
    }
}
