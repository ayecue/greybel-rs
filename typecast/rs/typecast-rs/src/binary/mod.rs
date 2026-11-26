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
}

impl<'a> BinaryCodec<'a> {
    pub fn new(types: &'a BinaryTypeMapper<'a>) -> Self {
        Self { types }
    }

    pub fn generate_structure(
        &self,
        ty: &TokenStream2,
        generics: Option<&TokenStream2>,
        fields: &'a FieldsPlan<'a>,
        form: Form,
    ) -> TokenStream2 {
        let codec = FieldsCodec::new(self.types, fields, form);
        let write = codec.generate_write(|field| {
            let ident = field.name.to_snake_ident();

            quote!(&self.#ident)
        });
        let read = codec.generate_read();
        let initializers = codec.generate_initializers();
        let validated_decode = Self::generate_validated_decode(ty, generics);

        quote! {
            impl #generics ::typecast_core::Encode<::typecast_binary::Binary> for #ty {
                fn encode(&self, writer: &mut ::typecast_binary::BinaryWriter) -> ::std::result::Result<(), ::typecast_binary::Error> {
                    #write
                    ::std::result::Result::Ok(())
                }
            }

            impl #generics ::typecast_core::Decode<::typecast_binary::Binary> for #ty {
                fn decode(reader: &mut ::typecast_binary::BinaryReader<'_>) -> ::std::result::Result<Self, ::typecast_binary::Error> {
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
        ty: &TokenStream2,
        generics: Option<&TokenStream2>,
    ) -> TokenStream2 {
        quote! {
            impl #generics ::typecast_core::ValidatedDecode<::typecast_binary::Binary> for #ty {
                fn decode_with_validation(
                    reader: &mut ::typecast_binary::BinaryReader<'_>,
                    _: &::typedef_core::Validation,
                ) -> ::std::result::Result<Self, ::typecast_binary::Error> {
                    ::typecast_core::Decode::<::typecast_binary::Binary>::decode(reader)
                }
            }
        }
    }

    fn generate_version_guard(minor: u16) -> Option<TokenStream2> {
        (minor > 0).then(|| {
            quote! {
                if writer.minor() < #minor {
                    return ::std::result::Result::Err(::typecast_binary::Error::Encode(::typecast_binary::EncodeFailure::Unavailable));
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
            TypeContent::Enumeration(members) => Self::generate_enumeration(name, members),
        };
        let reference = if self.types.is_plain_content(&plan.content) {
            Self::generate_borrow_decode(&quote!(#ident))
        } else {
            match &plan.content {
                TypeContent::Struct(fields) => {
                    self.generate_reference(name, fields, &quote!(#ident), Form::Value)
                }
                TypeContent::Union(variants) => {
                    self.generate_reference_union(plan.declaration, variants)
                }
                TypeContent::Enumeration(_) => Self::generate_borrow_decode(&quote!(#ident)),
            }
        };

        quote! {
            #codec
            #reference
        }
    }
}
