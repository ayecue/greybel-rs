use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use typecast_binary_layout::{PayloadPlan, VariantPlan};
use typedef_rs::RustIdent;
use typedef_schema::Payload;

use super::{BinaryCodec, FieldsCodec};
use crate::type_mapper::Form;

impl<'a> BinaryCodec<'a> {
    pub(super) fn generate_union(
        &self,
        name: &str,
        variants: &'a [VariantPlan<'a>],
    ) -> TokenStream2 {
        let ident = name.to_pascal_ident();
        let writes = variants.iter().map(|plan| {
            let index = plan.index;
            let variant = plan.variant.name.to_pascal_ident();
            let guard = Self::generate_version_guard(plan.since);

            match &plan.payload {
                PayloadPlan::Unit => quote! {
                    Self::#variant => {
                        #guard
                        writer.write_u32(#index);
                    }
                },
                PayloadPlan::Value(_) => {
                    let write = self.generate_payload_write(plan);

                    quote! {
                        Self::#variant(value) => {
                            #guard
                            writer.write_u32(#index);
                            #write
                        }
                    }
                }
                PayloadPlan::Fields(fields) => {
                    let codec = FieldsCodec::new(self.types, fields, Form::Value);
                    let bindings = Self::generate_bindings(fields);
                    let write = codec.generate_write(|field| {
                        let binding = field.name.to_binding_ident();

                        quote!(#binding)
                    });

                    quote! {
                        Self::#variant { #bindings } => {
                            #guard
                            writer.write_u32(#index);
                            #write
                        }
                    }
                }
            }
        });
        let reads = variants.iter().map(|plan| {
            let index = plan.index;
            let variant = plan.variant.name.to_pascal_ident();

            match &plan.payload {
                PayloadPlan::Unit => quote! { #index => Self::#variant, },
                PayloadPlan::Value(shape) => {
                    let read = self.types.generate_validated_read(shape, None, Form::Value);
                    let read = match &plan.variant.payload {
                        Payload::Value(ty) => self.types.import_minors().generate_read(ty, read),
                        Payload::Unit | Payload::Fields(_) => read,
                    };

                    quote! { #index => Self::#variant(#read), }
                }
                PayloadPlan::Fields(fields) => {
                    let codec = FieldsCodec::new(self.types, fields, Form::Value);
                    let read = codec.generate_read();
                    let initializers = codec.generate_initializers();

                    quote! {
                        #index => {
                            #read
                            Self::#variant { #initializers }
                        }
                    }
                }
            }
        });
        let validated_decode = Self::generate_validated_decode(&quote!(#ident), None);

        quote! {
            impl ::typecast_core::Encode<::typecast_binary::Binary> for #ident {
                fn encode(&self, writer: &mut ::typecast_binary::BinaryWriter) -> ::std::result::Result<(), ::typecast_binary::Error> {
                    match self {
                        #(#writes)*
                    }
                    ::std::result::Result::Ok(())
                }
            }

            impl ::typecast_core::Decode<::typecast_binary::Binary> for #ident {
                fn decode(reader: &mut ::typecast_binary::BinaryReader<'_>) -> ::std::result::Result<Self, ::typecast_binary::Error> {
                    ::std::result::Result::Ok(match reader.read_u32()? {
                        #(#reads)*
                        index => {
                            return ::std::result::Result::Err(::typecast_binary::Error::Decode(::typecast_binary::DecodeFailure::UnknownVariant { index, name: #name }));
                        }
                    })
                }
            }

            #validated_decode
        }
    }

    fn generate_payload_write(&self, plan: &VariantPlan<'_>) -> TokenStream2 {
        let write = quote! { ::typecast_core::Encode::<::typecast_binary::Binary>::encode(value, writer)?; };

        match &plan.variant.payload {
            Payload::Value(ty) => self.types.import_minors().generate_write(ty, write),
            Payload::Unit | Payload::Fields(_) => write,
        }
    }
}
