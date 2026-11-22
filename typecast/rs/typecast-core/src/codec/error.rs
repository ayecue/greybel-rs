use typedef_core::ValidationError;

/// What a codec error means to a protocol, whatever the codec.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CodecFailure {
    Encode(String),
    /// The value's variant or member is newer than the minor written.
    Unavailable,
    Decode(String),
    Invalid(ValidationError),
}

pub trait CodecError: std::error::Error + From<ValidationError> + 'static {
    fn into_failure(self) -> CodecFailure;
}
