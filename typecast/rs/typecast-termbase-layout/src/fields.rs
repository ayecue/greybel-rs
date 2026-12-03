use typedef_schema::{Field, Schema, TypeShape};

use crate::TermbaseLayout;

#[derive(Debug, Clone, PartialEq)]
pub struct FieldPlan<'s> {
    pub field: &'s Field,
    pub ty: TypeShape<'s>,
    /// The field is tagged [`TermbaseLayout::UNIT_LIST_TAG`].
    pub is_unit_list: bool,
}

/// The fields of a struct or a variant in recorded order.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FieldsPlan<'s> {
    fields: Vec<FieldPlan<'s>>,
}

impl<'s> FieldsPlan<'s> {
    pub(crate) fn new(schema: &'s Schema, fields: &[&'s Field]) -> Self {
        let mut fields = fields.to_vec();

        fields.sort_by_key(|field| field.order);

        Self {
            fields: fields
                .into_iter()
                .map(|field| FieldPlan {
                    field,
                    ty: schema.resolve_shape(&field.ty),
                    is_unit_list: field.tags.has(TermbaseLayout::UNIT_LIST_TAG),
                })
                .collect(),
        }
    }

    pub fn fields(&self) -> impl Iterator<Item = &FieldPlan<'s>> {
        self.fields.iter()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.fields.is_empty()
    }
}
