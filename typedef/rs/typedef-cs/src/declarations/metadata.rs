use typedef_schema::{NumberKind, Schema, Tag, TagList, TypeRef, TypeShape, Value};

use crate::declarations::property::{CsProperty, PropertyForm};
use crate::syntax::text::{CsFloat, CsLiteral, CsNumber, CsText, CsType};

const NO_TAGS: &str = "global::System.Array.Empty<global::Typedef.Core.Tags.Tag>()";
pub const NO_FIELDS: &str = "global::System.Array.Empty<global::Typedef.Core.Tags.FieldType>()";

/// The type metadata of generated classes: `typedef-core`'s `Tag` and `FieldType` objects and the lambdas that
/// construct a class from its field values.
pub struct CsMetadata<'s> {
    schema: &'s Schema,
}

impl<'s> CsMetadata<'s> {
    #[must_use]
    pub fn new(schema: &'s Schema) -> Self {
        Self { schema }
    }

    /// An `IReadOnlyList<Tag>` expression of `tags`.
    #[must_use]
    pub fn format_tags(&self, tags: &TagList) -> String {
        if tags.is_empty() {
            return NO_TAGS.to_owned();
        }

        let tags: Vec<String> = tags.all().iter().map(|tag| self.format_tag(tag)).collect();

        format!(
            "new global::Typedef.Core.Tags.Tag[] {{ {} }}",
            tags.join(", ")
        )
    }

    fn format_tag(&self, tag: &Tag) -> String {
        let name = tag.name.to_string_literal();
        let ty = self
            .schema
            .find_tag_declaration(&tag.name)
            .and_then(|declaration| declaration.ty.as_ref());

        match (self.schema.resolve_tag_value(tag), ty) {
            (Some(value), Some(ty)) => format!(
                "new global::Typedef.Core.Tags.Tag({name}, {})",
                Self::format_tag_value(&value, ty)
            ),
            _ => format!("new global::Typedef.Core.Tags.Tag({name})"),
        }
    }

    fn format_tag_value(value: &Value, ty: &TypeRef) -> String {
        match (value, ty) {
            (Value::Integer(value), TypeRef::Number(kind, _)) => kind.format_integer(*value),
            (Value::Float(value), TypeRef::Number(NumberKind::F32, _)) => {
                format!("{}f", value.to_cs_literal())
            }
            (Value::Member { name: member, .. }, TypeRef::Declared(name)) => {
                format!("{}.{}", name.to_pascal_name(), member.to_pascal_name())
            }
            _ => value.to_cs_literal(&TypeShape::Bool),
        }
    }

    /// `FieldType` objects of `properties` of class `owner`, in constructor parameter order.
    #[must_use]
    pub fn format_field_types(&self, owner: &str, properties: &[CsProperty<'_>]) -> String {
        if properties.is_empty() {
            return NO_FIELDS.to_owned();
        }

        let fields: Vec<String> = properties
            .iter()
            .map(|property| {
                Self::format_field_type(
                    &property.field.name,
                    &Self::format_property_runtime_type(property),
                    &self.format_tags(&property.field.tags),
                    owner,
                    &property.name,
                )
            })
            .collect();

        format!(
            "new global::Typedef.Core.Tags.FieldType[] {{ {} }}",
            fields.join(", ")
        )
    }

    /// The `value` field type of a variant of class `owner` with one value of `shape`.
    #[must_use]
    pub fn format_value_field_types(owner: &str, shape: &TypeShape<'_>) -> String {
        format!(
            "new global::Typedef.Core.Tags.FieldType[] {{ {} }}",
            Self::format_field_type(
                "value",
                &Self::format_runtime_type(shape),
                NO_TAGS,
                owner,
                "Value"
            )
        )
    }

    fn format_field_type(name: &str, ty: &str, tags: &str, owner: &str, property: &str) -> String {
        format!(
            "new global::Typedef.Core.Tags.FieldType({}, typeof({ty}), {tags}, holder => (({owner})holder).{property})",
            name.to_string_literal()
        )
    }

    /// A lambda constructing `owner` from an `object?[]` with the value of each of `properties`.
    #[must_use]
    pub fn format_create(owner: &str, properties: &[CsProperty<'_>]) -> String {
        let arguments: Vec<String> = properties
            .iter()
            .enumerate()
            .map(|(index, property)| {
                let ty = property.format_type();
                let suffix = if ty.ends_with('?') { "" } else { "!" };

                format!("({ty})values[{index}]{suffix}")
            })
            .collect();

        format!("values => new {owner}({})", arguments.join(", "))
    }

    /// The property type without the nullable annotations of reference types, which `typeof` rejects.
    fn format_property_runtime_type(property: &CsProperty<'_>) -> String {
        let inner = property.inner();
        let ty = Self::format_runtime_type(inner);
        let nullable = if inner.is_value_type() {
            format!("{ty}?")
        } else {
            ty.clone()
        };

        match property.form() {
            PropertyForm::Always => ty,
            PropertyForm::Present | PropertyForm::Nullable => nullable,
            PropertyForm::Both => format!("global::Typedef.Core.Values.Optional<{nullable}>"),
        }
    }

    fn format_runtime_type(shape: &TypeShape<'_>) -> String {
        match shape {
            TypeShape::Nullable(inner) if inner.is_value_type() => {
                format!("{}?", Self::format_runtime_type(inner))
            }
            TypeShape::Nullable(inner) => Self::format_runtime_type(inner),
            TypeShape::List(item, _) => format!(
                "global::System.Collections.Generic.IReadOnlyList<{}>",
                Self::format_runtime_type(item)
            ),
            TypeShape::Record { key, value, .. } => format!(
                "global::System.Collections.Generic.IReadOnlyDictionary<{}, {}>",
                Self::format_runtime_type(key),
                Self::format_runtime_type(value)
            ),
            other => other.to_cs_type(),
        }
    }
}
