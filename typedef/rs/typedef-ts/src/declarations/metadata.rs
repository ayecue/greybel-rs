use oxc_ast::ast::{ClassElement, Expression, TSType};
use oxc_span::SPAN;
use typedef_schema::{
    DocumentationRef, Field, NumberKind, Schema, Tag, TagList, TypeRef, TypeShape, Value,
};

use crate::ast::{ModifierContainer, Ts};
use crate::declarations::VALUE_PROPERTY;
use crate::type_mapper::TsTypeMapper;
use crate::type_mapper::names::TsName;

pub const TAG_TYPE: &str = "Tag";
pub const FIELD_TAGS_TYPE: &str = "FieldTagContainer";
pub const MEMBER_TAGS_TYPE: &str = "MemberTagContainer";
pub(crate) const TAGS: &str = "tags";
pub(crate) const DOCS: &str = "docs";
const FIELDS: &str = "fields";
pub(crate) const MEMBERS: &str = "members";

/// The metadata of generated classes and enumerations: their doc comments and `typedef-core`'s `Tag`,
/// `FieldTagContainer` (with the field's `ValueType`) and `MemberTagContainer` objects.
pub struct TsMetadata<'r, 't, 'a> {
    ts: &'t Ts<'a>,
    types: &'r TsTypeMapper<'t, 'a>,
    schema: &'t Schema,
}

impl<'r, 't, 'a> TsMetadata<'r, 't, 'a> {
    #[must_use]
    pub fn new(types: &'r TsTypeMapper<'t, 'a>, schema: &'t Schema) -> Self {
        Self {
            ts: types.ts(),
            types,
            schema,
        }
    }

