//! typedef's type language: the structs, unions, enumerations, constants and tags of `.schema` files, and of the
//! languages built on it such as duplex protocols, parsed and checked into a [`Schema`].

mod check;
mod error;
mod library;
mod migration;
mod model;
mod names;
mod pattern;
mod syntax;
mod versions;

pub use check::{NameCase, NameTable, ReservedName, SchemaCheck};
pub use error::DefinitionError;
pub use library::SchemaLibrary;
pub use migration::{Direction, FieldAlignment, Rewrite, TypeConversion, TypeMigration};
pub use model::{
    Constant, DocumentationRef, ExtensionPlace, Field, FieldId, Import, JSON_NAME_TAG,
    KEBAB_CASE_TAG, LOWER_CASE_TAG, Length, Literal, LiteralError, Member, MemberId, NumberKind,
    OVERLAY_SUFFIX, OVERLAY_TAG, OverlayChange, Payload, Range, Renamable, RequirementTable,
    Schema, Span, StringRequirementContainer, Tag, TagDeclaration, TagList, TagPlace,
    TypeDeclaration, TypeKind, TypeOrigin, TypeRef, TypeShape, Value, Variant, VariantId,
};
pub use names::Name;
pub use pattern::{PatternError, PatternTable};
pub use syntax::{FieldHead, SchemaParser, Token, TokenKind};
pub use versions::{
    AdditionTable, ComparisonMode, DefinitionVersion, FingerprintTable, FolderFailure,
    MinorVersionTable, NameFingerprint, ReleaseFingerprint, TypeComparison, TypeFingerprint,
    Version, VersionHistory, VersionedDefinition, VersionsError,
};
