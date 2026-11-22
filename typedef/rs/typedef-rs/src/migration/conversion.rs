use proc_macro2::TokenStream;
use quote::quote;
use syn::Ident;
use typedef_schema::{Direction, Field, TypeMigration, TypeShape};

use super::RustMigrationBuilder;
use crate::type_mapper::names::RustIdent;

impl RustMigrationBuilder<'_> {
    /// The expression converting `value`, of `from` in the source major, to `to` in the target major. A `borrowed`
    /// list is a `Cow`, as messages of a codec that borrows have them. Converting a declared type calls its method on
    /// `self` with `?`.
    #[must_use]
    pub fn convert(
        &self,
        direction: Direction,
        from: &TypeShape<'_>,
        to: &TypeShape<'_>,
        value: &TokenStream,
        borrowed: bool,
    ) -> TokenStream {
        if !Self::contains_declared(from) {
            return value.clone();
        }

        let error = Self::generate_error_type();

        match (from, to) {
            (TypeShape::List(from, _), TypeShape::List(to, _)) => {
                let item = self.convert_to_result(direction, from, to, &quote!(item));
                let items = if borrowed {
                    quote!(#value.into_owned().into_iter())
                } else {
                    quote!(#value.into_iter())
                };
                let list = quote! {
                    #items
                        .map(|item| #item)
                        .collect::<::std::result::Result<_, #error>>()?
                };

                if borrowed {
                    quote!(::std::borrow::Cow::Owned(#list))
                } else {
                    list
                }
            }
            (
                TypeShape::Record {
                    key: from_key,
                    value: from,
                    ..
                },
                TypeShape::Record {
                    key: to_key,
                    value: to,
                    ..
                },
            ) => {
                let key = self.convert(direction, from_key, to_key, &quote!(key), false);
                let item = self.convert(direction, from, to, &quote!(item), false);

                quote! {
                    #value
                        .into_iter()
                        .map(|(key, item)| ::std::result::Result::<_, #error>::Ok((#key, #item)))
                        .collect::<::std::result::Result<_, #error>>()?
                }
            }
            (TypeShape::Nullable(from), TypeShape::Nullable(to)) => {
                self.convert_optional(direction, from, to, value, borrowed)
            }
            (from, to) => {
                let method = Self::find_method(direction, from, to);

                quote!(self.#method(#value)?)
            }
        }
    }

    /// The expression converting `value` like [`Self::convert`], as a `Result` instead of with `?`.
    fn convert_to_result(
        &self,
        direction: Direction,
        from: &TypeShape<'_>,
        to: &TypeShape<'_>,
        value: &TokenStream,
    ) -> TokenStream {
        let error = Self::generate_error_type();

        if from.declared_name().is_some() {
            let method = Self::find_method(direction, from, to);

            return quote!(self.#method(#value));
        }

        if let (TypeShape::List(from, _), TypeShape::List(to, _)) = (from, to)
            && Self::contains_declared(from)
        {
            let item = self.convert_to_result(direction, from, to, &quote!(item));

            return quote! {
                #value
                    .into_iter()
                    .map(|item| #item)
                    .collect::<::std::result::Result<_, #error>>()
            };
        }

        let value = self.convert(direction, from, to, value, false);

        quote!(::std::result::Result::<_, #error>::Ok(#value))
    }

    /// The method converting values of the declared `from` to the declared `to`.
    fn find_method(direction: Direction, from: &TypeShape<'_>, to: &TypeShape<'_>) -> Ident {
        let ((Direction::Up, _, Some(newer)) | (Direction::Down, Some(newer), _)) =
            (direction, from.declared_name(), to.declared_name())
        else {
            unreachable!("a convertible declared type converts to a declared type");
        };

        Self::to_method_ident(direction, newer)
    }

    /// The fields of the target struct converted from the source fields `from`, which `access` reads: each field
    /// paired with a source field converts it, and each other one is its default or `None`.
    #[must_use]
    pub fn convert_fields(
        &self,
        direction: Direction,
        from: &[&Field],
        to: &[&Field],
        access: &dyn Fn(&Ident) -> TokenStream,
        borrowed: bool,
    ) -> TokenStream {
        let migration = self.migration();
        let (source, target) = (
            migration.resolve_source(direction),
            migration.resolve_target(direction),
        );
        let alignment = TypeMigration::pair_fields(direction, from, to);
        let pairs = alignment.pairs.iter().map(|(from, to)| {
            let value = access(&from.name.to_snake_ident());
            let (from_shape, to_shape) =
                (source.resolve_shape(&from.ty), target.resolve_shape(&to.ty));
            let conversion = if from.optional {
                self.convert_optional(direction, &from_shape, &to_shape, &value, borrowed)
            } else {
                self.convert(direction, &from_shape, &to_shape, &value, borrowed)
            };
            let ident = to.name.to_snake_ident();

            if ident == conversion.to_string() {
                quote! { #ident, }
            } else {
                quote! { #ident: #conversion, }
            }
        });
        let absent = alignment.target_only.iter().map(|field| {
            let ident = field.name.to_snake_ident();
            let value = match target.resolve_default(field) {
                Some(default) => self
                    .resolve_target_types(direction)
                    .map_value(&default, &target.resolve_shape(&field.ty)),
                None => quote!(::std::option::Option::None),
            };

            quote! { #ident: #value, }
        });

        quote! { #(#pairs)* #(#absent)* }
    }

    fn convert_optional(
        &self,
        direction: Direction,
        from: &TypeShape<'_>,
        to: &TypeShape<'_>,
        value: &TokenStream,
        borrowed: bool,
    ) -> TokenStream {
        if !Self::contains_declared(from) {
            return value.clone();
        }

        let item = if borrowed && from.declared_name().is_none() {
            let error = Self::generate_error_type();
            let item = self.convert(direction, from, to, &quote!(item), true);

            quote!(::std::result::Result::<_, #error>::Ok(#item))
        } else {
            self.convert_to_result(direction, from, to, &quote!(item))
        };

        quote!(#value.map(|item| #item).transpose()?)
    }

    /// Whether values of `shape` contain values of a declared type, which convert by their own method.
    fn contains_declared(shape: &TypeShape<'_>) -> bool {
        match shape {
            TypeShape::List(item, _) | TypeShape::Nullable(item) => Self::contains_declared(item),
            TypeShape::Record { key, value, .. } => {
                Self::contains_declared(key) || Self::contains_declared(value)
            }
            TypeShape::Struct(_) | TypeShape::Union(_) | TypeShape::Enumeration(_) => true,
            _ => false,
        }
    }
}
