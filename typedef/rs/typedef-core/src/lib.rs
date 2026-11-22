//! The runtime of code generated from typedef types: tag tables, the value types `Bytes`, `Fixed32` and `Fixed64`, the
//! validation of bounds, lengths and patterns, the error of a text that isn't an enumeration member, and the error of
//! conversions between majors.

mod migration;
mod tags;
mod validation;
mod values;

pub use migration::error::MigrationError;
pub use tags::{
    AsValueRef, FieldAccess, FieldTagContainer, Metadata, RecordKey, Tag, TagValue, ValueRef,
};
pub use validation::{Pattern, Requirement, Validatable, Validation, ValidationError};
pub use values::member_error::MemberTextError;
pub use values::{Bytes, Fixed32, Fixed64};
