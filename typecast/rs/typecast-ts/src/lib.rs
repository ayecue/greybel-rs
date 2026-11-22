//! Generates the TypeScript code of typecast's codecs for typedef declarations, as [`typedef_ts::TsCodec`]s: the `write`
//! and static `read` members of typecast-binary's encoding, and the `writeJson` and static `readJson` members of
//! typecast-json's.

mod binary;
mod json;
mod requirements;

pub use binary::BinaryCodec;
pub use binary::member_builder::{BinaryMemberBuilder, READER_TYPE, WRITER_TYPE};
pub use binary::statements::{
    BinaryStatementBuilder, ENCODE_ERROR, ENCODE_FAILURE, ReadField, Side,
};
pub use json::{JSON_READER_TYPE, JSON_WRITER_TYPE, JsonCodec};
pub use requirements::TsRequirementBuilder;

/// The local a class's `write` binds its body to.
pub const BODY: &str = "body";
