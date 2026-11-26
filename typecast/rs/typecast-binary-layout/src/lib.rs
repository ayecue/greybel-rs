mod fields;
mod types;

pub use fields::{Bit, BlockPlan, FieldPlan, FieldValue, FieldsPlan, Presence};
use typedef_schema::{AdditionTable, Field, RequirementTable, Schema, TypeRef};
pub use types::{MemberPlan, PayloadPlan, TypeContent, TypePlan, VariantPlan};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncodingRevisionError {
    pub revision: u32,
}

impl std::fmt::Display for EncodingRevisionError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "binary encoding revision {} is not supported; only revision 0 is available",
            self.revision
        )
    }
}

impl std::error::Error for EncodingRevisionError {}

#[derive(Debug, Clone, PartialEq)]
pub struct BinaryLayout<'s> {
    schema: &'s Schema,
    additions: &'s AdditionTable,
    types: Vec<TypePlan<'s>>,
    requirements: RequirementTable<'s>,
}

impl<'s> BinaryLayout<'s> {
    #[must_use]
    pub fn new(schema: &'s Schema, additions: &'s AdditionTable) -> Self {
        Self::at_revision(schema, additions, 0).expect("revision 0 is supported")
    }

    pub fn at_revision(
        schema: &'s Schema,
        additions: &'s AdditionTable,
        revision: u32,
    ) -> Result<Self, EncodingRevisionError> {
        if revision != 0 {
            return Err(EncodingRevisionError { revision });
        }

        Ok(Self {
            schema,
            additions,
            types: schema
                .types()
                .iter()
                .map(|declaration| TypePlan::new(schema, additions, declaration))
                .collect(),
            requirements: RequirementTable::new(schema),
        })
    }

    #[must_use]
    pub fn schema(&self) -> &'s Schema {
        self.schema
    }

    #[must_use]
    pub fn additions(&self) -> &'s AdditionTable {
        self.additions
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

    /// For fields outside the schema's types, such as duplex message fields.
    #[must_use]
    pub fn plan_fields(&self, fields: &[&'s Field]) -> FieldsPlan<'s> {
        let mut fields = fields.to_vec();

        fields.sort_by_key(|field| field.order);

        FieldsPlan::new(self.schema, self.additions, &fields)
    }

    pub fn add_patterns_of(&mut self, ty: &'s TypeRef) {
        self.requirements.add_patterns_of(ty);
    }
}
