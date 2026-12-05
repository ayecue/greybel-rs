use typecast_binary::{DecodeFailure, EncodeFailure};
use typecast_core::{CodecError, CodecFailure};
use typedef_core::ValidationError;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("a value couldn't be encoded: {0}")]
    Encode(EncodeFailure),
    #[error("a value couldn't be decoded: {0}")]
    Decode(DecodeFailure),
    #[error("a value doesn't meet its requirement: {0:?}")]
    Invalid(ValidationError),
    #[error("{0}")]
    Field(FieldFailure),
    #[error("a value couldn't be encoded: a number isn't finite")]
    NonFinite,
}

/// A number or string that isn't its field's value, such as `spans[12].u is 0.5, not an integer`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{message}")]
pub struct FieldFailure {
    /// The index of the outermost union variant being read.
    pub variant: Option<u32>,
    pub message: String,
}

impl Error {
    /// Records that the failure happened inside union variant `index`.
    #[must_use]
    pub fn with_variant(self, index: u32) -> Self {
        match self {
            Self::Field(failure) => Self::Field(FieldFailure {
                variant: Some(index),
                ..failure
            }),
            error => error,
        }
    }
}

impl From<ValidationError> for Error {
    fn from(error: ValidationError) -> Self {
        Self::Invalid(error)
    }
}

impl CodecError for Error {
    fn into_failure(self) -> CodecFailure {
        match self {
            Self::Encode(EncodeFailure::Unavailable) => CodecFailure::Unavailable,
            Self::Encode(failure) => CodecFailure::Encode(failure.to_string()),
            Self::Decode(failure) => CodecFailure::Decode(failure.to_string()),
            Self::Field(failure) => CodecFailure::Decode(failure.to_string()),
            Self::Invalid(error) => CodecFailure::Invalid(error),
            Self::NonFinite => CodecFailure::Encode(self.to_string()),
        }
    }
}
