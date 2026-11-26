mod enumeration;
pub(crate) mod metadata;
mod overlay;
pub(crate) mod owner;
pub(crate) mod property;
mod structure;
mod union;

use typedef_schema::{Field, Schema, TypeDeclaration, TypeKind, TypeShape};

use crate::codec::CsCodec;
use crate::declarations::metadata::CsMetadata;
use crate::declarations::owner::CsOwner;
use crate::declarations::property::{CsProperty, PropertyForm};
use crate::syntax::code::CsCode;
use crate::syntax::text::{CsLiteral, CsText, CsType};

/// The C# declarations of a schema's types and constants: a sealed class for each struct, an abstract class with a
/// sealed class for each variant for each union, and an enum with a static class of its metadata for each
/// enumeration, with the members each codec adds to them.
pub struct CsDeclarationBuilder<'r, 's> {
    schema: &'s Schema,
    metadata: CsMetadata<'s>,
    codecs: Vec<&'r dyn CsCodec>,
}

impl<'r, 's> CsDeclarationBuilder<'r, 's> {
    #[must_use]
    pub fn new(schema: &'s Schema) -> Self {
        Self {
            schema,
            metadata: CsMetadata::new(schema),
            codecs: Vec::new(),
        }
    }

    #[must_use]
    pub fn with_codec(mut self, codec: &'r dyn CsCodec) -> Self {
        self.codecs.push(codec);

        self
    }

    /// The `Constants` class of the schema's constants, when it declares any.
    pub fn write_constants(&self, code: &mut CsCode) {
        let constants: Vec<_> = self
            .schema
            .constants()
            .iter()
            .filter(|constant| constant.origin.is_none())
            .collect();

        if constants.is_empty() {
            return;
        }

        code.write_block("public static partial class Constants", |code| {
            for constant in constants {
                code.write_docs(constant.docs.lines());

                let shape = self.schema.resolve_shape(&constant.ty);
                let value = self
                    .schema
                    .resolve_value(&constant.value, &constant.ty)
                    .expect("SchemaCheck verifies that constants match their types");
                let modifier = if matches!(
                    shape,
                    TypeShape::Number(..)
                        | TypeShape::Bool
                        | TypeShape::Char
                        | TypeShape::String(_)
                ) {
                    "const"
                } else {
                    "static readonly"
                };

                code.write_line(format!(
                    "public {modifier} {} {} = {};",
                    shape.to_cs_type(),
                    constant.name.to_pascal_name(),
                    value.to_cs_literal(&shape)
                ));
            }
        });
    }

    /// Each of the types the schema declares, without those it imports, preceded by an empty line.
    pub fn write_types(&self, code: &mut CsCode) {
        for declaration in self
            .schema
            .types()
            .iter()
            .filter(|declaration| declaration.origin.is_none())
        {
            code.write_line("");
            self.write_type(code, declaration);
        }
    }

    pub fn write_type(&self, code: &mut CsCode, declaration: &'s TypeDeclaration) {
        match &declaration.kind {
            TypeKind::Struct { fields, .. } => self.write_structure(code, declaration, fields),
            TypeKind::Union(variants) => self.write_union(code, declaration, variants),
            TypeKind::Enumeration(members) => self.write_enumeration(code, declaration, members),
        }
    }

    /// The properties of `fields` of class `owner`, with flattened fields replaced by theirs.
    #[must_use]
    pub fn create_properties(&self, owner: &str, fields: &'s [Field]) -> Vec<CsProperty<'s>> {
        let fields = self.schema.flatten_fields(fields);
        let owner = CsOwner::new(self.schema, owner.to_owned(), fields.iter().copied());

        fields
            .into_iter()
            .map(|field| CsProperty::new(self.schema, field, &owner))
            .collect()
    }

    /// The properties of struct `declaration`: those of the structs it extends, each declared by its own class, then
    /// its own.
    #[must_use]
    pub fn create_struct_properties(
        &self,
        declaration: &'s TypeDeclaration,
    ) -> Vec<CsProperty<'s>> {
        let TypeKind::Struct { fields, .. } = &declaration.kind else {
            return Vec::new();
        };
        let mut properties = self
            .schema
            .find_parent(declaration)
            .map_or_else(Vec::new, |parent| self.create_struct_properties(parent));
        let owner = CsOwner::new(
            self.schema,
            declaration.name.to_pascal_name(),
            self.schema.resolve_struct_properties(declaration),
        );

        properties.extend(
            self.schema
                .flatten_fields(fields)
                .into_iter()
                .map(|field| CsProperty::new(self.schema, field, &owner)),
        );

        properties
    }

