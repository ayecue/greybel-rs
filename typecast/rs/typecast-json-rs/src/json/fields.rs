use proc_macro2::TokenStream as TokenStream2;
use quote::{format_ident, quote};
use syn::Ident;
use typedef_rs::RustIdent;
use typedef_schema::{Field, FillSource, Name};

use super::JsonCodec;

pub(super) struct JsonFieldsCodec<'c, 'a> {
    codec: &'c JsonCodec<'a>,
    fields: &'c [&'c Field],
}

impl<'c, 'a> JsonFieldsCodec<'c, 'a> {
    pub(super) fn new(codec: &'c JsonCodec<'a>, fields: &'c [&'c Field]) -> Self {
        Self { codec, fields }
    }

    pub(super) fn to_fields_ident(name: &str) -> Ident {
        format_ident!("{}JsonFieldTable", Name::from_pascal(name).to_pascal())
    }

    pub(super) fn generate_encode(&self, access: impl Fn(&Field) -> TokenStream2) -> TokenStream2 {
        let entries = self.fields.iter().map(|field| {
            let value = access(field);
            let key = Self::to_key(field);
            let imports = &self.codec.import_minors;
            let entry = if field.flatten {
                imports.generate_write(
                    &field.ty,
                    quote! { ::typecast_json::JsonStruct::encode_fields(#value, writer)?; },
                )
            } else if field.optional {
                let encode = imports.generate_write(
                    &field.ty,
                    quote! { ::typecast_core::Encode::<::typecast_json::Json>::encode(value, writer)?; },
                );

                quote! {
                    if let ::std::option::Option::Some(value) = #value {
                        writer.write_key(#key);
                        #encode
                    }
                }
            } else {
                let encode = imports.generate_write(
                    &field.ty,
                    quote! { ::typecast_core::Encode::<::typecast_json::Json>::encode(#value, writer)?; },
                );

                quote! {
                    writer.write_key(#key);
                    #encode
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
        let branches = self
            .fields
            .iter()
            .filter(|field| !field.flatten)
            .map(|field| {
                let name = field.name.to_snake_ident();
                let key = Self::to_key(field);
                let previous_key = field
                    .to_json_previous_key()
                    .map(|previous_key| quote!(| #previous_key));
                let (constant, validation) = self
                    .codec
                    .resolve_validation(&schema.resolve_shape(&field.ty));

                quote! {
                    #key #previous_key => {
                        #constant
                        reader.read_field(&mut self.#name, #validation)?;
                    }
                }
            });
        let flatten_branches = self.fields.iter().filter(|field| field.flatten).map(|field| {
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
                        #(#branches)*
                        _ => {
                            #(#flatten_branches)*
                            return ::std::result::Result::Ok(false);
                        }
                    }
                    ::std::result::Result::Ok(true)
                }
            }
        }
    }

    pub(super) fn requires_object(&self) -> bool {
        let schema = self.codec.rust.schema();

        self.fields.iter().any(|field| {
            field.flatten || (!field.optional && schema.resolve_default(field).is_none())
        })
    }

    pub(super) fn generate_initializers(&self) -> TokenStream2 {
        let schema = self.codec.rust.schema();
        let fills = self
            .fields
            .iter()
            .filter(|field| field.fill.is_some())
            .map(|field| self.generate_fill(field));
        let initializers = self.fields.iter().filter(|field| field.fill.is_none()).map(|field| {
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

        quote! { #(#fills,)* #(#initializers),* }
    }

    fn generate_fill(&self, field: &Field) -> TokenStream2 {
        let schema = self.codec.rust.schema();
        let name = field.name.to_snake_ident();
        let shape = schema.resolve_shape(&field.ty);
        let map_literal = |literal| {
            let value = schema
                .resolve_value(literal, &field.ty)
                .expect("a fill literal has the field's type");

            self.codec.rust.map_value(&value, &shape)
        };
        let value = match field.fill.as_ref().expect("a fill field") {
            FillSource::Constant(literal) => map_literal(literal),
            FillSource::Copy(source) => {
                let source_field = self
                    .fields
                    .iter()
                    .copied()
                    .find(|candidate| candidate.name == *source)
                    .expect("a fill source is a field of the same struct");
                let source_name = source.to_snake_ident();
                let source_key = Self::to_key(source_field);

                quote! {
                    match fields.#source_name.as_ref() {
                        ::std::option::Option::Some(source) => ::std::clone::Clone::clone(source),
                        ::std::option::Option::None => {
                            return ::std::result::Result::Err(reader.fail_at(object, ::typecast_json::DecodeFailure::MissingField(#source_key)));
                        }
                    }
                }
            }
            FillSource::Map {
                field: source,
                values,
            } => {
                let source_field = self
                    .fields
                    .iter()
                    .copied()
                    .find(|candidate| candidate.name == *source)
                    .expect("a fill source is a field of the same struct");
                let source_name = source.to_snake_ident();
                let source_shape = schema.resolve_shape(&source_field.ty);
                let source_key = Self::to_key(source_field);
                let variations = values.iter().map(|(from, to)| {
                    let from = schema
                        .resolve_value(from, &source_field.ty)
                        .expect("a map key has the source field's type");
                    let pattern = self.codec.rust.map_value(&from, &source_shape);
                    let value = map_literal(to);

                    quote!(#pattern => #value,)
                });

                quote! {
                    match fields.#source_name.as_ref() {
                        ::std::option::Option::Some(source) => match source { #(#variations)* },
                        ::std::option::Option::None => {
                            return ::std::result::Result::Err(reader.fail_at(object, ::typecast_json::DecodeFailure::MissingField(#source_key)));
                        }
                    }
                }
            }
        };

        quote! {
            #name: match fields.#name {
                ::std::option::Option::Some(value) => value,
                ::std::option::Option::None => #value,
            }
        }
    }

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
        field.to_json_key()
    }
}
