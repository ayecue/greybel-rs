use oxc_ast::ast::{ClassElement, Expression};
use oxc_span::SPAN;
use typedef_schema::{Field, TypeKind, TypeRef};
use typedef_ts::{ModifierContainer, TsName};

use super::{JSON_FIELDS, JsonCodec};

const JSON_FIELD_ENTRY: &str = "JsonFieldEntry";

impl<'a> JsonCodec<'_, 'a> {
    /// `static readonly jsonFields`: each field's property, codec, and whether it is required, or the struct of a
    /// `flatten` field.
    pub(super) fn generate_json_fields(&self, fields: &[&Field]) -> ClassElement<'a> {
        let ts = self.ts;
        let entries = fields
            .iter()
            .map(|field| self.generate_json_field(field))
            .collect();

        ts.create_property(
            SPAN,
            JSON_FIELDS,
            Some(ts.create_type(
                "ReadonlyArray",
                vec![ts.create_type(JSON_FIELD_ENTRY, Vec::new())],
            )),
            Some(ts.create_array_literal(entries)),
            ModifierContainer::STATIC_READONLY,
        )
    }

    fn generate_json_field(&self, field: &Field) -> Expression<'a> {
        let ts = self.ts;
        let property = field.name.to_property_name();
        let key = field.to_json_key();
        let mut entries = vec![("property", ts.create_string_literal(&property))];

        if key != property {
            entries.push(("key", ts.create_string_literal(&key)));
        }

        match (&field.ty, field.flatten) {
            (TypeRef::Declared(name), true)
                if matches!(
                    self.schema
                        .find_declaration(name)
                        .map(|declaration| &declaration.kind),
                    Some(TypeKind::Struct { .. })
                ) =>
            {
                entries.push(("flatten", ts.create_thunk(ts.create_path(name))));
            }
            _ => {
                entries.push((
                    "codec",
                    self.map_codec(&self.schema.resolve_shape(&field.ty)),
                ));

                if !field.optional && self.schema.resolve_default(field).is_none() {
                    entries.push(("required", ts.create_boolean_literal(true)));
                }
            }
        }

        if let since @ 1.. = self.additions.resolve_field_minor(field) {
            entries.push(("since", ts.create_number_literal(since)));
        }

        ts.create_object(entries)
    }
}
