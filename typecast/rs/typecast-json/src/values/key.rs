use crate::error::DecodeFailure;

/// A record key read from the text of an object key: a string, or an enumeration member by its text.
pub trait JsonKey: Sized {
    /// # Errors
    ///
    /// Returns the failure of a text that isn't a key of this type.
    fn decode_key(key: &str) -> Result<Self, DecodeFailure>;
}

impl JsonKey for String {
    fn decode_key(key: &str) -> Result<Self, DecodeFailure> {
        Ok(key.to_owned())
    }
}
