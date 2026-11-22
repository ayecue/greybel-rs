use typedef_schema::{Field, Schema, TypeShape, Value};

use crate::declarations::owner::CsOwner;
use crate::syntax::text::{CsFieldName, CsLiteral, CsType};

/// How a property represents its field's presence and nullability.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PropertyForm {
    /// Required and non-null.
    Always,
    /// Optional and non-null when present; null means absent.
    Present,
    /// Required and nullable.
    Nullable,
    /// Optional and nullable, as `Optional<T?>`.
    Both,
}

/// The C# property and constructor parameter of a field.
pub struct CsProperty<'s> {
    pub field: &'s Field,
    pub shape: TypeShape<'s>,
    pub default: Option<Value>,
    pub name: String,
    pub parameter: String,
    pub owner: CsOwner,
}

impl<'s> CsProperty<'s> {
    /// The property of `field` in class `owner`.
    #[must_use]
    pub fn new(schema: &'s Schema, field: &'s Field, owner: &CsOwner) -> Self {
        Self {
            field,
            shape: schema.resolve_shape(&field.ty),
            default: schema.resolve_default(field),
            name: field.to_property_name(&owner.name),
            parameter: field.to_parameter_name(),
            owner: owner.clone(),
        }
    }

    #[must_use]
    pub fn form(&self) -> PropertyForm {
        Self::resolve_form(self.field)
    }

    #[must_use]
    pub fn resolve_form(field: &Field) -> PropertyForm {
        match (field.optional, field.ty.is_nullable()) {
            (false, false) => PropertyForm::Always,
            (true, false) => PropertyForm::Present,
            (false, true) => PropertyForm::Nullable,
            (true, true) => PropertyForm::Both,
        }
    }

    /// `value` of the property's type as an expression in its class.
    #[must_use]
    pub fn format_value(&self, value: &Value) -> String {
        value.to_cs_literal_in(&self.shape, &self.owner)
    }

    /// The type of a present, non-null value.
    #[must_use]
    pub fn inner(&self) -> &TypeShape<'s> {
        self.shape.non_null()
    }

    /// Whether the default is a list, record or struct, which isn't a compile-time constant.
    #[must_use]
    pub fn has_collection_default(&self) -> bool {
        matches!(
            self.default,
            Some(Value::List(_) | Value::Record(_) | Value::StructDefaults)
        )
    }

    /// Whether a constructor can omit the field.
    #[must_use]
    pub fn is_omittable(&self) -> bool {
        self.field.optional || self.default.is_some()
    }

    #[must_use]
    pub fn format_type(&self) -> String {
        let inner = self.inner().to_cs_type();

        match self.form() {
            PropertyForm::Always => inner,
            PropertyForm::Present | PropertyForm::Nullable => format!("{inner}?"),
            PropertyForm::Both => format!("global::Typedef.Core.Values.Optional<{inner}?>"),
        }
    }

    /// The value of an absent field: its default, or `null` or `default`.
    #[must_use]
    pub fn format_absent(&self) -> String {
        match (&self.default, self.form()) {
            (Some(value), PropertyForm::Both) => format!(
                "new global::Typedef.Core.Values.Optional<{}?>({})",
                self.inner().to_cs_type(),
                self.format_value(value)
            ),
            (Some(value), _) => self.format_value(value),
            (None, PropertyForm::Both) => "default".to_owned(),
            (None, _) => "null".to_owned(),
        }
    }
}
