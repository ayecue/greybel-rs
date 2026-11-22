use typedef_schema::{Field, Schema};

use crate::declarations::property::{CsProperty, PropertyForm};
use crate::syntax::text::{CsFieldName, CsType};

/// The class properties are declared in: its name, and the names of its properties that hide the type of the same name
/// from the expressions in it, which C# allows only for a property of exactly that type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CsOwner {
    pub name: String,
    hiding_properties: Vec<String>,
}

impl CsOwner {
    /// The class `name` with properties for `fields`.
    #[must_use]
    pub fn new<'f>(
        schema: &Schema,
        name: String,
        fields: impl IntoIterator<Item = &'f Field>,
    ) -> Self {
        let hiding_properties = fields
            .into_iter()
            .filter_map(|field| {
                let property = field.to_property_name(&name);
                let shape = schema.resolve_shape(&field.ty);
                let is_own_type = CsProperty::resolve_form(field) == PropertyForm::Always
                    && shape.to_cs_type() == property;

                (!is_own_type).then_some(property)
            })
            .collect();

        Self {
            name,
            hiding_properties,
        }
    }

    /// Whether expressions in the class can't name the type `name`.
    #[must_use]
    pub fn hides(&self, name: &str) -> bool {
        self.hiding_properties
            .iter()
            .any(|property| property == name)
    }
}
