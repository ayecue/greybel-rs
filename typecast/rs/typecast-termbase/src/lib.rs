//! Typedef values as text whose units are characters U+4000 to U+BFFF, each carrying 15 bits, for channels that
//! carry only printable text, such as a Grey Hack print. Values follow the binary codec's layout in 15-bit units:
//!
//! - the presence and Boolean bits of a block of fields pack 15 per unit, where the binary codec packs 8 per byte;
//! - a byte-sized value (`bool`, `u8`, `i8` as its two's-complement byte, a byte of `bytes`) is one unit;
//! - a varuint is 14-bit groups, least significant first, each unit but the last with bit 14 set, so values below
//!   16,384 are one unit; signed integers are zigzagged first;
//! - `f32` and fixed 32-bit values are their bits in 3 units (15, 15 and 2 bits, low first), `f64` and fixed 64-bit
//!   values in 5;
//! - a string is its length in UTF-16 units as a varuint, then its text unchanged.
//!
//! Lists, maps, options, structs, unions and enumerations follow the binary codec.
mod codec;
mod read;
mod units;
mod values;
mod write;

pub use codec::Termbase;
pub use read::reader::TermbaseReader;
pub use typecast_binary::{DecodeFailure, EncodeFailure, Error};
pub use units::Unit;
pub use write::writer::TermbaseWriter;
