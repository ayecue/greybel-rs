use super::{
    Constant, Field, Import, Payload, Tag, TagDeclaration, TypeDeclaration, TypeKind, TypeRef,
    TypeShape, Value,
};
use crate::check::SchemaCheck;
use crate::error::DefinitionError;
use crate::library::SchemaLibrary;
use crate::syntax::SchemaParser;

/// The declarations of a `.schema` file, or the type part of a language built on it: its structs, unions,
/// enumerations, constants and tag declarations.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Schema {
    pub(crate) types: Vec<TypeDeclaration>,
    pub(crate) constants: Vec<Constant>,
    pub(crate) tags: Vec<TagDeclaration>,
    pub(crate) imports: Vec<Import>,
}

impl Schema {
    /// Parses and checks the source of a `.schema` file without imports.
    ///
    /// # Errors
    ///
    /// Returns an error for invalid syntax or semantics, or for an import.
    pub fn parse(source: &str) -> Result<Self, DefinitionError> {
        Self::parse_in(source, &mut SchemaLibrary::default())
    }

    /// Parses and checks the source of a `.schema` file, with its imports from `library`.
    ///
    /// # Errors
    ///
    /// Returns an error for invalid syntax or semantics, or an import that can't be resolved.
    pub fn parse_in(source: &str, library: &mut SchemaLibrary) -> Result<Self, DefinitionError> {
        let mut schema = SchemaParser::new(source, &[])?.parse(library)?;

        SchemaCheck::of(&schema).verify()?;
        schema.add_overlays();

        Ok(schema)
    }

    #[must_use]
    pub fn imports(&self) -> &[Import] {
        &self.imports
    }

    #[must_use]
    pub fn types(&self) -> &[TypeDeclaration] {
        &self.types
    }

    #[must_use]
    pub fn find_declaration(&self, name: &str) -> Option<&TypeDeclaration> {
        self.types
            .iter()
            .find(|declaration| declaration.name == name)
    }

    #[must_use]
    pub fn tags(&self) -> &[TagDeclaration] {
        &self.tags
    }

    #[must_use]
    pub fn find_tag_declaration(&self, name: &str) -> Option<&TagDeclaration> {
        self.tags
            .iter()
            .find(|declaration| declaration.name == name)
    }

    /// The shape of `ty`'s values, with its declared types resolved.
    #[must_use]
    pub fn resolve_shape<'s>(&'s self, ty: &'s TypeRef) -> TypeShape<'s> {
        TypeShape::of(self, ty)
    }

    /// `fields` with each flattened field replaced by the fields of its struct, recursively.
    #[must_use]
    pub fn flatten_fields<'s>(&'s self, fields: &'s [Field]) -> Vec<&'s Field> {
        self.flatten_field_list(fields.iter())
    }

    /// The fields of struct `declaration`, after those of the structs it extends, or none for a union or enumeration.
    #[must_use]
    pub fn resolve_struct_fields<'s>(&'s self, declaration: &'s TypeDeclaration) -> Vec<&'s Field> {
        let TypeKind::Struct { parent, fields } = &declaration.kind else {
            return Vec::new();
        };
        let mut all = parent
            .as_deref()
            .and_then(|parent| self.find_declaration(parent))
            .map_or_else(Vec::new, |parent| self.resolve_struct_fields(parent));

        all.extend(fields);

        all
    }

    /// The fields of struct `declaration`, as [`Self::resolve_struct_fields`] has them, with each flattened field
    /// replaced by the fields of its struct.
    #[must_use]
    pub fn resolve_struct_properties<'s>(
        &'s self,
        declaration: &'s TypeDeclaration,
    ) -> Vec<&'s Field> {
        self.flatten_field_list(self.resolve_struct_fields(declaration).into_iter())
    }

    /// The fields of every struct and union variant, without those they extend.
    /// The fields of the structs and union variants the schema declares itself, without the imported ones.
    pub(crate) fn list_own_fields(&self) -> impl Iterator<Item = &Field> {
        self.types
            .iter()
            .filter(|declaration| declaration.origin.is_none())
            .flat_map(|declaration| Self::list_declaration_fields(declaration))
    }

    fn list_declaration_fields(declaration: &TypeDeclaration) -> Vec<&Field> {
        match &declaration.kind {
            TypeKind::Struct { fields, .. } => fields.iter().collect(),
            TypeKind::Union(variants) => variants
                .iter()
                .flat_map(|variant| match &variant.payload {
                    Payload::Fields(fields) => fields.iter().collect(),
                    _ => Vec::new(),
                })
                .collect(),
            TypeKind::Enumeration(_) => Vec::new(),
        }
    }

    pub(crate) fn list_fields(&self) -> impl Iterator<Item = &Field> {
        self.types
            .iter()
            .flat_map(|declaration| Self::list_declaration_fields(declaration))
    }

    /// The struct `declaration` extends.
    #[must_use]
    pub fn find_parent<'s>(&'s self, declaration: &TypeDeclaration) -> Option<&'s TypeDeclaration> {
        match &declaration.kind {
            TypeKind::Struct {
                parent: Some(parent),
                ..
            } => self.find_declaration(parent),
            _ => None,
        }
    }

    /// Whether another struct extends `declaration`.
    #[must_use]
    pub fn is_extended(&self, declaration: &TypeDeclaration) -> bool {
        self.types.iter().any(|other| {
            matches!(&other.kind, TypeKind::Struct { parent: Some(parent), .. } if *parent == declaration.name)
        })
    }

    fn flatten_field_list<'s>(&'s self, fields: impl Iterator<Item = &'s Field>) -> Vec<&'s Field> {
        fields
            .flat_map(|field| match (&field.ty, field.flatten) {
                (TypeRef::Declared(name), true) => match self.find_declaration(name) {
                    Some(
                        declaration @ TypeDeclaration {
                            kind: TypeKind::Struct { .. },
                            ..
                        },
                    ) => self.resolve_struct_properties(declaration),
                    _ => vec![field],
                },
                _ => vec![field],
            })
            .collect()
    }

    /// Resolves `tag` to its declared typed value, or returns `None` for flags and unresolved tags.
    #[must_use]
    pub fn resolve_tag_value(&self, tag: &Tag) -> Option<Value> {
        let ty = self.find_tag_declaration(&tag.name)?.ty.as_ref()?;

        self.resolve_value(tag.value.as_ref()?, ty).ok()
    }

    pub(crate) fn push_type(&mut self, declaration: TypeDeclaration) {
        self.types.push(declaration);
    }

    pub(crate) fn push_constant(&mut self, constant: Constant) {
        self.constants.push(constant);
    }

    pub(crate) fn push_tag(&mut self, declaration: TagDeclaration) {
        self.tags.push(declaration);
    }
}
