use std::collections::HashSet;

use crate::error::DefinitionError;
use crate::model::{
    Constant, Field, Import, Literal, Member, Payload, Schema, TypeDeclaration, TypeKind,
    TypeOrigin, TypeRef, Variant,
};
use crate::syntax::SchemaParser;

/// Declares the items of an imported schema version in the importing file: under the import's alias when it has one,
/// with new field, variant and member IDs, and the schema they come from. An item of the same origin through a second
/// import is declared once.
pub(crate) struct ImportLink<'a> {
    import: &'a Import,
    import_schema: &'a Schema,
    parser: &'a mut SchemaParser,
    import_names: HashSet<&'a str>,
}

impl<'a> ImportLink<'a> {
    pub(crate) fn new(
        import: &'a Import,
        import_schema: &'a Schema,
        parser: &'a mut SchemaParser,
    ) -> Self {
        let import_names = import_schema
            .types()
            .iter()
            .map(|declaration| declaration.name.as_str())
            .chain(
                import_schema
                    .constants
                    .iter()
                    .map(|constant| constant.name.as_str()),
            )
            .collect();

        Self {
            import,
            import_schema,
            parser,
            import_names,
        }
    }

    pub(crate) fn apply(mut self) -> Result<(), DefinitionError> {
        for declaration in self.import_schema.tags() {
            match self
                .parser
                .schema_mut()
                .find_tag_declaration(&declaration.name)
            {
                Some(current)
                    if current.ty == declaration.ty
                        && current.places == declaration.places
                        && current.repeatable == declaration.repeatable => {}
                Some(_) => return Err(self.create_collision_error(&declaration.name)),
                None => self.parser.schema_mut().push_tag(declaration.clone()),
            }
        }

        for constant in &self.import_schema.constants {
            let constant = self.map_constant(constant);

            if self.is_declared(&constant.name, constant.origin.as_ref())? {
                continue;
            }

            self.parser.schema_mut().push_constant(constant);
        }

        for declaration in self.import_schema.types() {
            let declaration = self.map_declaration(declaration);

            if self.is_declared(&declaration.name, declaration.origin.as_ref())? {
                continue;
            }

            self.parser.schema_mut().push_type(declaration);
        }

        Ok(())
    }

    /// Whether `name` is declared from `origin` already; a collision error when it is declared otherwise.
    fn is_declared(
        &self,
        name: &str,
        origin: Option<&TypeOrigin>,
    ) -> Result<bool, DefinitionError> {
        let schema = self.parser.schema();
        let current_origin = schema
            .find_declaration(name)
            .map(|declaration| declaration.origin.as_ref())
            .or_else(|| {
                schema
                    .find_constant(name)
                    .map(|constant| constant.origin.as_ref())
            });

        match current_origin {
            None => Ok(false),
            Some(current_origin) if current_origin.is_some() && current_origin == origin => {
                Ok(true)
            }
            Some(_) => Err(self.create_collision_error(name)),
        }
    }

    fn create_collision_error(&self, name: &str) -> DefinitionError {
        DefinitionError::new(
            self.import.span,
            format!(
                "`use {} {};` declares `{name}`, which is already declared; import it with `as`",
                self.import.name, self.import.version
            ),
        )
    }

    fn map_origin(&self, origin: Option<&TypeOrigin>) -> TypeOrigin {
        origin.cloned().unwrap_or_else(|| self.import.origin())
    }

    fn map_name(&self, name: &str) -> String {
        if self.import_names.contains(name) {
            self.import.qualify(name)
        } else {
            name.to_owned()
        }
    }

    fn map_constant(&self, constant: &Constant) -> Constant {
        Constant {
            name: self.import.qualify(&constant.name),
            ty: self.map_type(&constant.ty),
            value: self.map_literal(&constant.value),
            origin: Some(self.map_origin(constant.origin.as_ref())),
            ..constant.clone()
        }
    }

    fn map_declaration(&mut self, declaration: &TypeDeclaration) -> TypeDeclaration {
        let kind = match &declaration.kind {
            TypeKind::Struct { parent, fields } => TypeKind::Struct {
                parent: parent.as_deref().map(|parent| self.map_name(parent)),
                fields: self.map_fields(fields),
            },
            TypeKind::Union(variants) => TypeKind::Union(
                variants
                    .iter()
                    .map(|variant| self.map_variant(variant))
                    .collect(),
            ),
            TypeKind::Enumeration(members) => TypeKind::Enumeration(
                members
                    .iter()
                    .map(|member| Member {
                        id: self.parser.allocate_member_id(),
                        ..member.clone()
                    })
                    .collect(),
            ),
        };

        TypeDeclaration {
            name: self.import.qualify(&declaration.name),
            kind,
            overlay: declaration
                .overlay
                .as_deref()
                .map(|overlay| self.map_name(overlay)),
            origin: Some(self.map_origin(declaration.origin.as_ref())),
            ..declaration.clone()
        }
    }

    fn map_variant(&mut self, variant: &Variant) -> Variant {
        let payload = match &variant.payload {
            Payload::Unit => Payload::Unit,
            Payload::Value(ty) => Payload::Value(self.map_type(ty)),
            Payload::Fields(fields) => Payload::Fields(self.map_fields(fields)),
        };

        Variant {
            id: self.parser.allocate_variant_id(),
            payload,
            ..variant.clone()
        }
    }

    fn map_fields(&mut self, fields: &[Field]) -> Vec<Field> {
        fields
            .iter()
            .map(|field| Field {
                id: self.parser.allocate_field_id(),
                ty: self.map_type(&field.ty),
                default: field
                    .default
                    .as_ref()
                    .map(|default| self.map_literal(default)),
                ..field.clone()
            })
            .collect()
    }

    fn map_type(&self, ty: &TypeRef) -> TypeRef {
        match ty {
            TypeRef::Declared(name) => TypeRef::Declared(self.map_name(name)),
            TypeRef::List(item, length) => TypeRef::List(Box::new(self.map_type(item)), *length),
            TypeRef::Record { key, value, length } => TypeRef::Record {
                key: Box::new(self.map_type(key)),
                value: Box::new(self.map_type(value)),
                length: *length,
            },
            TypeRef::Nullable(inner) => TypeRef::Nullable(Box::new(self.map_type(inner))),
            ty => ty.clone(),
        }
    }

    /// Qualifies the names of the import's constants; member names resolve through their type and are not qualified.
    fn map_literal(&self, literal: &Literal) -> Literal {
        match literal {
            Literal::Name(name) => Literal::Name(self.map_name(name)),
            Literal::List(items) => {
                Literal::List(items.iter().map(|item| self.map_literal(item)).collect())
            }
            Literal::Map(entries) => Literal::Map(
                entries
                    .iter()
                    .map(|(key, value)| (self.map_literal(key), self.map_literal(value)))
                    .collect(),
            ),
            literal => literal.clone(),
        }
    }
}
