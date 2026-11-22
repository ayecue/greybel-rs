use proc_macro2::TokenStream;
use quote::quote;
use typedef_schema::{Field, Payload, TypeDeclaration, Variant};

use super::RustDeclarationBuilder;
use crate::type_mapper::names::{RustDocumentation, RustIdent};

impl<'s> RustDeclarationBuilder<'_, 's> {
    pub(super) fn generate_union(
        &self,
        declaration: &'s TypeDeclaration,
        variants: &'s [Variant],
    ) -> TokenStream {
        let docs = declaration.docs.to_doc_attributes();
        let ident = declaration.name.to_pascal_ident();
        let derives = Self::generate_derive_attribute(self.types.resolve_type_derives(declaration));
        let members = variants.iter().map(|variant| {
            let docs = variant.docs.to_doc_attributes();
            let ident = variant.name.to_pascal_ident();

            match &variant.payload {
                Payload::Unit => quote! { #docs #ident },
                Payload::Value(ty) => {
                    let ty = self.types.map_type(&self.types.resolve_shape(ty));

                    quote! { #docs #ident(#ty) }
                }
                Payload::Fields(fields) => {
                    let fields = fields.iter().map(|field| {
                        let docs = field.docs.to_doc_attributes();
                        let ident = field.name.to_snake_ident();
                        let ty = self.types.map_field(field);

                        quote! { #docs #ident: #ty }
                    });

                    quote! { #docs #ident { #(#fields),* } }
                }
            }
        });
        let validations = variants
            .iter()
            .map(|variant| self.generate_variant_validation(variant));
        let validatable = Self::generate_validatable_impl(
            &quote!(#ident),
            None,
            &quote! {
                match self {
                    #(#validations)*
                }
            },
        );
        let metadata = self.generate_union_metadata(declaration, variants);

        quote! {
            #docs
            #derives
            pub enum #ident {
                #(#members,)*
            }

            #validatable

            #metadata
        }
    }

    fn generate_variant_validation(&self, variant: &'s Variant) -> TokenStream {
        let ident = variant.name.to_pascal_ident();

        match &variant.payload {
            Payload::Unit => quote! { Self::#ident => {} },
            Payload::Value(ty) => {
                match self.validation.generate_value_validation(
                    &quote!(value),
                    &self.types.resolve_shape(ty),
                    None,
                ) {
                    Some(validation) => quote! { Self::#ident(value) => { #validation } },
                    None => quote! { Self::#ident(..) => {} },
                }
            }
            Payload::Fields(fields) => {
                let field_list: Vec<&Field> = fields.iter().collect();
                let validation = self
                    .validation
                    .generate_field_validations(&field_list, |field| {
                        let binding = field.name.to_binding_ident();

                        quote!(#binding)
                    });

                if validation.is_empty() {
                    return quote! { Self::#ident { .. } => {} };
                }

                let bindings = Self::generate_bindings(fields);

                quote! {
                    #[allow(unused_variables)]
                    Self::#ident { #bindings } => { #validation }
                }
            }
        }
    }

    /// `Metadata` and `AsValueRef` of a union.
    fn generate_union_metadata(
        &self,
        declaration: &'s TypeDeclaration,
        variants: &'s [Variant],
    ) -> TokenStream {
        let ident = declaration.name.to_pascal_ident();
        let union_tags = self.tags.generate_tags(&declaration.tags);
        let values = variants.iter().map(|variant| {
            let ident = variant.name.to_pascal_ident();
            let name = &variant.name;
            let tags = self.tags.generate_tags(&variant.tags);

            match &variant.payload {
                Payload::Unit => quote! {
                    Self::#ident => ::typedef_core::ValueRef::Variant {
                        name: #name,
                        tags: #tags,
                        fields: &[],
                        values: ::std::vec::Vec::new(),
                    },
                },
                Payload::Value(_) => quote! {
                    Self::#ident(value) => ::typedef_core::ValueRef::Variant {
                        name: #name,
                        tags: #tags,
                        fields: &[],
                        values: ::std::vec![::typedef_core::AsValueRef::as_value_ref(value)],
                    },
                },
                Payload::Fields(fields) => {
                    let bindings = Self::generate_bindings(fields);
                    let field_tags = self
                        .tags
                        .generate_field_tags(&fields.iter().collect::<Vec<_>>());
                    let values = fields.iter().map(|field| {
                        let binding = field.name.to_binding_ident();

                        quote!(::typedef_core::AsValueRef::as_value_ref(#binding))
                    });

                    quote! {
                        Self::#ident { #bindings } => ::typedef_core::ValueRef::Variant {
                            name: #name,
                            tags: #tags,
                            fields: #field_tags,
                            values: ::std::vec![#(#values),*],
                        },
                    }
                }
            }
        });
        let scrutinee = if variants.is_empty() {
            quote!(*self)
        } else {
            quote!(self)
        };

        quote! {
            impl ::typedef_core::Metadata for #ident {
                const TAGS: &'static [::typedef_core::Tag] = #union_tags;
            }

            impl ::typedef_core::AsValueRef for #ident {
                fn as_value_ref(&self) -> ::typedef_core::ValueRef<'_> {
                    match #scrutinee {
                        #(#values)*
                    }
                }
            }
        }
    }
}
