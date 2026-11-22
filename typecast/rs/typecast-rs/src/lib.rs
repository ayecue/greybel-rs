//! Generates the Rust code of typecast's codecs for typedef declarations, as [`typedef_rs::RustCodec`]s: typecast-core's
//! `Encode`, `Decode` and `ValidatedDecode` for typecast-binary's `Binary` with the `Ref` types that borrow the bytes they
//! were read from, and for typecast-json's `Json`.

mod binary;
mod json;
mod type_mapper;

pub use binary::ref_ident::RefIdent;
pub use binary::{BinaryCodec, FieldsCodec};
pub use json::JsonCodec;
pub use type_mapper::{BinaryTypeMapper, Form};
