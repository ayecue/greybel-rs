mod binary;
mod json;
mod requirements;

pub use binary::BinaryCodec;
pub use binary::member_builder::{BinaryMemberBuilder, READER_TYPE, WRITER_TYPE};
pub use binary::statements::{
    BinaryStatementBuilder, ENCODE_ERROR, ENCODE_FAILURE, FieldBinding, Side,
};
pub use json::{JSON_READER_TYPE, JSON_WRITER_TYPE, JsonCodec};
pub use requirements::TsRequirementBuilder;

pub const BODY: &str = "body";