    /// The doc comment's lines joined by line breaks, or `None` without one.
    #[must_use]
    pub fn generate_docs(&self, docs: &DocumentationRef) -> Option<Expression<'a>> {
        (!docs.is_empty()).then(|| self.ts.create_string_literal(&docs.lines().join("\n")))
    }

    /// The `ValueType` object of `shape`, referring to declared types through thunks.
    #[must_use]
    pub fn generate_value_type(&self, shape: &TypeShape<'_>) -> Expression<'a> {
        let ts = self.ts;
        let kind = |kind: &str| ("kind", ts.create_string_literal(kind));
        let declaration = |name: &str, of: &str| {
            ts.create_object(vec![
                kind(name),
                (
                    "of",
                    ts.create_thunk(ts.create_path(&self.types.map_declared_name(of))),
                ),
            ])
        };

        match shape {
            TypeShape::Bool => ts.create_object(vec![kind("bool")]),
            TypeShape::Char => ts.create_object(vec![kind("char")]),
            TypeShape::String(_) => ts.create_object(vec![kind("string")]),
            TypeShape::Bytes(_) => ts.create_object(vec![kind("bytes")]),
            TypeShape::Number(..) => ts.create_object(vec![kind("number")]),
            TypeShape::List(item, _) => {
                ts.create_object(vec![kind("list"), ("item", self.generate_value_type(item))])
            }
            TypeShape::Record { key, value, .. } => ts.create_object(vec![
                kind("record"),
                ("key", self.generate_value_type(key)),
                ("value", self.generate_value_type(value)),
            ]),
            TypeShape::Nullable(inner) => ts.create_object(vec![
                kind("nullable"),
                ("value", self.generate_value_type(inner)),
            ]),
            TypeShape::Struct(name) => declaration("struct", name),
            TypeShape::Union(name) => declaration("union", name),
            TypeShape::Enumeration(name) => declaration("enumeration", name),
        }
    }

    /// `{ name, value }` objects of `tags`, without `value` for flags.
    #[must_use]
    pub fn generate_tags(&self, tags: &TagList) -> Expression<'a> {
        let ts = self.ts;

        ts.create_array_literal(
            tags.all()
                .iter()
                .map(|tag| {
                    let mut properties = vec![("name", ts.create_string_literal(&tag.name))];

                    properties.extend(self.generate_tag_value(tag).map(|value| ("value", value)));

                    ts.create_object(properties)
                })
                .collect(),
        )
    }

    fn generate_tag_value(&self, tag: &Tag) -> Option<Expression<'a>> {
        let ts = self.ts;
        let ty = self.schema.find_tag_declaration(&tag.name)?.ty.as_ref()?;

        Some(match (self.schema.resolve_tag_value(tag)?, ty) {
            (
                Value::Integer(value),
                TypeRef::Number(NumberKind::U64 | NumberKind::I64 | NumberKind::Fixed64, _),
            ) => ts.create_bigint_literal(value),
            #[allow(clippy::cast_precision_loss)]
            (Value::Integer(value), _) => ts.create_number_literal(value as f64),
            (Value::Float(value), _) => ts.create_number_literal(value),
            (Value::Bool(value), _) => ts.create_boolean_literal(value),
            (Value::Text(text), _) => ts.create_string_literal(&text),
            (Value::Char(char), _) => ts.create_string_literal(&char.to_string()),

            (Value::Member { value, .. }, _) => ts.create_number_literal(value),
            (Value::Null, _) => return None,
            (Value::List(_) | Value::Record(_) | Value::StructDefaults, _) => {
                unreachable!("SchemaCheck verifies that tag values are literals")
            }
        })
    }

    /// `{ name, property, type, docs, tags }` objects of `properties`.
    #[must_use]
    pub fn generate_field_tags(&self, properties: &[&Field]) -> Expression<'a> {
        let ts = self.ts;

        ts.create_array_literal(
            properties
                .iter()
                .map(|field| {
                    let mut properties = vec![
                        ("name", ts.create_string_literal(&field.name)),
                        (
                            "property",
                            ts.create_string_literal(&field.name.to_property_name()),
                        ),
                        (
                            "type",
                            self.generate_value_type(&self.schema.resolve_shape(&field.ty)),
                        ),
                    ];

                    properties.extend(self.generate_docs(&field.docs).map(|docs| (DOCS, docs)));
                    properties.push((TAGS, self.generate_tags(&field.tags)));

                    ts.create_object(properties)
                })
                .collect(),
        )
    }

    /// The field tags of a variant with one value of `shape`: its `value` field.
    #[must_use]
    pub fn generate_value_field_tags(&self, shape: &TypeShape<'_>) -> Expression<'a> {
        let ts = self.ts;

        ts.create_array_literal(vec![ts.create_object(vec![
            ("name", ts.create_string_literal(VALUE_PROPERTY)),
            ("property", ts.create_string_literal(VALUE_PROPERTY)),
            ("type", self.generate_value_type(shape)),
            (TAGS, ts.create_array_literal(Vec::new())),
        ])])
    }

    /// The static readonly `docs` (with a doc comment), `tags` and `fields` properties, `override` when
    /// `is_override` is true.
    #[must_use]
    pub fn generate_statics(
        &self,
        docs: &DocumentationRef,
        tags: &TagList,
        fields: Expression<'a>,
        is_override: bool,
    ) -> Vec<ClassElement<'a>> {
        let ts = self.ts;
        let modifiers = ModifierContainer::STATIC_READONLY.with_override(is_override);
        let mut statics: Vec<ClassElement<'a>> = self
            .generate_docs(docs)
            .map(|docs| {
                ts.create_property(
                    SPAN,
                    DOCS,
                    Some(ts.create_string_type()),
                    Some(docs),
                    modifiers,
                )
            })
            .into_iter()
            .collect();

        statics.extend([
            ts.create_property(
                SPAN,
                TAGS,
                Some(self.generate_list_type(TAG_TYPE)),
                Some(self.generate_tags(tags)),
                modifiers,
            ),
            ts.create_property(
                SPAN,
                FIELDS,
                Some(self.generate_list_type(FIELD_TAGS_TYPE)),
                Some(fields),
                modifiers,
            ),
        ]);

        statics
    }

    /// The type `ReadonlyArray<item>`.
    #[must_use]
    pub fn generate_list_type(&self, item: &str) -> TSType<'a> {
        let ts = self.ts;

        ts.create_type("ReadonlyArray", vec![ts.create_type(item, Vec::new())])
    }
}
