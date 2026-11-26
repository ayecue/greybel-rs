mod enumeration;
pub(crate) mod metadata;
mod overlay;
mod structure;
mod union;
pub(crate) mod validation;

use proc_macro2::TokenStream;
use quote::quote;
pub use structure::{FieldTypeMapper, StructItem};
use typedef_schema::{Constant, Field, TypeDeclaration, TypeKind};

use crate::codec::RustCodec;
use crate::declarations::metadata::RustMetadata;
use crate::declarations::validation::RustValidation;
use crate::type_mapper::names::{RustDocumentation, RustIdent};
use crate::type_mapper::{DeriveSet, RustTypeMapper};

/// The Rust declarations of a schema's types and constants: each type with its derives, `Default`, validation and
/// tag metadata, followed by what each codec adds to it.
pub struct RustDeclarationBuilder<'r, 's> {
    types: &'r RustTypeMapper<'s>,
    validation: &'r RustValidation<'s>,
    tags: RustMetadata<'s>,
    codecs: Vec<&'r dyn RustCodec>,
}

impl<'r, 's> RustDeclarationBuilder<'r, 's> {
    #[must_use]
    pub fn new(types: &'r RustTypeMapper<'s>, validation: &'r RustValidation<'s>) -> Self {
        Self {
            types,
            validation,
            tags: RustMetadata::new(types.schema()),
            codecs: Vec::new(),
        }
    }

    /// Adds `codec`'s items to each declared type.
    #[must_use]
    pub fn with_codec(mut self, codec: &'r dyn RustCodec) -> Self {
        self.codecs.push(codec);

        self
    }

    /// The schema's constants, then its types, without those it imports.
    #[must_use]
    pub fn generate_declarations(&self) -> TokenStream {
        let schema = self.types.schema();
        let constants = schema
            .constants()
            .iter()
            .filter(|constant| constant.origin.is_none())
            .map(|constant| self.generate_constant(constant));
        let declarations = schema
            .types()
            .iter()
            .filter(|declaration| declaration.origin.is_none())
            .map(|declaration| self.generate_declaration(declaration));

        quote! {
            #(#constants)*
            #(#declarations)*
        }
    }

    /// `declaration` and the items each codec adds to it.
    #[must_use]
    pub fn generate_declaration(&self, declaration: &'s TypeDeclaration) -> TokenStream {
        let item = match &declaration.kind {
            TypeKind::Struct { .. } => self.generate_structure(
                &StructItem {
                    docs: &declaration.docs,
                    tags: &declaration.tags,
                    name: &declaration.name,
                    fields: self.types.schema().resolve_struct_fields(declaration),
                },
                self.types,
            ),
            TypeKind::Union(variants) => self.generate_union(declaration, variants),
            TypeKind::Enumeration(members) => self.generate_enumeration(declaration, members),
        };
        let apply = declaration
            .overlay
            .as_deref()
            .and_then(|original| self.types.schema().find_declaration(original))
            .map(|original| self.generate_overlay_apply(declaration, original));
        let codec_items = self
            .codecs
            .iter()
            .map(|codec| codec.generate_type_items(declaration));

        quote! {
            #item
            #apply
            #(#codec_items)*
        }
    }

    #[must_use]
    pub fn generate_constant(&self, constant: &'s Constant) -> TokenStream {
        let schema = self.types.schema();
        let docs = constant.docs.to_doc_attributes();
        let ident = constant.name.to_ident();
        let shape = schema.resolve_shape(&constant.ty);
        let ty = self.types.map_constant_type(&shape);
        let value = schema
            .resolve_value(&constant.value, &constant.ty)
            .expect("SchemaCheck verifies that constants match their types");
        let value = self.types.map_constant_value(&value, &shape);

        quote! {
            #docs
            pub const #ident: #ty = #value;
        }
    }

    /// The pattern `Self::Variant { field: field_field, … }` of `fields`.
    #[must_use]
    pub fn generate_bindings<'f>(fields: impl IntoIterator<Item = &'f Field>) -> TokenStream {
        let fields = fields.into_iter().map(|field| {
            let ident = field.name.to_snake_ident();
            let binding = field.name.to_binding_ident();

            quote! { #ident: #binding }
        });

        quote! { #(#fields),* }
    }

    #[must_use]
    pub fn generate_derive_attribute(derives: DeriveSet) -> TokenStream {
        let copy = derives.copy.then(|| quote!(, ::std::marker::Copy));
        let eq = derives
            .eq
            .then(|| quote!(, ::std::cmp::Eq, ::std::hash::Hash));

        quote! {
            #[derive(::std::fmt::Debug, ::std::clone::Clone, ::std::cmp::PartialEq #copy #eq)]
        }
    }

    fn generate_validatable_impl(
        ty: &TokenStream,
        generics: Option<&TokenStream>,
        validation: &TokenStream,
    ) -> TokenStream {
        quote! {
            impl #generics ::typedef_core::Validatable for #ty {
                fn validate(&self, _: &::typedef_core::Validation) -> ::std::result::Result<(), ::typedef_core::ValidationError> {
                    #validation
                    ::std::result::Result::Ok(())
                }
            }
        }
    }
}
