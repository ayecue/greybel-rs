mod docs;
mod ids;
mod import;
mod literal;
mod overlay;
mod renamable;
mod requirement_table;
mod requirements;
mod schema;
mod shape;
mod tags;
mod types;

pub use docs::{DocumentationRef, Span};
pub use ids::{FieldId, MemberId, VariantId};
pub use import::{Import, TypeOrigin};
pub use literal::{Constant, Literal, LiteralError, Value};
pub use overlay::{OVERLAY_SUFFIX, OverlayChange};
pub use renamable::Renamable;
pub use requirement_table::RequirementTable;
pub use requirements::{Length, Range, StringRequirementContainer};
pub use schema::Schema;
pub use shape::TypeShape;
pub use tags::{
    ExtensionPlace, JSON_NAME_TAG, KEBAB_CASE_TAG, LOWER_CASE_TAG, OVERLAY_TAG, Tag,
    TagDeclaration, TagList, TagPlace,
};
pub use types::{Field, Member, NumberKind, Payload, TypeDeclaration, TypeKind, TypeRef, Variant};

/// Generates a public `span()` method for each declaration's source position.
macro_rules! declared_at {
    ($($declaration:ty),* $(,)?) => {
        $(
            impl $declaration {
                /// Returns declaration source position.
                #[must_use]
                pub fn span(&self) -> Span {
                    self.span
                }
            }
        )*
    };
}

declared_at!(
    Constant,
    Field,
    Import,
    Member,
    TagDeclaration,
    TypeDeclaration,
    Variant,
);