    #[must_use]
    pub fn metadata(&self) -> &CsMetadata<'s> {
        &self.metadata
    }

    /// The constructor of class `owner`, which takes `properties` with the trailing omittable ones optional, and a
    /// getter for each. The first `inherited` properties belong to the base class, whose constructor the constructor
    /// passes them to.
    pub fn write_properties(
        code: &mut CsCode,
        owner: &str,
        properties: &[CsProperty<'_>],
        inherited: usize,
    ) {
        let trailing_omittable = properties
            .iter()
            .rev()
            .take_while(|property| property.is_omittable())
            .count();
        let omittable_start = properties.len() - trailing_omittable;
        let parameters: Vec<String> = properties
            .iter()
            .enumerate()
            .map(|(index, property)| {
                if index < omittable_start {
                    format!("{} {}", property.format_type(), property.parameter)
                } else {
                    format!(
                        "{} {} = {}",
                        Self::format_parameter_type(property),
                        property.parameter,
                        Self::format_parameter_default(property)
                    )
                }
            })
            .collect();
        let (inherited_properties, own_properties) = properties.split_at(inherited);
        let mut head = format!("public {owner}({})", parameters.join(", "));

        if inherited > 0 {
            let arguments: Vec<&str> = inherited_properties
                .iter()
                .map(|property| property.parameter.as_str())
                .collect();

            head = format!("{head} : base({})", arguments.join(", "));
        }

        code.write_block(head, |code| {
            for property in own_properties {
                code.write_line(format!(
                    "{} = {};",
                    property.name,
                    Self::format_assigned_value(property)
                ));
            }
        });
        for property in own_properties {
            code.write_line("");
            code.write_docs(property.field.docs.lines());
            code.write_line(format!(
                "public {} {} {{ get; }}",
                property.format_type(),
                property.name
            ));
        }
    }

    /// The type of an omittable constructor parameter: the property's, nullable or an `Optional` when its default is
    /// a list or record, which C# can't have as a parameter default.
    fn format_parameter_type(property: &CsProperty<'_>) -> String {
        match (property.has_collection_default(), property.form()) {
            (true, PropertyForm::Always) => format!("{}?", property.format_type()),
            (true, _) => format!(
                "global::Typedef.Core.Values.Optional<{}>",
                property.format_type()
            ),
            (false, _) => property.format_type(),
        }
    }

    /// The compile-time constant a constructor parameter defaults to.
    fn format_parameter_default(property: &CsProperty<'_>) -> String {
        match &property.default {
            Some(_) if property.has_collection_default() => match property.form() {
                PropertyForm::Always => "null".to_owned(),
                _ => "default".to_owned(),
            },
            Some(value) if property.form() != PropertyForm::Both => property.format_value(value),
            _ => "default".to_owned(),
        }
    }

    /// The value the constructor assigns to the property: its parameter, or the default when a parameter with a list
    /// or record default is omitted.
    fn format_assigned_value(property: &CsProperty<'_>) -> String {
        let parameter = &property.parameter;
        let Some(default) = property
            .default
            .as_ref()
            .filter(|_| property.has_collection_default())
        else {
            return parameter.clone();
        };
        let default = property.format_value(default);

        match property.form() {
            PropertyForm::Always => format!("{parameter} ?? {default}"),
            _ => format!("{parameter}.HasValue ? {parameter}.Value : {default}"),
        }
    }

    /// `head`, one indented line per argument, and `);` after the last.
    pub fn write_arguments(code: &mut CsCode, head: &str, arguments: Vec<String>) {
        if arguments.is_empty() {
            code.write_line(format!("{head});"));

            return;
        }

        code.write_line(head);

        let count = arguments.len();

        for (index, argument) in arguments.into_iter().enumerate() {
            let end = if index + 1 == count { ");" } else { "," };

            code.write_line(format!("    {argument}{end}"));
        }
    }
}
