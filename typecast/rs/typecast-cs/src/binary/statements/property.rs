use typecast_binary_layout::FieldPlan;
use typedef_cs::{CsOwner, CsProperty};
use typedef_schema::Schema;

/// A field's C# property and the layout of its value in the binary encoding.
pub struct Property<'f, 'd> {
    pub plan: &'f FieldPlan<'d>,
    pub cs: CsProperty<'d>,
}

impl<'f, 'd> Property<'f, 'd> {
    pub fn of(schema: &'d Schema, plan: &'f FieldPlan<'d>, owner: &CsOwner) -> Self {
        Self {
            plan,
            cs: CsProperty::new(schema, plan.field, owner),
        }
    }
}
