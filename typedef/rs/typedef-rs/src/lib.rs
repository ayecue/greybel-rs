//! Rust declarations of typedef types: structs, enums and constants with their derives, defaults, validation and
//! tag metadata, generated as tokens for macros and build scripts. Codecs add their implementations through
//! [`RustCodec`]; [`RustMigrationBuilder`] generates the conversions of values between majors; macros read their
//! definitions through [`DefinitionFolder`].

mod codec;
mod declarations;
mod input;
mod migration;
mod type_mapper;

pub use codec::RustCodec;
pub use declarations::metadata::RustMetadata;
pub use declarations::validation::RustValidation;
pub use declarations::{FieldTypeMapper, RustDeclarationBuilder, StructItem};
pub use input::folder::{DefinitionFolder, FolderHistory};
pub use input::imports::ImportModuleTable;
pub use migration::RustMigrationBuilder;
pub use type_mapper::names::{RustDocumentation, RustIdent};
pub use type_mapper::{DeriveSet, RustTypeMapper};
