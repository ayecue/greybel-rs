use proc_macro2::TokenStream;
use quote::quote;
use typedef_schema::{Field, OverlayChange, TypeDeclaration};

use super::RustDeclarationBuilder;
use crate::type_mapper::names::RustIdent;

impl<'s> RustDeclarationBuilder<'_, 's> {
    /// `apply` of `overlay`, the overlay of `original`: the value of `original` with the overlay's changes.
    pub(super) fn generate_overlay_apply(
        &self,
        overlay: &TypeDeclaration,
        original: &'s TypeDeclaration,
    ) -> TokenStream {
        let schema = self.types.schema();
        let (overlay_ident, original_ident) = (
            overlay.name.to_pascal_ident(),
            original.name.to_pascal_ident(),
        );
        let values = schema
            .resolve_struct_fields(original)
            .into_iter()
            .map(|field| {
                let ident = field.name.to_snake_ident();
                let value = self.generate_overlay_value(field);

                quote!(#ident: #value)
            });
        let docs = " `original` with the changes of the overlay.";

        quote! {
            impl #overlay_ident {
                #[doc = #docs]
                #[must_use]
                pub fn apply(&self, original: &#original_ident) -> #original_ident {
                    #original_ident { #(#values),* }
                }
            }
        }
    }

    /// The value of `field` after the change: the original's when the overlay has none.
    fn generate_overlay_value(&self, field: &Field) -> TokenStream {
        let schema = self.types.schema();
        let ident = field.name.to_snake_ident();
        let copy = self
            .types
            .resolve_derives(&schema.resolve_shape(&field.ty))
            .copy;
        let (overlay, original) = if copy {
            (quote!(self.#ident), quote!(original.#ident))
        } else {
            (
                quote!(::std::clone::Clone::clone(&self.#ident)),
                quote!(::std::clone::Clone::clone(&original.#ident)),
            )
        };
        let base = quote!(::std::option::Option::unwrap_or_default(#original));

        if field.flatten {
            return quote!(self.#ident.apply(&original.#ident));
        }

        match (
            schema.resolve_overlay_change(field),
            field.optional,
            field.ty.is_nullable(),
        ) {
            (OverlayChange::Replace, false, _) if copy => quote!(#overlay.unwrap_or(#original)),
            (OverlayChange::Replace, true, _) if copy => quote!(#overlay.or(#original)),
            (OverlayChange::Replace, false, _) => quote!(#overlay.unwrap_or_else(|| #original)),
            (OverlayChange::Replace, true, _) => quote!(#overlay.or_else(|| #original)),
            (OverlayChange::MergeEntries, ..) => quote! {{
                let mut entries = #original;

                entries.extend(#overlay.into_iter().flatten());

                entries
            }},
            (OverlayChange::Apply(_), false, false) => quote! {
                match &self.#ident {
                    ::std::option::Option::Some(overlay) => overlay.apply(&original.#ident),
                    ::std::option::Option::None => #original,
                }
            },
            (OverlayChange::Apply(_), false, true) => quote! {
                match &self.#ident {
                    ::std::option::Option::Some(::std::option::Option::Some(overlay)) => {
                        ::std::option::Option::Some(overlay.apply(&#base))
                    }
                    ::std::option::Option::Some(::std::option::Option::None) => ::std::option::Option::None,
                    ::std::option::Option::None => #original,
                }
            },
            (OverlayChange::Apply(_), true, _) => quote! {
                match &self.#ident {
                    ::std::option::Option::Some(overlay) => ::std::option::Option::Some(overlay.apply(&#base)),
                    ::std::option::Option::None => #original,
                }
            },
        }
    }
}
