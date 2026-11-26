use proc_macro2::TokenStream;
use quote::quote;
use syn::Ident;
use typedef_schema::{DocumentationRef, Field, TagList, TypeShape, Value};

use super::RustDeclarationBuilder;
use crate::type_mapper::RustTypeMapper;
use crate::type_mapper::names::{RustDocumentation, RustIdent};

/// A struct to declare: a declared struct, or a struct of a language built on the schema language, such as a duplex
/// message.
pub struct StructItem<'s> {
    pub docs: &'s DocumentationRef,
    pub tags: &'s TagList,
    pub name: &'s str,
    pub fields: Vec<&'s Field>,
}

/// The Rust types a struct declares its fields with: their owned types, or the borrowing forms of a codec.
pub trait FieldTypeMapper<'s> {
    /// The lifetime of the struct when its fields borrow.
    fn resolve_lifetime(&self, fields: &[&'s Field]) -> Option<TokenStream>;

    fn map_field(&self, field: &'s Field) -> TokenStream;
}

impl<'s> FieldTypeMapper<'s> for RustTypeMapper<'s> {
    fn resolve_lifetime(&self, _: &[&'s Field]) -> Option<TokenStream> {
        None
    }

    fn map_field(&self, field: &'s Field) -> TokenStream {
        RustTypeMapper::map_field(self, field)
    }
}

impl<'s> RustDeclarationBuilder<'_, 's> {
    /// The struct `item` with its fields of `field_types`, its derives, `Default`, validation and tag metadata.
    #[must_use]
    pub fn generate_structure(
        &self,
        item: &StructItem<'s>,
        field_types: &dyn FieldTypeMapper<'s>,
    ) -> TokenStream {
        let docs = item.docs.to_doc_attributes();
        let ident = item.name.to_pascal_ident();
        let lifetime = field_types.resolve_lifetime(&item.fields);
        let mut derives = self
            .types
            .resolve_field_derives(item.fields.iter().copied());

        if lifetime.is_some() {
            derives = derives.without_copy();
        }

        let derives = Self::generate_derive_attribute(derives);
        let default_derive = self
            .is_default_derivable(&item.fields)
            .then(|| quote!(#[derive(::std::default::Default)]));
        let members = item.fields.iter().map(|field| {
            let docs = field.docs.to_doc_attributes();
            let ident = field.name.to_snake_ident();
            let ty = field_types.map_field(field);

            quote! { #docs pub #ident: #ty }
        });
        let ty = quote!(#ident #lifetime);
        let validation = self
            .validation
            .generate_field_validations(&item.fields, |field| {
                let ident = field.name.to_snake_ident();

                quote!(&self.#ident)
            });
        let validatable = Self::generate_validatable_impl(&ty, lifetime.as_ref(), &validation);
        let metadata =
            self.tags
                .generate_structure_metadata(&ty, lifetime.as_ref(), item.tags, &item.fields);
        let default = self.generate_default_impl(&ident, lifetime.as_ref(), &item.fields);

        quote! {
            #docs
            #derives
            #default_derive
            pub struct #ident #lifetime {
                #(#members,)*
            }

            #validatable

            #default

            #metadata
        }
    }

    /// Whether every field of a struct defaults to `None` or the `Default` of its type, so the struct derives
    /// `Default`.
    fn is_default_derivable(&self, fields: &[&'s Field]) -> bool {
        let schema = self.types.schema();

        fields.iter().all(|field| {
            if field.flatten {
                return self.has_flatten_default(field);
            }

            match schema.resolve_default(field) {
                Some(default) => matches!(default, Value::Null | Value::StructDefaults),
                None => field.optional,
            }
        })
    }

    /// Whether the struct of the `flatten` field `field` has a `Default`: every one of its fields is optional, has a
    /// default or is a `flatten` field with a `Default`.
    fn has_flatten_default(&self, field: &Field) -> bool {
        let schema = self.types.schema();
        let TypeShape::Struct(name) = schema.resolve_shape(&field.ty) else {
            return false;
        };
        let Some(declaration) = schema.find_declaration(name) else {
            return false;
        };

        schema
            .resolve_struct_fields(declaration)
            .into_iter()
            .all(|field| {
                if field.flatten {
                    self.has_flatten_default(field)
                } else {
                    field.optional || field.default.is_some()
                }
            })
    }

    /// `Default` for a struct whose every field is optional or has a default, unless it derives `Default`.
    fn generate_default_impl(
        &self,
        ident: &Ident,
        lifetime: Option<&TokenStream>,
        fields: &[&'s Field],
    ) -> Option<TokenStream> {
        if self.is_default_derivable(fields) {
            return None;
        }

        let schema = self.types.schema();
        let values: Vec<TokenStream> = fields
            .iter()
            .map(|field| {
                if field.flatten {
                    let name = field.name.to_snake_ident();

                    return self
                        .has_flatten_default(field)
                        .then(|| quote!(#name: ::std::default::Default::default()));
                }

                let default = schema.resolve_default(field);
                let value = match (default, field.optional) {
                    (Some(default), _) => self
                        .types
                        .map_value(&default, &schema.resolve_shape(&field.ty)),
                    (None, true) => quote!(::std::option::Option::None),
                    (None, false) => return None,
                };
                let name = field.name.to_snake_ident();

                Some(quote!(#name: #value))
            })
            .collect::<Option<_>>()?;

        if values.is_empty() {
            return None;
        }

        Some(quote! {
            impl #lifetime ::std::default::Default for #ident #lifetime {
                fn default() -> Self {
                    Self { #(#values),* }
                }
            }
        })
    }
}
