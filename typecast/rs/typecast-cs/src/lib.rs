mod binary;
mod json;
mod requirements;

pub use binary::BinaryCodec;
pub use binary::statements::{BinaryStatementBuilder, Property};
pub use json::{JSON_READER_PARAMETER, JSON_WRITER_PARAMETER, JsonCodec};
pub use requirements::CsRequirementBuilder;

pub const WRITER_PARAMETER: &str = "global::Typecast.Binary.Write.BinaryWriter writer";
pub const READER_PARAMETER: &str = "global::Typecast.Binary.Read.BinaryReader reader";
