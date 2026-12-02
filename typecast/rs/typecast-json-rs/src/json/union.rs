use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use typedef_rs::{RustDeclarationBuilder, RustIdent};
use typedef_schema::{Payload, TypeDeclaration, Variant};

use super::JsonCodec;
use super::fields::JsonFieldsCodec;

impl JsonCodec<'_> {
    /// An object with one entry: the variant's text, and its value, its fields' object, or an empty object.
    pub(super) fn generate_union(
        &self,
        declaration: &TypeDeclaration,
        variants: &[Variant],
    ) -> TokenStream2 {
        let name = &declaration.name;
        let ident = name.to_pascal_ident();
        let encode_branches = variants.iter().map(|variant| {
            let key = declaration.to_item_text(&variant.name);
            let variant_ident = variant.name.to_pascal_ident();
            let guard = Self::generate_version_guard(self.additions.resolve_variant_minor(variant));

            match &variant.payload {
                Payload::Unit => quote! {
                    Self::#variant_ident => {
                        #guard
                        writer.write_key(#key);
                        writer.begin_object();
                        writer.end_object();
                    }
                },
                Payload::Value(ty) => {
                    let encode = self.import_minors.generate_write(
                        ty,
                        quote! { ::typecast_core::Encode::<::typecast_json::Json>::encode(value, writer)?; },
                    );

                    quote! {
                        Self::#variant_ident(value) => {
                            #guard
                            writer.write_key(#key);
                            #encode
                        }
                    }
                }
                Payload::Fields(fields) => {
                    let fields: Vec<_> = fields.iter().collect();
                    let bindings =
                        RustDeclarationBuilder::generate_bindings(fields.iter().copied());
                    let encode = JsonFieldsCodec::new(self, &fields).generate_encode(|field| {
                        let binding = field.name.to_binding_ident();

                        quote!(#binding)
                    });

                    quote! {
                        Self::#variant_ident { #bindings } => {
                            #guard
                            writer.write_key(#key);
                            writer.begin_object();
                            #encode
                            writer.end_object();
                        }
                    }
                }
            }
        });
        let mut fields_structs = Vec::new();
        let decode_branches: Vec<_> = variants.iter().map(|variant| {
            let key = declaration.to_item_text(&variant.name);
            let variant_ident = variant.name.to_pascal_ident();

            match &variant.payload {
                Payload::Unit => {
                    let read_object = JsonFieldsCodec::generate_read_object(
                        &quote!(false),
                        &format!("{}.{}", declaration.name, variant.name),
                    );

                    quote! {
                        #key => {
                            #read_object
                            Self::#variant_ident
                        }
                    }
                }
                Payload::Value(ty) => {
                    let shape = self.rust.schema().resolve_shape(ty);
                    let (constant, validation) = self.resolve_validation(&shape);

                    quote! {
                        #key => {
                            #constant
                            Self::#variant_ident(::typecast_core::ValidatedDecode::<::typecast_json::Json>::decode_with_validation(reader, #validation)?)
                        }
                    }
                }
                Payload::Fields(fields) => {
                    let fields: Vec<_> = fields.iter().collect();
                    let codec = JsonFieldsCodec::new(self, &fields);
                    let fields_ident = JsonFieldsCodec::to_fields_ident(&format!("{}{}", declaration.name, variant.name));
                    let initializers = codec.generate_initializers();
                    let read_object = JsonFieldsCodec::generate_read_object(
                        &quote!(fields.decode_field(key, reader)?),
                        &format!("{}.{}", declaration.name, variant.name),
                    );

                    let object = codec
                        .requires_object()
                        .then(|| quote! { let object = reader.begin_value()?; });

                    fields_structs.push(codec.generate_fields_struct(&fields_ident));

                    quote! {
                        #key => {
                            #object
                            let mut fields = #fields_ident::default();
                            #read_object
                            Self::#variant_ident { #initializers }
                        }
                    }
                }
            }
        }).collect();
        let validated_decode = Self::generate_validated_decode(&ident);

        quote! {
            impl ::typecast_core::Encode<::typecast_json::Json> for #ident {
                fn encode(&self, writer: &mut ::typecast_json::JsonWriter) -> ::std::result::Result<(), ::typecast_json::Error> {
                    writer.begin_object();
                    match self {
                        #(#encode_branches)*
                    }
                    writer.end_object();
                    ::std::result::Result::Ok(())
                }
            }

            #(#fields_structs)*

            impl ::typecast_core::Decode<::typecast_json::Json> for #ident {
                fn decode(reader: &mut ::typecast_json::JsonReader<'_>) -> ::std::result::Result<Self, ::typecast_json::Error> {
                    let object = reader.begin_value()?;
                    let mut value = ::std::option::Option::None;
                    let count = reader.read_object(|reader, variant| {
                        if value.is_some() {
                            return ::std::result::Result::Ok(false);
                        }
                        value = ::std::option::Option::Some(match variant {
                            #(#decode_branches)*
                            variant => {
                                reader.begin_value()?;
                                return ::std::result::Result::Err(reader.fail(::typecast_json::DecodeFailure::UnknownVariant {
                                    variant: ::std::borrow::ToOwned::to_owned(variant),
                                    name: #name,
                                }));
                            }
                        });
                        ::std::result::Result::Ok(true)
                    })?;
                    match value {
                        ::std::option::Option::Some(value) if count == 1 => ::std::result::Result::Ok(value),
                        _ => ::std::result::Result::Err(reader.fail_at(object, ::typecast_json::DecodeFailure::VariantCount)),
                    }
                }
            }

            #validated_decode
        }
    }
}
