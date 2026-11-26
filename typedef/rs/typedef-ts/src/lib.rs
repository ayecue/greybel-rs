//! TypeScript declarations of typedef types: classes for structs and union variants, enums with namespaces for
//! enumerations, and constants, with their field interfaces, defaults and tag tables, built as an oxc AST. Codecs add
//! their members through [`TsCodec`]; [`TsMigrationBuilder`] generates the conversions of values between majors.

mod ast;
mod codec;
mod declarations;
mod imports;
mod migration;
mod type_mapper;

pub use ast::{
    EnumMember, Import, InterfaceProperty, ModifierContainer, Parameter, Ts, TypeParameter,
};
pub use codec::TsCodec;
pub use declarations::metadata::{FIELD_TAGS_TYPE, MEMBER_TAGS_TYPE, TAG_TYPE, TsMetadata};
pub use declarations::{BODY_KEY, TsDeclarationBuilder, TsFieldMemberBuilder, VALUE_PROPERTY};
pub use imports::TsImportTable;
pub use migration::TsMigrationBuilder;
pub use type_mapper::TsTypeMapper;
pub use type_mapper::names::TsName;
