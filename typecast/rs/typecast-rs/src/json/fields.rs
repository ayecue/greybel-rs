use proc_macro2::TokenStream as TokenStream2;
use quote::{format_ident, quote};
use syn::Ident;
use typedef_rs::RustIdent;
use typedef_schema::{Field, Name};

use super::JsonCodec;

/// The JSON entries of the fields of a struct or union variant. Reading collects the values of the entries in one
/// pass into a field table, `<Type>JsonFieldTable`, and builds the value from it with the defaults of absent fields.
pub(super) struct JsonFieldsCodec<'c, 'a> {
    codec: &'c JsonCodec<'a>,
    fields: &'c [&'c Field],
}

impl<'c, 'a> JsonFieldsCodec<'c, 'a> {
    pub(super) fn new(codec: &'c JsonCodec<'a>, fields: &'c [&'c Field]) -> Self {
        Self { codec, fields }
    }

    /// The name of the field table of the type `name`, such as `SettingsJsonFieldTable`.
    pub(super) fn to_fields_ident(name: &str) -> Ident {
        format_ident!("{}JsonFieldTable", Name::of_pascal(name).to_pascal())
    }

    /// Writes each field after its key; `access` is a reference to the field's value.
    pub(super) fn generate_encode(&self, access: impl Fn(&Field) -> TokenStream2) -> TokenStream2 {
        let entries = self.fields.iter().map(|field| {
            let value = access(field);
            let key = Self::to_key(field);
            let entry = if field.flatten {
                quote! { ::typecast_json::JsonStruct::encode_fields(#value, writer)?; }
            } else if field.optional {
                quote! {
                    if let ::std::option::Option::Some(value) = #value {
                        writer.write_key(#key);
                        ::typecast_core::Encode::<::typecast_json::Json>::encode(value, writer)?;
                    }
                }
            } else {
                quote! {
                    writer.write_key(#key);
                    ::typecast_core::Encode::<::typecast_json::Json>::encode(#value, writer)?;
                }
            };

            match self.codec.additions.resolve_field_minor(field) {
                0 => entry,
                since => quote! {
                    if writer.minor() >= #since {
                        #entry
                    }
                },
            }
        });

        quote! { #(#entries)* }
    }

    /// The field table `ident` with a slot for the value of each field, and its `decode_field`, which reads the
    /// entry `key` into its slot or returns `false` when `key` isn't a field.
    pub(super) fn generate_fields_struct(&self, ident: &Ident) -> TokenStream2 {
        let schema = self.codec.rust.schema();
        let slots = self.fields.iter().map(|field| {
            let name = field.name.to_snake_ident();
            let ty = self.codec.rust.map_type(&schema.resolve_shape(&field.ty));

            if field.flatten {
                quote! { #name: <#ty as ::typecast_json::JsonStruct>::FieldTable }
            } else {
                quote! { #name: ::std::option::Option<#ty> }
            }
        });
        let arms = self
            .fields
            .iter()
            .filter(|field| !field.flatten)
            .map(|field| {
                let name = field.name.to_snake_ident();
                let key = Self::to_key(field);
                let (constant, validation) = self
                    .codec
                    .resolve_validation(&schema.resolve_shape(&field.ty));

                quote! {
                    #key => {
                        #constant
                        reader.read_field(&mut self.#name, key, #validation)?;
                    }
                }
            });
        let flatten_arms = self.fields.iter().filter(|field| field.flatten).map(|field| {
            let name = field.name.to_snake_ident();
            let ty = self.codec.rust.map_type(&schema.resolve_shape(&field.ty));

            quote! {
                if <#ty as ::typecast_json::JsonStruct>::decode_field(&mut self.#name, key, reader)? {
                    return ::std::result::Result::Ok(true);
                }
            }
        });

        quote! {
            #[doc(hidden)]
            #[derive(::std::default::Default)]
            pub struct #ident {
                #(#slots,)*
            }

            impl #ident {
                fn decode_field(&mut self, key: &str, reader: &mut ::typecast_json::JsonReader<'_>) -> ::std::result::Result<bool, ::typecast_json::Error> {
                    match key {
                        #(#arms)*
                        _ => {
                            #(#flatten_arms)*
                            return ::std::result::Result::Ok(false);
                        }
                    }
                    ::std::result::Result::Ok(true)
                }
            }
        }
    }

    /// Whether building the value of the fields reads `reader` and `object`: for a required field without a default,
    /// whose absence fails at the object, or a `flatten` field.
    pub(super) fn requires_object(&self) -> bool {
        let schema = self.codec.rust.schema();

        self.fields.iter().any(|field| {
            field.flatten || (!field.optional && schema.resolve_default(field).is_none())
        })
    }

    /// The initializers `field: value` taking each field from the field table `fields`: its value, its default, or
    /// a missing-field error at `object`.
    pub(super) fn generate_initializers(&self) -> TokenStream2 {
        let schema = self.codec.rust.schema();
        let initializers = self.fields.iter().map(|field| {
            let name = field.name.to_snake_ident();

            if field.flatten {
                let ty = self.codec.rust.map_type(&schema.resolve_shape(&field.ty));

                return quote! {
                    #name: <#ty as ::typecast_json::JsonStruct>::finish_fields(fields.#name, reader, object)?
                };
            }

            let shape = schema.resolve_shape(&field.ty);
            let default = schema
                .resolve_default(field)
                .filter(|_| !field.optional)
                .map(|default| self.codec.rust.map_value(&default, &shape));
            let key = Self::to_key(field);

            match default {
                Some(default) => quote! { #name: fields.#name.unwrap_or_else(|| #default) },
                None if field.optional => quote! { #name: fields.#name },
                None => quote! {
                    #name: match fields.#name {
                        ::std::option::Option::Some(value) => value,
                        ::std::option::Option::None => {
                            return ::std::result::Result::Err(reader.fail_at(object, ::typecast_json::DecodeFailure::MissingField(#key)));
                        }
                    }
                },
            }
        });

        quote! { #(#initializers),* }
    }

    /// Reads the object at `reader` into `fields`, a field table, with `decode_field`; an entry that isn't a field
    /// is skipped, or fails as an unknown field of `name` when the reader rejects unknown fields.
    pub(super) fn generate_read_object(decode_field: &TokenStream2, name: &str) -> TokenStream2 {
        quote! {
            reader.read_object(|reader, key| {
                if #decode_field {
                    return ::std::result::Result::Ok(true);
                }
                if reader.rejects_unknown_fields() {
                    return ::std::result::Result::Err(reader.fail_key(::typecast_json::DecodeFailure::UnknownField {
                        field: ::std::borrow::ToOwned::to_owned(key),
                        name: #name,
                    }));
                }
                ::std::result::Result::Ok(false)
            })?;
        }
    }

    fn to_key(field: &Field) -> String {
        Name::of_snake(&field.name).to_camel()
    }
}
