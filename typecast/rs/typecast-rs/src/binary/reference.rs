use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use syn::Ident;
use typecast_binary_layout::{FieldsPlan, PayloadPlan, VariantPlan};
use typedef_rs::{RustDeclarationBuilder, RustDocumentation, RustIdent};
use typedef_schema::TypeDeclaration;

use super::{BinaryCodec, FieldsCodec};
use crate::binary::ref_ident::RefIdent;
use crate::type_mapper::Form;

impl<'a> BinaryCodec<'a> {
    /// Generates `BorrowDecode` for `ty`, delegating to owned decoding if no input is borrowed.
    pub fn borrow_decode(ty: &TokenStream2) -> TokenStream2 {
        quote! {
            impl<'de> ::typecast_core::BorrowDecode<'de, ::typecast_binary::Binary> for #ty {
                fn decode_ref(reader: &mut ::typecast_binary::BinaryReader<'de>) -> ::std::result::Result<Self, ::typecast_binary::Error> {
                    <Self as ::typecast_core::Decode<::typecast_binary::Binary>>::decode(reader)
                }

                fn decode_ref_with_validation(
                    reader: &mut ::typecast_binary::BinaryReader<'de>,
                    validation: &::typedef_core::Validation,
                ) -> ::std::result::Result<Self, ::typecast_binary::Error> {
                    <Self as ::typecast_core::ValidatedDecode<::typecast_binary::Binary>>::decode_with_validation(reader, validation)
                }
            }
        }
    }

    /// Generates the `Ref` form for struct or message `name` with owned representation `owned_ty` and conversion form
    /// `form`.
    pub fn generate_reference(
        &self,
        name: &str,
        fields: &'a FieldsPlan<'a>,
        owned_ty: &TokenStream2,
        form: Form,
    ) -> TokenStream2 {
        let ident = name.to_ref_ident();
        let owned_ident = name.to_pascal_ident();
        let docs = format!(" A `{owned_ident}` borrowing the bytes it was read from.");
        let derives = RustDeclarationBuilder::generate_derive_attribute(
            self.types
                .rust()
                .resolve_field_derives(fields.fields().map(|field| field.field))
                .without_copy(),
        );
        let members = fields.fields().map(|field| {
            let docs = field.field.docs.to_doc_attributes();
            let ident = field.field.name.to_snake_ident();
            let ty = self.types.map_field(field, Form::Ref);

            quote! { #docs pub #ident: #ty }
        });
        let codec = FieldsCodec::new(self.types, fields, Form::Ref);
        let read = codec.read();
        let construct = codec.construct();
        let into_owned = codec.generate_owned_fields(form, |field| {
            let ident = field.name.to_snake_ident();

            quote!(self.#ident)
        });
        let decode = Self::generate_reference_decode(
            &ident,
            &quote! {
                #read
                ::std::result::Result::Ok(Self { #construct })
            },
        );

        quote! {
            #[doc = #docs]
            #derives
            pub struct #ident<'a> {
                #(#members,)*
            }

            #decode

            impl<'a> #ident<'a> {
                /// Copies borrowed data into the decoded owned value.
                #[must_use]
                pub fn into_owned(self) -> #owned_ty {
                    #owned_ident { #into_owned }
                }
            }
        }
    }

    pub(super) fn generate_reference_union(
        &self,
        declaration: &'a TypeDeclaration,
        variants: &'a [VariantPlan<'a>],
    ) -> TokenStream2 {
        let name = declaration.name.as_str();
        let ident = name.to_ref_ident();
        let owned_name = name.to_pascal_ident();
        let docs = format!(" A `{owned_name}` borrowing the bytes it was read from.");
        let derives = RustDeclarationBuilder::generate_derive_attribute(
            self.types
                .rust()
                .resolve_type_derives(declaration)
                .without_copy(),
        );
        let members = variants.iter().map(|plan| {
            let docs = plan.variant.docs.to_doc_attributes();
            let ident = plan.variant.name.to_pascal_ident();

            match &plan.payload {
                PayloadPlan::Unit => quote! { #docs #ident },
                PayloadPlan::Value(ty) => {
                    let ty = self.types.map_reference(ty);

                    quote! { #docs #ident(#ty) }
                }
                PayloadPlan::Fields(fields) => {
                    let fields = fields.fields().map(|field| {
                        let docs = field.field.docs.to_doc_attributes();
                        let ident = field.field.name.to_snake_ident();
                        let ty = self.types.map_field(field, Form::Ref);

                        quote! { #docs #ident: #ty }
                    });

                    quote! { #docs #ident { #(#fields),* } }
                }
            }
        });
        let reads = variants.iter().map(|plan| {
            let index = plan.index;
            let variant = plan.variant.name.to_pascal_ident();

            match &plan.payload {
                PayloadPlan::Unit => quote! { #index => Self::#variant, },
                PayloadPlan::Value(shape) => {
                    let read = self.types.generate_validated_read(shape, None, Form::Ref);

                    quote! { #index => Self::#variant(#read), }
                }
                PayloadPlan::Fields(fields) => {
                    let codec = FieldsCodec::new(self.types, fields, Form::Ref);
                    let read = codec.read();
                    let construct = codec.construct();

                    quote! {
                        #index => {
                            #read
                            Self::#variant { #construct }
                        }
                    }
                }
            }
        });
        let owns = variants.iter().map(|plan| {
            let variant = plan.variant.name.to_pascal_ident();

            match &plan.payload {
                PayloadPlan::Unit => quote! { Self::#variant => #owned_name::#variant, },
                PayloadPlan::Value(ty) => {
                    let value = self.types.to_owned_value(&quote!(value), ty, Form::Value);

                    quote! { Self::#variant(value) => #owned_name::#variant(#value), }
                }
                PayloadPlan::Fields(fields) => {
                    let codec = FieldsCodec::new(self.types, fields, Form::Ref);
                    let bindings = Self::generate_bindings(fields);
                    let into_owned = codec.generate_owned_fields(Form::Value, |field| {
                        let binding = field.name.to_binding_ident();

                        quote!(#binding)
                    });

                    quote! { Self::#variant { #bindings } => #owned_name::#variant { #into_owned }, }
                }
            }
        });
        let decode = Self::generate_reference_decode(
            &ident,
            &quote! {
                ::std::result::Result::Ok(match reader.read_u32()? {
                    #(#reads)*
                    index => {
                        return ::std::result::Result::Err(::typecast_binary::Error::Decode(::typecast_binary::DecodeFailure::UnknownVariant { index, name: #name }));
                    }
                })
            },
        );
        let owned_ty = self.types.rust().map_declared_type(name);

        quote! {
            #[doc = #docs]
            #derives
            pub enum #ident<'a> {
                #(#members,)*
            }

            #decode

            impl<'a> #ident<'a> {
                /// Copies borrowed data into the decoded owned value.
                #[must_use]
                pub fn into_owned(self) -> #owned_ty {
                    match self {
                        #(#owns)*
                    }
                }
            }
        }
    }

    fn generate_reference_decode(ident: &Ident, read: &TokenStream2) -> TokenStream2 {
        quote! {
            impl<'a> ::typecast_core::BorrowDecode<'a, ::typecast_binary::Binary> for #ident<'a> {
                fn decode_ref(reader: &mut ::typecast_binary::BinaryReader<'a>) -> ::std::result::Result<Self, ::typecast_binary::Error> {
                    #read
                }

                fn decode_ref_with_validation(
                    reader: &mut ::typecast_binary::BinaryReader<'a>,
                    _: &::typedef_core::Validation,
                ) -> ::std::result::Result<Self, ::typecast_binary::Error> {
                    <Self as ::typecast_core::BorrowDecode<'a, ::typecast_binary::Binary>>::decode_ref(reader)
                }
            }
        }
    }
}
