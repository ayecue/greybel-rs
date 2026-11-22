use std::convert::Infallible;
use std::fmt::Debug;

use typedef_core::{Requirement, ValidationError};

use crate::definition::{self, ErrorCode, Violation};

/// Message encoding error.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EncodeFailure {
    /// Encoding a value of the message failed.
    #[error("{0}")]
    Value(String),
    /// Contains the failed migration error code.
    #[error("{0}")]
    Migration(ErrorCode),
}

/// Message or response decoding error.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DecodeFailure {
    /// Decoding a value of the message failed.
    #[error("{0}")]
    Value(String),
    /// Encountered a message frame while decoding a control frame.
    #[error("a message frame read as a control")]
    MessageAsControl,
    /// Acknowledgement lacks a connection ID.
    #[error("an acknowledgement of no connection")]
    EmptyConnection,
    /// Batch has no slices.
    #[error("a batch of no slices")]
    EmptyBatch,
    /// Input contains an undeclared error code.
    #[error("no error code {0}")]
    UnknownErrorCode(u32),
    /// Response ended without a final event.
    #[error("the response didn't end")]
    ResponseEnd,
    /// Response ended before decoding its start value.
    #[error("the response ended without its start")]
    ResponseStart,
    /// Response item was decoded before the start value.
    #[error("an item of the response came before its start")]
    ResponseItemOrder,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
/// Message exchange error.
pub enum Error<F: Debug = Infallible> {
    #[error("a message couldn't be encoded: {0}")]
    /// Encoding the message failed.
    Encode(EncodeFailure),
    #[error("a message couldn't be decoded: {0}")]
    /// Decoding the message or response failed.
    Decode(DecodeFailure),
    #[error("the message failed: {0:?}")]
    /// Remote peer returned a protocol-declared failure.
    Failure(F),
    #[error("{0}")]
    /// Remote peer rejected the message with an error code.
    Rejection(ErrorCode),
    #[error("{0}")]
    /// Channel closed with an error code.
    ChannelEnd(ErrorCode),
    #[error("a value doesn't meet its requirement: {0:?}")]
    /// Value or frame failed protocol validation.
    Invalid(Violation),
    #[error("the version the peers speak doesn't have it")]
    /// Negotiated protocol version lacks the message or variant.
    Unavailable,
}

impl Error {
    pub(crate) fn of_migration(code: ErrorCode) -> Self {
        match code {
            ErrorCode::UnsupportedVersion => Self::Unavailable,
            code => Self::Encode(EncodeFailure::Migration(code)),
        }
    }

    #[must_use]
    /// Converts the declared failure type to `F`.
    pub fn with_failure<F: Debug>(self) -> Error<F> {
        match self {
            Self::Encode(failure) => Error::Encode(failure),
            Self::Decode(failure) => Error::Decode(failure),
            Self::Failure(never) => match never {},
            Self::Rejection(code) => Error::Rejection(code),
            Self::ChannelEnd(code) => Error::ChannelEnd(code),
            Self::Invalid(violation) => Error::Invalid(violation),
            Self::Unavailable => Error::Unavailable,
        }
    }
}

impl From<typecast_binary::Error> for Error {
    fn from(error: typecast_binary::Error) -> Self {
        Self::from_codec_error(error)
    }
}

impl From<ValidationError> for Error {
    fn from(error: ValidationError) -> Self {
        Self::Invalid(Violation {
            path: error.path,
            requirement: error.requirement.into(),
        })
    }
}

impl From<Requirement> for definition::Requirement {
    fn from(requirement: Requirement) -> Self {
        match requirement {
            Requirement::MinLength => Self::MinLength,
            Requirement::MaxLength => Self::MaxLength,
            Requirement::Minimum => Self::Minimum,
            Requirement::Maximum => Self::Maximum,
            Requirement::Pattern => Self::Pattern,
        }
    }
}
