//! JSON encoding of typedef values: camelCase fields, absent optional fields, `null` for nullable values, 64-bit
//! integers as strings, bytes as base64, members and variants by name, records as objects. Reads report the path, line
//! and column of a value that fails.

mod codec;
mod envelope;
mod error;
mod read;
mod values;
mod write;

pub use codec::Json;
pub use envelope::newline_envelope::NewlineEnvelope;
pub use error::{DecodeFailure, EncodeFailure, Error, Location};
pub use read::reader::{JsonOffset, JsonReader};
pub use values::key::JsonKey;
pub use values::structs::JsonStruct;
pub use write::writer::JsonWriter;
