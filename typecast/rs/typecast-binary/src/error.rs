use typedef_core::ValidationError;

/// Binary encoding error.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EncodeFailure {
    #[error("a length is too large")]
    LengthOverflow,
    /// The value's variant or member is newer than the minor version written.
    #[error("the version written doesn't declare the value")]
    Unavailable,
}

/// Binary decoding error.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DecodeFailure {
    #[error("unexpected end of input")]
    InputEnd,
    #[error("trailing input")]
    InputRemainder,
    #[error("an integer is too large")]
    IntegerOverflow,
    #[error("an invalid boolean")]
    InvalidBoolean,
    #[error("an invalid character")]
    InvalidCharacter,
    /// Encoded flags include undeclared bits.
    #[error("invalid flags")]
    InvalidFlags,
    #[error("invalid UTF-8")]
    InvalidUtf8,
    /// Input contains a value of a type without values, such as the failure of a request that declares none.
    #[error("a value of a type without values")]
    Uninhabited,
    #[error("no variant {index} of `{name}`")]
    UnknownVariant { index: u32, name: &'static str },
    #[error("no member {value} of `{name}`")]
    UnknownMember { value: u32, name: &'static str },
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("a value couldn't be encoded: {0}")]
    Encode(EncodeFailure),
    #[error("a value couldn't be decoded: {0}")]
    Decode(DecodeFailure),
    #[error("a value doesn't meet its requirement: {0:?}")]
    Invalid(ValidationError),
}

impl Error {
    /// Prepends field `position` to the path of an [`Error::Invalid`].
    #[doc(hidden)]
    #[must_use]
    pub fn prepend_field_position(self, position: usize) -> Self {
        match self {
            Self::Invalid(error) => Self::Invalid(error.prepend_position(position)),
            error => error,
        }
    }
}

impl From<ValidationError> for Error {
    fn from(error: ValidationError) -> Self {
        Self::Invalid(error)
    }
}
