use std::fmt;

use super::BuildFailure;

#[cfg(feature = "program")]
impl BuildFailure {
    pub(crate) fn create_invalid(message: impl Into<String>) -> Self {
        Self::Invalid {
            message: message.into(),
            location: None,
        }
    }

    pub(crate) fn from_uri_error(error: impl std::fmt::Display) -> Self {
        Self::create_invalid(error.to_string())
    }
}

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
