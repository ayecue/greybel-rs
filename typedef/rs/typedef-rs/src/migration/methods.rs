use proc_macro2::TokenStream;
use quote::quote;
use typedef_schema::{Payload, TypeConversion, TypeKind, TypeMigration, Variant};

use super::RustMigrationBuilder;
use crate::type_mapper::names::RustIdent;

impl RustMigrationBuilder<'_> {
    /// The trait methods of `conversions`, with the body of each automatic one.
    #[must_use]
    pub fn generate_methods(&self, conversions: &[TypeConversion<'_>]) -> Vec<TokenStream> {
        conversions
            .iter()
            .map(|conversion| self.generate_method(conversion))
            .collect()
    }

    fn generate_method(&self, conversion: &TypeConversion<'_>) -> TokenStream {
        let direction = conversion.direction;
        let method = Self::to_method_ident(direction, &conversion.newer().name);
        let from_type = self
            .resolve_source_types(direction)
            .map_declared_type(&conversion.from.name);
        let to_type = self
            .resolve_target_types(direction)
            .map_declared_type(&conversion.to.name);
        let error = Self::generate_error_type();
        let (from_major, to_major) = if direction.is_from_newer() {
            ("newer", "older")
        } else {
            ("older", "newer")
        };
        let docs = format!(
            " Converts `{}` of the {from_major} major to `{}` of the {to_major} major.",
            conversion.from.name, conversion.to.name,
        );

        if !conversion.automatic {
            return quote! {
                #[doc = #docs]
                fn #method(&self, value: #from_type) -> ::std::result::Result<#to_type, #error>;
            };
        }

        let (parameter, body) = self.generate_body(conversion);

        quote! {
            #[doc = #docs]
            fn #method(&self, #parameter: #from_type) -> ::std::result::Result<#to_type, #error> {
                #body
            }
        }
    }

    /// The parameter name and body of an automatic conversion.
    fn generate_body(&self, conversion: &TypeConversion<'_>) -> (TokenStream, TokenStream) {
        let direction = conversion.direction;
        let migration = self.migration();
        let (source, target) = (
            migration.resolve_source(direction),
            migration.resolve_target(direction),
        );
        let from_type = self
            .resolve_source_types(direction)
            .map_declared_type(&conversion.from.name);
        let to_type = self
            .resolve_target_types(direction)
            .map_declared_type(&conversion.to.name);

        match (&conversion.from.kind, &conversion.to.kind) {
            (TypeKind::Struct { .. }, TypeKind::Struct { .. }) => {
                let from_fields = source.resolve_struct_fields(conversion.from);
                let fields = self.convert_fields(
                    direction,
                    &from_fields,
                    &target.resolve_struct_fields(conversion.to),
                    &|field| quote!(value.#field),
                    false,
                );
                let parameter = if from_fields.is_empty() {
                    quote!(_value)
                } else {
                    quote!(value)
                };

                (
                    parameter,
                    quote!(::std::result::Result::Ok(#to_type { #fields })),
                )
            }
            (TypeKind::Union(from_variants), TypeKind::Union(to_variants)) => {
                let cases = from_variants.iter().map(|variant| {
                    let pair = TypeMigration::find_pair(direction, variant, to_variants)
                        .expect("an automatic conversion pairs every variant");

                    self.generate_variant_case(conversion, variant, pair)
                });

                (
                    quote!(value),
                    quote!(::std::result::Result::Ok(match value { #(#cases)* })),
                )
            }
            (TypeKind::Enumeration(from_members), TypeKind::Enumeration(to_members)) => {
                let cases = from_members.iter().map(|member| {
                    let pair = TypeMigration::find_pair(direction, member, to_members)
                        .expect("an automatic conversion pairs every member");
                    let (from_member, to_member) =
                        (member.name.to_pascal_ident(), pair.name.to_pascal_ident());

                    quote!(#from_type::#from_member => #to_type::#to_member,)
                });

                (
                    quote!(value),
                    quote!(::std::result::Result::Ok(match value { #(#cases)* })),
                )
            }
            _ => unreachable!("an automatic conversion converts a type to one of its kind"),
        }
    }

    fn generate_variant_case(
        &self,
        conversion: &TypeConversion<'_>,
        from: &Variant,
        to: &Variant,
    ) -> TokenStream {
        let direction = conversion.direction;
        let migration = self.migration();
        let (source, target) = (
            migration.resolve_source(direction),
            migration.resolve_target(direction),
        );
        let from_type = self
            .resolve_source_types(direction)
            .map_declared_type(&conversion.from.name);
        let to_type = self
            .resolve_target_types(direction)
            .map_declared_type(&conversion.to.name);
        let (from_variant, to_variant) = (from.name.to_pascal_ident(), to.name.to_pascal_ident());

        match (&from.payload, &to.payload) {
            (Payload::Value(from_value), Payload::Value(to_value)) => {
                let value = self.convert(
                    direction,
                    &source.resolve_shape(from_value),
                    &target.resolve_shape(to_value),
                    &quote!(value),
                    false,
                );

                quote!(#from_type::#from_variant(value) => #to_type::#to_variant(#value),)
            }
            (Payload::Fields(from_fields), Payload::Fields(to_fields)) => {
                let from_fields: Vec<_> = from_fields.iter().collect();
                let to_fields: Vec<_> = to_fields.iter().collect();
                let alignment = TypeMigration::pair_fields(direction, &from_fields, &to_fields);
                let remainder = (!alignment.source_only.is_empty()).then(|| quote!(..));
                let bindings = alignment
                    .pairs
                    .into_iter()
                    .map(|(field, _)| field.name.to_snake_ident());
                let fields = self.convert_fields(
                    direction,
                    &from_fields,
                    &to_fields,
                    &|field| quote!(#field),
                    false,
                );

                quote!(#from_type::#from_variant { #(#bindings,)* #remainder } => #to_type::#to_variant { #fields },)
            }
            _ => quote!(#from_type::#from_variant => #to_type::#to_variant,),
        }
    }
}
