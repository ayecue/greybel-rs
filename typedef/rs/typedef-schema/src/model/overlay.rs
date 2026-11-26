use std::collections::BTreeSet;

use super::{
    DocumentationRef, Field, OVERLAY_TAG, Payload, Schema, TagList, TypeDeclaration, TypeKind,
    TypeRef,
};

/// The suffix of the name of a struct's overlay.
pub const OVERLAY_SUFFIX: &str = "Overlay";

/// How a field of an overlay changes the value of the field of the same name.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OverlayChange<'s> {
    /// The overlay's value replaces the field's.
    Replace,
    /// The overlay's entries replace the field's entries of the same keys and add the others.
    MergeEntries,
    /// The overlay of the struct changes the field's value, or the struct's defaults when the field has no value.
    Apply(&'s TypeDeclaration),
}

impl Schema {
    /// The structs tagged `@overlay` and those that fields tagged `@overlay` overlay, and the structs of their struct
    /// fields, recursively, in declaration order; without the imported ones, whose schema declares their overlays.
    #[must_use]
    pub fn resolve_overlaid_structs(&self) -> Vec<&TypeDeclaration> {
        let mut names = BTreeSet::new();

        for declaration in self
            .types
            .iter()
            .filter(|declaration| declaration.origin.is_none() && declaration.tags.has(OVERLAY_TAG))
        {
            self.add_overlaid(declaration, &mut names);
        }

        for field in self
            .list_own_fields()
            .filter(|field| field.tags.has(OVERLAY_TAG))
        {
            if let Some(declaration) = self.resolve_struct(&field.ty) {
                self.add_overlaid(declaration, &mut names);
            }
        }

        self.types
            .iter()
            .filter(|declaration| {
                declaration.origin.is_none() && names.contains(declaration.name.as_str())
            })
            .collect()
    }

    /// The struct of a field of type `ty`, nullable or not.
    #[must_use]
    pub fn resolve_struct(&self, ty: &TypeRef) -> Option<&TypeDeclaration> {
        match ty.non_null() {
            TypeRef::Declared(name) => self
                .find_declaration(name)
                .filter(|declaration| matches!(declaration.kind, TypeKind::Struct { .. })),
            _ => None,
        }
    }

    /// How a field of an overlay changes `field` of the struct it overlays.
    #[must_use]
    pub fn resolve_overlay_change(&self, field: &Field) -> OverlayChange<'_> {
        if let Some(declaration) = self.resolve_struct(&field.ty) {
            return OverlayChange::Apply(declaration);
        }

        match &field.ty {
            TypeRef::Record { .. } if !field.optional => OverlayChange::MergeEntries,
            _ => OverlayChange::Replace,
        }
    }

    /// The overlay of struct `declaration`, when a field tagged `@overlay` generated it.
    #[must_use]
    pub fn find_overlay(&self, declaration: &TypeDeclaration) -> Option<&TypeDeclaration> {
        self.types
            .iter()
            .find(|other| other.overlay.as_deref() == Some(declaration.name.as_str()))
    }

    /// Declares the overlay of each overlaid struct after the declared types, and changes the type of each field tagged
    /// `@overlay` to its struct's overlay.
    pub(crate) fn add_overlays(&mut self) {
        let overlay_targets = self.resolve_overlaid_structs();
        let overlay_target_names: BTreeSet<String> = overlay_targets
            .iter()
            .map(|declaration| declaration.name.clone())
            .collect();
        let overlays: Vec<TypeDeclaration> = overlay_targets
            .into_iter()
            .map(|declaration| self.create_overlay(declaration, &overlay_target_names))
            .collect();

        for declaration in self
            .types
            .iter_mut()
            .filter(|declaration| declaration.origin.is_none())
        {
            let fields: Vec<&mut Field> = match &mut declaration.kind {
                TypeKind::Struct { fields, .. } => fields.iter_mut().collect(),
                TypeKind::Union(variants) => variants
                    .iter_mut()
                    .flat_map(|variant| match &mut variant.payload {
                        Payload::Fields(fields) => fields.iter_mut().collect(),
                        _ => Vec::new(),
                    })
                    .collect(),
                TypeKind::Enumeration(_) => Vec::new(),
            };

            for field in fields
                .into_iter()
                .filter(|field| field.tags.has(OVERLAY_TAG))
            {
                field.ty = Self::map_overlay_type(&field.ty, &overlay_target_names);
            }
        }

        self.types.extend(overlays);
    }

    fn add_overlaid<'s>(&'s self, declaration: &'s TypeDeclaration, names: &mut BTreeSet<&'s str>) {
        if !names.insert(&declaration.name) {
            return;
        }

        for field in self.resolve_struct_fields(declaration) {
            if let Some(inner) = self.resolve_struct(&field.ty) {
                self.add_overlaid(inner, names);
            }
        }
    }

    /// The overlay of `declaration`: each of its fields, with those it extends, optional and without a default, and
    /// its struct fields' types their structs' overlays. A `flatten` field stays required, since the overlay of its
    /// struct has only optional fields.
    fn create_overlay(
        &self,
        declaration: &TypeDeclaration,
        overlay_target_names: &BTreeSet<String>,
    ) -> TypeDeclaration {
        let fields = self
            .resolve_struct_fields(declaration)
            .into_iter()
            .map(|field| Field {
                optional: !field.flatten,
                ty: Self::map_overlay_type(&field.ty, overlay_target_names),
                default: None,
                ..field.clone()
            })
            .collect();

        TypeDeclaration {
            docs: DocumentationRef::from_lines(vec![format!(
                "Changes to `{}`: each field present replaces the value of the field, or changes it for a struct.",
                declaration.name
            )]),
            tags: TagList::default(),
            name: format!("{}{OVERLAY_SUFFIX}", declaration.name),
            renames: declaration
                .renames
                .as_ref()
                .map(|renames| format!("{renames}{OVERLAY_SUFFIX}")),
            kind: TypeKind::Struct {
                parent: None,
                fields,
            },
            overlay: Some(declaration.name.clone()),
            origin: None,
            span: declaration.span,
        }
    }

    fn map_overlay_type(ty: &TypeRef, overlay_target_names: &BTreeSet<String>) -> TypeRef {
        match ty {
            TypeRef::Declared(name) if overlay_target_names.contains(name) => {
                TypeRef::Declared(format!("{name}{OVERLAY_SUFFIX}"))
            }
            TypeRef::Nullable(inner) => TypeRef::Nullable(Box::new(Self::map_overlay_type(
                inner,
                overlay_target_names,
            ))),
            ty => ty.clone(),
        }
    }
}
