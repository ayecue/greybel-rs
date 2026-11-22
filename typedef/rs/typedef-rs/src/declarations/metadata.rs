use proc_macro2::{Literal, TokenStream};
use quote::quote;
use typedef_schema::{Field, Schema, TagList, Value};

use crate::type_mapper::names::RustIdent;

/// The tag tables of generated types and their `typedef-core` metadata and field access implementations.
pub struct RustMetadata<'s> {
    schema: &'s Schema,
}

impl<'s> RustMetadata<'s> {
    #[must_use]
    pub fn new(schema: &'s Schema) -> Self {
        Self { schema }
    }

    /// Converts `tags` to a `&'static [Tag]` expression.
    #[must_use]
    pub fn generate_tags(&self, tags: &TagList) -> TokenStream {
        let tags = tags.all().iter().map(|tag| {
            let name = &tag.name;
            let value = Self::generate_tag_value(self.schema.resolve_tag_value(tag));

            quote!(::typedef_core::Tag { name: #name, value: #value })
        });

        quote! {{
            const TAGS: &[::typedef_core::Tag] = &[#(#tags),*];
            TAGS
        }}
    }

    fn generate_tag_value(value: Option<Value>) -> TokenStream {
        match value {
            None | Some(Value::Null) => quote!(::typedef_core::TagValue::Flag),
            Some(Value::Bool(value)) => quote!(::typedef_core::TagValue::Bool(#value)),
            Some(Value::Integer(value)) => {
                let value = Literal::i128_unsuffixed(value);

                quote!(::typedef_core::TagValue::Integer(#value))
            }
            Some(Value::Float(value)) => {
                let value = Literal::f64_unsuffixed(value);

                quote!(::typedef_core::TagValue::Float(#value))
            }
            Some(Value::Text(value)) => quote!(::typedef_core::TagValue::Text(#value)),
            Some(Value::Char(value)) => quote!(::typedef_core::TagValue::Char(#value)),
            Some(Value::Member { name, value }) => {
                quote!(::typedef_core::TagValue::Member { name: #name, value: #value })
            }
            Some(Value::List(_) | Value::Record(_) | Value::StructDefaults) => {
                unreachable!("SchemaCheck verifies that tag values are literals")
            }
        }
    }

    /// Converts fields and tags in `fields` to a `&'static [FieldTagContainer]` expression.
    #[must_use]
    pub fn generate_field_tags(&self, fields: &[&Field]) -> TokenStream {
        let fields = fields.iter().map(|field| {
            let name = &field.name;
            let tags = self.generate_tags(&field.tags);

            quote!(::typedef_core::FieldTagContainer { name: #name, tags: #tags })
        });

        quote! {{
            const FIELDS: &[::typedef_core::FieldTagContainer] = &[#(#fields),*];
            FIELDS
        }}
    }

    /// Generates `Metadata`, `FieldAccess`, and `AsValueRef` for a message or struct with `fields`.
    #[must_use]
    pub fn generate_structure_metadata(
        &self,
        ty: &TokenStream,
        generics: Option<&TokenStream>,
        tags: &TagList,
        fields: &[&Field],
    ) -> TokenStream {
        let tags = self.generate_tags(tags);
        let field_tags = self.generate_field_tags(fields);
        let names = fields.iter().map(|field| &field.name);
        let idents = fields.iter().map(|field| field.name.to_snake_ident());

        quote! {
            impl #generics ::typedef_core::Metadata for #ty {
                const TAGS: &'static [::typedef_core::Tag] = #tags;
                const FIELDS: &'static [::typedef_core::FieldTagContainer] = #field_tags;
            }

            impl #generics ::typedef_core::FieldAccess for #ty {
                fn fields(&self) -> &'static [::typedef_core::FieldTagContainer] {
                    <Self as ::typedef_core::Metadata>::FIELDS
                }

                fn find_field(&self, name: &str) -> ::std::option::Option<::typedef_core::ValueRef<'_>> {
                    match name {
                        #(#names => ::std::option::Option::Some(::typedef_core::AsValueRef::as_value_ref(&self.#idents)),)*
                        _ => ::std::option::Option::None,
                    }
                }
            }

            impl #generics ::typedef_core::AsValueRef for #ty {
                fn as_value_ref(&self) -> ::typedef_core::ValueRef<'_> {
                    ::typedef_core::ValueRef::Struct(self)
                }
            }
        }
    }
}
