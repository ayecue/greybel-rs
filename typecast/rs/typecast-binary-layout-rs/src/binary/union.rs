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
        let crate_path = self.types.codec().crate_path();
        let codec_path = self.types.codec().codec_path();
        let reader_path = self.types.codec().reader_path();
        let writer_path = self.types.codec().writer_path();
        let ident = name.to_pascal_ident();
        let writes = variants.iter().map(|plan| {
            let index = plan.index;
            let variant = plan.variant.name.to_pascal_ident();
            let guard = self.generate_version_guard(plan.since);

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
        let validated_decode = self.generate_validated_decode(&quote!(#ident), None);

        quote! {
            impl ::typecast_core::Encode<#codec_path> for #ident {
                fn encode(&self, writer: &mut #writer_path) -> ::std::result::Result<(), #crate_path::Error> {
                    match self {
                        #(#writes)*
                    }
                    ::std::result::Result::Ok(())
                }
            }

            impl ::typecast_core::Decode<#codec_path> for #ident {
                fn decode(reader: &mut #reader_path<'_>) -> ::std::result::Result<Self, #crate_path::Error> {
                    ::std::result::Result::Ok(match reader.read_u32()? {
                        #(#reads)*
                        index => {
                            return ::std::result::Result::Err(#crate_path::Error::Decode(#crate_path::DecodeFailure::UnknownVariant { index, name: #name }));
                        }
                    })
                }
            }

            #validated_decode
        }
    }

    fn generate_payload_write(&self, plan: &VariantPlan<'_>) -> TokenStream2 {
        let codec_path = self.types.codec().codec_path();
        let write = quote! { ::typecast_core::Encode::<#codec_path>::encode(value, writer)?; };

        match &plan.variant.payload {
            Payload::Value(ty) => self.types.import_minors().generate_write(ty, write),
            Payload::Unit | Payload::Fields(_) => write,
        }
    }
}
