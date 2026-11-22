//! Binary encoding of typedef values: positional fields after their flags, varints, and reads borrowing their input.

mod codec;
mod encoding;
mod envelope;
mod error;
mod read;
mod values;
mod write;

pub use codec::Binary;
pub use encoding::varint::{CONTINUATION, PAYLOAD, Varuint};
pub use envelope::length_envelope::LengthEnvelope;
pub use error::{DecodeFailure, EncodeFailure, Error};
pub use read::reader::BinaryReader;
pub use write::writer::BinaryWriter;
