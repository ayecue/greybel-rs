//! The contracts typecast's codecs share: the codec of a raw form of values with its encoding traits, how a codec
//! frames the records of a byte stream, and the errors of both.

mod codec;
mod envelope;

pub use codec::error::{CodecError, CodecFailure};
pub use codec::{
    BorrowDecode, Codec, Decode, Encode, NEWEST_MINOR, ValidatedDecode, ValidatedEncode,
};
pub use envelope::error::StreamError;
pub use envelope::{Envelope, RecordSpan};
