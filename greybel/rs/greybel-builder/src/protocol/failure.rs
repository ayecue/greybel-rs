use std::fmt;

use super::BuildFailure;

#[cfg(feature = "program")]
impl BuildFailure {
    /// Creates an `Invalid` build failure containing `message` but no source location.
    pub(crate) fn invalid(message: impl Into<String>) -> Self {
        Self::Invalid {
            message: message.into(),
            location: None,
        }
    }

    /// An `Invalid` build failure for a malformed document URI of a request.
    pub(crate) fn invalid_uri(error: impl std::fmt::Display) -> Self {
        Self::invalid(error.to_string())
    }
}

/// Describes the failure without an `Invalid` failure's location; each host renders locations independently.
impl fmt::Display for BuildFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid { message, .. } | Self::Unreachable { message } => {
                formatter.write_str(message)
            }
            Self::Unavailable => {
                formatter.write_str("Grey Hack is not available in this environment.")
            }
        }
    }
}
