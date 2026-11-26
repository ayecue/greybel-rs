mod conversion;
mod methods;

use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::{Ident, Path};
use typedef_schema::{Direction, Name, TypeMigration};

use crate::input::imports::ImportModuleTable;
use crate::type_mapper::RustTypeMapper;

pub struct RustMigrationBuilder<'s> {
    migration: &'s TypeMigration<'s>,
    older: RustTypeMapper<'s>,
    newer: RustTypeMapper<'s>,
}

impl<'s> RustMigrationBuilder<'s> {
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

    #[must_use]
    pub fn with_imports(mut self, imports: &'s ImportModuleTable) -> Self {
        self.older = self.older.with_imports(imports);
        self.newer = self.newer.with_imports(imports);

        self
    }

    #[must_use]
    pub fn resolve_source_types(&self, direction: Direction) -> &RustTypeMapper<'s> {
        if direction.is_from_newer() {
            &self.newer
        } else {
            &self.older
        }
    }

    #[must_use]
    pub fn resolve_target_types(&self, direction: Direction) -> &RustTypeMapper<'s> {
        self.resolve_source_types(direction.reverse())
    }

    #[must_use]
    pub fn to_method_ident(direction: Direction, newer: &str) -> Ident {
        format_ident!(
            "{}_{}",
            direction.prefix(),
            Name::from_pascal(newer).to_snake()
        )
    }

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

    #[must_use]
    pub fn generate_error_type() -> TokenStream {
        quote!(::typedef_core::MigrationError)
    }
}
