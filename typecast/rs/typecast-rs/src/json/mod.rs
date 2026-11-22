mod enumeration;
mod fields;
mod union;

use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use typedef_rs::{RustCodec, RustIdent, RustTypeMapper, RustValidation};
use typedef_schema::{AdditionTable, TypeDeclaration, TypeKind, TypeShape};

use self::fields::JsonFieldsCodec;

/// The JSON codec of declared types: `Encode`, `Decode` and `ValidatedDecode` of typecast-json's `Json`, and
/// `JsonStruct` for structs, which `flatten` fields of them use.
pub struct JsonCodec<'a> {
    rust: &'a RustTypeMapper<'a>,
    validation: &'a RustValidation<'a>,
    additions: &'a AdditionTable,
}

impl<'a> JsonCodec<'a> {
    pub fn new(
        rust: &'a RustTypeMapper<'a>,
        validation: &'a RustValidation<'a>,
        additions: &'a AdditionTable,
    ) -> Self {
        Self {
            rust,
            validation,
            additions,
        }
    }

    fn generate_structure(&self, declaration: &TypeDeclaration) -> TokenStream2 {
        let ident = declaration.name.to_pascal_ident();
        let fields = self.rust.schema().resolve_struct_fields(declaration);
        let codec = JsonFieldsCodec::new(self, &fields);
        let fields_ident = JsonFieldsCodec::to_fields_ident(&declaration.name);
        let encode = codec.generate_encode(|field| {
            let ident = field.name.to_snake_ident();

            quote!(&self.#ident)
        });
        let fields_struct = codec.generate_fields_struct(&fields_ident);
        let initializers = codec.generate_initializers();
        let read_object = JsonFieldsCodec::generate_read_object(
            &quote!(<Self as ::typecast_json::JsonStruct>::decode_field(
                &mut fields,
                key,
                reader
            )?),
            declaration.message_name(),
        );
        let validated_decode = Self::generate_validated_decode(&ident);
        let (reader, object) = if codec.requires_object() {
            (quote!(reader), quote!(object))
        } else {
            (quote!(_), quote!(_))
        };

        quote! {
            #fields_struct

            impl ::typecast_json::JsonStruct for #ident {
                type FieldTable = #fields_ident;

                fn encode_fields(&self, writer: &mut ::typecast_json::JsonWriter) -> ::std::result::Result<(), ::typecast_json::Error> {
                    #encode
                    ::std::result::Result::Ok(())
                }

                fn decode_field(fields: &mut #fields_ident, key: &str, reader: &mut ::typecast_json::JsonReader<'_>) -> ::std::result::Result<bool, ::typecast_json::Error> {
                    fields.decode_field(key, reader)
                }

                fn finish_fields(fields: #fields_ident, #reader: &::typecast_json::JsonReader<'_>, #object: ::typecast_json::JsonOffset) -> ::std::result::Result<Self, ::typecast_json::Error> {
                    ::std::result::Result::Ok(Self { #initializers })
                }
            }

            impl ::typecast_core::Encode<::typecast_json::Json> for #ident {
                fn encode(&self, writer: &mut ::typecast_json::JsonWriter) -> ::std::result::Result<(), ::typecast_json::Error> {
                    writer.begin_object();
                    ::typecast_json::JsonStruct::encode_fields(self, writer)?;
                    writer.end_object();
                    ::std::result::Result::Ok(())
                }
            }

            impl ::typecast_core::Decode<::typecast_json::Json> for #ident {
                fn decode(reader: &mut ::typecast_json::JsonReader<'_>) -> ::std::result::Result<Self, ::typecast_json::Error> {
                    let object = reader.begin_value()?;
                    let mut fields = #fields_ident::default();
                    #read_object
                    <Self as ::typecast_json::JsonStruct>::finish_fields(fields, reader, object)
                }
            }

            #validated_decode
        }
    }

    /// `&VALIDATION` for a value of `shape`, with the constant declared before it when the shape has requirements.
    fn resolve_validation(&self, shape: &TypeShape<'_>) -> (TokenStream2, TokenStream2) {
        if !self.validation.requires(shape) {
            return (
                TokenStream2::new(),
                quote!(&::typedef_core::Validation::Any),
            );
        }

        let validation = self.validation.generate_validation(shape);

        (
            quote!(const VALIDATION: ::typedef_core::Validation = #validation;),
            quote!(&VALIDATION),
        )
    }

    fn generate_validated_decode(ident: &syn::Ident) -> TokenStream2 {
        quote! {
            impl ::typecast_core::ValidatedDecode<::typecast_json::Json> for #ident {
                fn decode_with_validation(
                    reader: &mut ::typecast_json::JsonReader<'_>,
                    _: &::typedef_core::Validation,
                ) -> ::std::result::Result<Self, ::typecast_json::Error> {
                    ::typecast_core::Decode::<::typecast_json::Json>::decode(reader)
                }
            }
        }
    }

    fn generate_version_guard(minor: u16) -> Option<TokenStream2> {
        (minor > 0).then(|| {
            quote! {
                if writer.minor() < #minor {
                    return ::std::result::Result::Err(::typecast_json::Error::Encode(::typecast_json::EncodeFailure::Unavailable));
                }
            }
        })
    }
}

impl RustCodec for JsonCodec<'_> {
    fn generate_type_items(&self, declaration: &TypeDeclaration) -> TokenStream2 {
        match &declaration.kind {
            TypeKind::Struct { .. } => self.generate_structure(declaration),
            TypeKind::Union(variants) => self.generate_union(declaration, variants),
            TypeKind::Enumeration(members) => self.generate_enumeration(declaration, members),
        }
    }
}
