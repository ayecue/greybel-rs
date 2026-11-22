use super::Direction;
use crate::model::{Field, TypeDeclaration};

/// The conversion of a declared type to its counterpart in the other major.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TypeConversion<'s> {
    pub direction: Direction,
    pub from: &'s TypeDeclaration,
    pub to: &'s TypeDeclaration,
    /// Whether the conversion follows from the types alignment up, or is written by hand.
    pub automatic: bool,
}

impl<'s> TypeConversion<'s> {
    /// The type of the newer major, which names the conversion.
    #[must_use]
    pub fn newer(&self) -> &'s TypeDeclaration {
        if self.direction.is_from_newer() {
            self.from
        } else {
            self.to
        }
    }
}

/// The fields of a struct, variant or message paired with those of its counterpart.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FieldAlignment<'f> {
    /// Each source field and the target field it converts to.
    pub pairs: Vec<(&'f Field, &'f Field)>,
    /// The target fields no source field converts to, which take their default or none.
    pub target_only: Vec<&'f Field>,
    /// The source fields no target field converts from.
    pub source_only: Vec<&'f Field>,
}
