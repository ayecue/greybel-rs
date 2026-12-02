mod enumeration;
mod fields;
pub(crate) mod ref_ident;
mod reference;
mod union;

pub use fields::FieldsCodec;
use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use typecast_binary_layout::{FieldsPlan, TypeContent};
use typedef_rs::{RustCodec, RustDeclarationBuilder, RustIdent};
use typedef_schema::TypeDeclaration;

use crate::type_mapper::{BinaryTypeMapper, Form};

/// Duplex also uses this codec for message structs.
pub struct BinaryCodec<'a> {
    types: &'a BinaryTypeMapper<'a>,
    declares_reference_types: bool,
}

impl<'a> BinaryCodec<'a> {
    pub fn new(types: &'a BinaryTypeMapper<'a>) -> Self {
        Self {
            types,
            declares_reference_types: true,
        }
    }

    /// Generates only this codec's decoding of the borrowed reference types, which another codec of the
    /// same layout declares.
    #[must_use]
    pub fn without_reference_types(mut self) -> Self {
        self.declares_reference_types = false;

        self
    }

    pub fn generate_structure(
        &self,
        ty: &TokenStream2,
        generics: Option<&TokenStream2>,
        fields: &'a FieldsPlan<'a>,
        form: Form,
    ) -> TokenStream2 {
        let crate_path = self.types.codec().crate_path();
        let codec_path = self.types.codec().codec_path();
        let reader_path = self.types.codec().reader_path();
        let writer_path = self.types.codec().writer_path();
        let codec = FieldsCodec::new(self.types, fields, form);
        let write = codec.generate_write(|field| {
            let ident = field.name.to_snake_ident();

            quote!(&self.#ident)
        });
        let read = codec.generate_read();
        let initializers = codec.generate_initializers();
        let validated_decode = self.generate_validated_decode(ty, generics);

        quote! {
            impl #generics ::typecast_core::Encode<#codec_path> for #ty {
                fn encode(&self, writer: &mut #writer_path) -> ::std::result::Result<(), #crate_path::Error> {
                    #write
                    ::std::result::Result::Ok(())
                }
            }

            impl #generics ::typecast_core::Decode<#codec_path> for #ty {
                fn decode(reader: &mut #reader_path<'_>) -> ::std::result::Result<Self, #crate_path::Error> {
                    #read
                    ::std::result::Result::Ok(Self { #initializers })
                }
            }

            #validated_decode
        }
    }

    fn generate_bindings(fields: &FieldsPlan<'_>) -> TokenStream2 {
        RustDeclarationBuilder::generate_bindings(fields.fields().map(|field| field.field))
    }

    fn generate_validated_decode(
        &self,
        ty: &TokenStream2,
        generics: Option<&TokenStream2>,
    ) -> TokenStream2 {
        let crate_path = self.types.codec().crate_path();
        let codec_path = self.types.codec().codec_path();
        let reader_path = self.types.codec().reader_path();

        quote! {
            impl #generics ::typecast_core::ValidatedDecode<#codec_path> for #ty {
                fn decode_with_validation(
                    reader: &mut #reader_path<'_>,
                    _: &::typedef_core::Validation,
                ) -> ::std::result::Result<Self, #crate_path::Error> {
                    ::typecast_core::Decode::<#codec_path>::decode(reader)
                }
            }
        }
    }

    fn generate_version_guard(&self, minor: u16) -> Option<TokenStream2> {
        let crate_path = self.types.codec().crate_path();

        (minor > 0).then(|| {
            quote! {
                if writer.minor() < #minor {
                    return ::std::result::Result::Err(#crate_path::Error::Encode(#crate_path::EncodeFailure::Unavailable));
                }
            }
        })
    }
}

impl RustCodec for BinaryCodec<'_> {
    fn generate_type_items(&self, declaration: &TypeDeclaration) -> TokenStream2 {
        let plan = self
            .types
            .layout()
            .find_type(&declaration.name)
            .expect("the plan has every declared type");
        let name = plan.name();
        let ident = name.to_pascal_ident();
        let codec = match &plan.content {
            TypeContent::Struct(fields) => {
                self.generate_structure(&quote!(#ident), None, fields, Form::Value)
            }
            TypeContent::Union(variants) => self.generate_union(name, variants),
            TypeContent::Enumeration(members) => self.generate_enumeration(name, members),
        };
        let reference = if self.types.is_plain_content(&plan.content) {
            self.generate_borrow_decode(&quote!(#ident))
        } else {
            match &plan.content {
                TypeContent::Struct(fields) => {
                    self.generate_reference(name, fields, &quote!(#ident), Form::Value)
                }
                TypeContent::Union(variants) => {
                    self.generate_reference_union(plan.declaration, variants)
                }
                TypeContent::Enumeration(_) => self.generate_borrow_decode(&quote!(#ident)),
            }
        };

        quote! {
            #codec
            #reference
        }
    }
}
