mod migration;
mod names;
mod protocol;

use duplex_protocol::{Definition, MigrationPlan, Plan, Role, Status};
use migration::{MigrationBuilder, Side};
use proc_macro2::TokenStream as TokenStream2;
use protocol::ProtocolBuilder;
use quote::quote;
use syn::Path;
use typecast_rs::{BinaryCodec, BinaryTypeMapper};
use typedef_rs::{DefinitionFolder, FolderHistory, RustDeclarationBuilder};
use typedef_schema::MinorVersionTable;

pub struct Generator<'a> {
    folder: &'a FolderHistory<Definition>,
    major: MinorVersionTable<'a, Definition>,
    core: TokenStream2,
}

impl<'a> Generator<'a> {
    pub fn new(
        folder: &'a FolderHistory<Definition>,
        major: MinorVersionTable<'a, Definition>,
    ) -> Self {
        Self {
            folder,
            major,
            core: quote!(::duplex_core),
        }
    }

    /// The code `generate` returns for major `major` of `folder`, or the compile error it fails with.
    pub fn expand(
        folder: &DefinitionFolder,
        major: u16,
        generate: impl FnOnce(Generator<'_>) -> syn::Result<TokenStream2>,
    ) -> proc_macro::TokenStream {
        folder
            .load::<Definition>()
            .and_then(|folder| {
                let table = folder.find_major(major)?;

                if table.latest().definition.has_imported_types() {
                    return Err(syn::Error::new(
                        proc_macro2::Span::call_site(),
                        "the protocol imports a schema; the generators don't generate the imports of protocols yet",
                    ));
                }

                generate(Generator::new(&folder, table))
            })
            .unwrap_or_else(syn::Error::into_compile_error)
            .into()
    }

    pub fn with_core(mut self, core: Option<&Path>) -> Self {
        if let Some(core) = core {
            self.core = quote!(#core);
        }

        self
    }

    pub fn types(&self) -> TokenStream2 {
        let plan = Plan::of(self.major);
        let types = BinaryTypeMapper::new(&plan.layout, None);
        let declarations = Self::generate_declarations(&types);
        let patterns = types.validation().generate_pattern_tables();
        let tracked_files = self.folder.generate_file_dependencies();

        quote! {
            #tracked_files
            #patterns
            #declarations
        }
    }

    pub fn generate_protocol(&self, role: Role, types: Option<&Path>) -> syn::Result<TokenStream2> {
        let plan = Plan::of(self.major);
        let latest = self.major.latest();
        let Some(protocol) = &plan.protocol else {
            return Err(syn::Error::new(
                proc_macro2::Span::call_site(),
                format!("{} declares no protocol", latest.version),
            ));
        };

        if *latest.definition.status() == Status::Unavailable {
            return Err(syn::Error::new(
                proc_macro2::Span::call_site(),
                format!("{} is unsupported, which no peer speaks", latest.version),
            ));
        }

        let rust_types = BinaryTypeMapper::new(&plan.layout, types);
        let declarations = types
            .is_none()
            .then(|| Self::generate_declarations(&rust_types));
        let protocol =
            ProtocolBuilder::new(&self.core, protocol.select_role(role), &rust_types).generate();
        let patterns = rust_types.validation().generate_pattern_tables();
        let tracked_files = self.folder.generate_file_dependencies();

        Ok(quote! {
            #tracked_files
            #patterns
            #declarations
            #protocol
        })
    }

    pub fn generate_migration(
        &self,
        older: MinorVersionTable<'_, Definition>,
        older_path: &Path,
        newer_path: &Path,
    ) -> syn::Result<TokenStream2> {
        let newer_plan = Plan::of(self.major);
        let older_plan = Plan::of(older);
        let (Some(older), Some(newer)) = (
            Side::new(&older_plan, older_path),
            Side::new(&newer_plan, newer_path),
        ) else {
            return Err(syn::Error::new(
                proc_macro2::Span::call_site(),
                "both majors declare a protocol",
            ));
        };
        let plan = MigrationPlan::of(&older_plan, &newer_plan)
            .map_err(|error| syn::Error::new(proc_macro2::Span::call_site(), error))?;
        let migration = MigrationBuilder::new(&self.core, plan, older, newer).generate();
        let tracked_files = self.folder.generate_file_dependencies();

        Ok(quote! {
            #tracked_files
            #migration
        })
    }

    fn generate_declarations<'p>(types: &'p BinaryTypeMapper<'p>) -> TokenStream2 {
        let codec = BinaryCodec::new(types);

        RustDeclarationBuilder::new(types.rust(), types.validation())
            .with_codec(&codec)
            .generate_declarations()
    }
}
