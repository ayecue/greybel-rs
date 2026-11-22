//! The binary layout of typedef types that the code generators of typecast-binary's encoding write: each struct's
//! fields in blocks by the minor that introduced them, with the flag bits of optional, nullable and Boolean fields,
//! and the numbers of union variants and enumeration members.

mod fields;
mod types;

pub use fields::{Bit, BlockPlan, FieldPlan, FieldValue, FieldsPlan, Presence};
use typedef_schema::{AdditionTable, Field, RequirementTable, Schema, TypeRef};
pub use types::{MemberPlan, PayloadPlan, TypeContent, TypePlan, VariantPlan};

/// The binary layout of a schema's types, and the requirements their values are validated against.
#[derive(Debug, Clone, PartialEq)]
pub struct BinaryLayout<'s> {
    schema: &'s Schema,
    additions: &'s AdditionTable,
    types: Vec<TypePlan<'s>>,
    requirements: RequirementTable<'s>,
}

impl<'s> BinaryLayout<'s> {
    #[must_use]
    pub fn of(schema: &'s Schema, additions: &'s AdditionTable) -> Self {
        Self {
            schema,
            additions,
            types: schema
                .types()
                .iter()
                .map(|declaration| TypePlan::of(schema, additions, declaration))
                .collect(),
            requirements: RequirementTable::of(schema),
        }
    }

    #[must_use]
    pub fn schema(&self) -> &'s Schema {
        self.schema
    }

    #[must_use]
    pub fn types(&self) -> &[TypePlan<'s>] {
        &self.types
    }

    #[must_use]
    pub fn find_type(&self, name: &str) -> Option<&TypePlan<'s>> {
        self.types.iter().find(|plan| plan.name() == name)
    }

    #[must_use]
    pub fn requirements(&self) -> &RequirementTable<'s> {
        &self.requirements
    }

    /// Plans `fields` of a declaration outside the schema's types, such as a duplex message.
    #[must_use]
    pub fn plan_fields(&self, fields: &[&'s Field]) -> FieldsPlan<'s> {
        FieldsPlan::of(self.schema, self.additions, fields)
    }

    /// Adds the string patterns of `ty`, a type outside the schema's types, to the requirements.
    pub fn add_patterns_of(&mut self, ty: &'s TypeRef) {
        self.requirements.add_patterns_of(ty);
    }
}
