//! Typedef values as two texts for channels that carry only printable text, such as a Grey Hack print: their numbers,
//! decimal and separated by commas, and their strings, concatenated. Values are written field by field in recorded
//! order:
//!
//! - an integer, a `bool` (0 or 1) or an enumeration member's value is one number;
//! - an `f64` is one number: written as the shortest decimal that reads back as the same double, read in the forms
//!   Grey Hack's `str` prints, including its exponent form, and never `NaN` or infinite;
//! - a struct is its fields;
//! - a list is its count, then its items;
//! - a union value is its variant index, then the variant's fields;
//! - a string is its length in UTF-16 units as a number and its text in the strings;
//! - a unit list (a list of unsigned integers written with [`TermbaseWriter::write_units`]) is its count of units as a
//!   number and its items in the strings as varuints of units, characters U+4000 to U+BFFF carrying 15 bits each: 14-bit
//!   groups, least significant first, each unit but the last with bit 14 set, so values below 16,384 are one unit.
mod codec;
mod error;
mod read;
mod units;
mod values;
mod write;

pub use codec::Termbase;
pub use error::{Error, FieldFailure};
pub use read::reader::TermbaseReader;
pub use typecast_binary::{DecodeFailure, EncodeFailure};
pub use units::Unit;
pub use write::writer::TermbaseWriter;
