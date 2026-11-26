mod commit;
mod library;
mod migration;
mod versions;

pub use check::{NameCase, NameTable, ReservedName, SchemaCheck};
pub use commit::{
    CommitAction, DefinitionHistory, Entry, EntryKind, HISTORY_FOLDER, HistoryDefinition,
    HistoryError, HistoryFileError, HistoryFolder, HistoryForm, ItemMetadata, LiteralData,
    MODEL_NAME, MajorChangelog, MajorData, MajorFooter, OrdinaryTag, OrdinaryTagDeclaration,
    SchemaEntryExtension, SchemaEntryReader, SchemaEntryWriter, TypeCode, VersionClassification,
    VersionDraft, VersionLock, VersionRecord, VersionReplay, hash_model_source,
};
pub use error::DefinitionError;
pub use library::SchemaLibrary;
pub use migration::{
    ConversionKind, ConversionMode, Direction, FieldAlignment, FillResolution, FillSource,
    MigrationQuestion, MigrationResponseTable, MigrationSurvey, Rename, ResponseSection, Rewrite,
    Rule, RuleSet, SurveyError, TypeConversion, TypeMigration, VersionMigration,
};
pub use model::{
    Constant, DocumentationRef, ExtensionPlace, Field, FieldId, Import, ImportRequirement,
    JSON_NAME_TAG, KEBAB_CASE_TAG, LOWER_CASE_TAG, Length, Literal, LiteralError, Member, MemberId,
    NumberKind, OVERLAY_SUFFIX, OVERLAY_TAG, OverlayChange, Payload, Range, Renamable,
    RequirementTable, Schema, Span, StringRequirements, TYPEDEF_SCHEMA, TYPEDEF_VERSION, Tag,
    TagDeclaration, TagList, TagPlace, TypeDeclaration, TypeKind, TypeOrigin, TypeRef, TypeShape,
    Value, Variant, VariantId,
};
pub use names::Name;
pub use pattern::{PatternError, PatternTable};
pub use syntax::{FieldHead, SchemaParser, Token, TokenKind};
pub use typedef_schema_definition::{
    ImportResolver, ImportedSchema, check, error, model, names, pattern, syntax,
};
pub use versions::{
    AdditionTable, ComparisonMode, DefinitionVersion, FolderFailure, ImportMinorTable,
    MinorVersionTable, NameFingerprint, TypeComparison, TypeFingerprint, Version, VersionHistory,
    VersionHistoryError, VersionedDefinition, add_schema_entries, add_schema_imports,
};
