mod codec;
mod envelope;
mod import_minor_mapping;

pub use codec::error::{CodecError, CodecFailure};
pub use codec::{
    BorrowDecode, Codec, Decode, Encode, NEWEST_MINOR, ValidatedDecode, ValidatedEncode,
};
pub use envelope::error::StreamError;
pub use envelope::{Envelope, RecordSpan};
pub use import_minor_mapping::ImportMinorMapping;
