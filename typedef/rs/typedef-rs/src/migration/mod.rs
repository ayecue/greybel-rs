mod conversion;
mod methods;

use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::{Ident, Path};
use typedef_schema::{Direction, Name, TypeMigration};

use crate::type_mapper::RustTypeMapper;

/// Rust conversions of values between two consecutive majors: a method for each declared type a conversion uses,
/// with a body when the conversion is automatic and without one when it is written by hand.
pub struct RustMigrationBuilder<'s> {
    migration: &'s TypeMigration<'s>,
    older: RustTypeMapper<'s>,
    newer: RustTypeMapper<'s>,
}

impl<'s> RustMigrationBuilder<'s> {
    /// The conversions of `migration`'s types, declared in the modules `older` and `newer`.
    #[must_use]
    pub fn new(migration: &'s TypeMigration<'s>, older: &'s Path, newer: &'s Path) -> Self {
        Self {
            migration,
            older: RustTypeMapper::new(migration.older(), Some(older)),
            newer: RustTypeMapper::new(migration.newer(), Some(newer)),
        }
    }

    #[must_use]
    pub fn migration(&self) -> &'s TypeMigration<'s> {
        self.migration
    }

    /// The types of the major values of `direction` convert from.
    #[must_use]
    pub fn resolve_source_types(&self, direction: Direction) -> &RustTypeMapper<'s> {
        if direction.is_from_newer() {
            &self.newer
        } else {
            &self.older
        }
    }

    /// The types of the major values of `direction` convert to.
    #[must_use]
    pub fn resolve_target_types(&self, direction: Direction) -> &RustTypeMapper<'s> {
        self.resolve_source_types(direction.reverse())
    }

    /// The method converting values of the newer major's `newer` type in `direction`, such as `up_settings`.
    #[must_use]
    pub fn to_method_ident(direction: Direction, newer: &str) -> Ident {
        format_ident!(
            "{}_{}",
            direction.prefix(),
            Name::of_pascal(newer).to_snake()
        )
    }

    /// `pub trait ident` with the conversions in each of `directions` of every type both majors declare.
    #[must_use]
    pub fn generate_trait(&self, ident: &Ident, directions: &[Direction]) -> TokenStream {
        let methods = directions.iter().flat_map(|&direction| {
            self.generate_methods(&self.migration.resolve_all_conversions(direction))
        });

        quote! {
            pub trait #ident {
                #(#methods)*
            }
        }
    }

    /// The error type of conversions.
    #[must_use]
    pub fn generate_error_type() -> TokenStream {
        quote!(::typedef_core::MigrationError)
    }
}
