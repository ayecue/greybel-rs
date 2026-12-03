mod migration;
mod names;
mod protocol;

use duplex_protocol::{Definition, MigrationPlan, Plan, Role, Status};
use migration::{MigrationBuilder, Side};
use proc_macro2::TokenStream as TokenStream2;
use protocol::ProtocolBuilder;
use quote::quote;
use syn::Path;
use typecast_binary_layout_rs::{BinaryCodec, BinaryTypeMapper};
use typecast_binary_rs::Binary;
use typedef_rs::{DefinitionFolder, FolderHistory, ImportModuleTable, RustDeclarationBuilder};
use typedef_schema::MinorVersionTable;

pub struct Generator<'a> {
    folder: &'a FolderHistory<Definition>,
    major: MinorVersionTable<'a, Definition>,
    imports: &'a ImportModuleTable,
    core: TokenStream2,
}

impl<'a> Generator<'a> {
    pub fn new(
        folder: &'a FolderHistory<Definition>,
        major: MinorVersionTable<'a, Definition>,
        imports: &'a ImportModuleTable,
    ) -> syn::Result<Self> {
        imports.verify(
            major.latest().definition.schema(),
            proc_macro2::Span::call_site(),
        )?;

        Ok(Self {
            folder,
            major,
            imports,
            core: quote!(::duplex_core),
        })
    }

    pub fn expand(
        folder: &DefinitionFolder,
        major: u16,
        imports: &ImportModuleTable,
        generate: impl FnOnce(Generator<'_>) -> syn::Result<TokenStream2>,
    ) -> proc_macro::TokenStream {
        folder
            .load::<Definition>()
            .and_then(|folder| {
                generate(Generator::new(&folder, folder.find_major(major)?, imports)?)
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

    pub fn generate_types(&self) -> TokenStream2 {
        let plan = Plan::new(self.major);
        let type_mapper =
            BinaryTypeMapper::new(&Binary, &plan.layout, None).with_imports(self.imports);
        let declaration_tokens = Self::generate_declarations(&type_mapper);
        let pattern_tokens = type_mapper.validation().generate_pattern_tables();
        let tracked_file_tokens = self.folder.generate_file_dependencies();

        quote! {
            #tracked_file_tokens
            #pattern_tokens
            #declaration_tokens
        }
    }

    pub fn generate_protocol(
        &self,
        role: Role,
        types_path: Option<&Path>,
    ) -> syn::Result<TokenStream2> {
        let plan = Plan::new(self.major);
        let latest_minor = self.major.latest();
        let Some(protocol) = &plan.protocol else {
            return Err(syn::Error::new(
                proc_macro2::Span::call_site(),
                format!("{} declares no protocol", latest_minor.version),
            ));
        };

        if *latest_minor.definition.status() == Status::Unavailable {
            return Err(syn::Error::new(
                proc_macro2::Span::call_site(),
                format!(
                    "{} has the status unsupported, so no peer can use it",
                    latest_minor.version
                ),
            ));
        }

        plan.verify_import_minors()
            .map_err(|error| syn::Error::new(proc_macro2::Span::call_site(), error))?;

        let type_mapper =
            BinaryTypeMapper::new(&Binary, &plan.layout, types_path).with_imports(self.imports);
        let declaration_tokens = types_path
            .is_none()
            .then(|| Self::generate_declarations(&type_mapper));
        let protocol_tokens =
            ProtocolBuilder::new(&self.core, protocol.select_role(role), &type_mapper).generate();
        let pattern_tokens = type_mapper.validation().generate_pattern_tables();
        let tracked_file_tokens = self.folder.generate_file_dependencies();

        Ok(quote! {
            #tracked_file_tokens
            #pattern_tokens
            #declaration_tokens
            #protocol_tokens
        })
    }

    pub fn generate_migration(
        &self,
        older_versions: MinorVersionTable<'_, Definition>,
        older_path: &Path,
        newer_path: &Path,
    ) -> syn::Result<TokenStream2> {
        Self::verify_import_majors(older_versions, self.major)?;

        let newer_plan = Plan::new(self.major);
        let older_plan = Plan::new(older_versions);
        let (Some(older_side), Some(newer_side)) = (
            Side::new(&older_plan, older_path, self.imports),
            Side::new(&newer_plan, newer_path, self.imports),
        ) else {
            return Err(syn::Error::new(
                proc_macro2::Span::call_site(),
                "both majors declare a protocol",
            ));
        };
        let plan = MigrationPlan::new(&older_plan, &newer_plan, self.major.migration())
            .map_err(|error| syn::Error::new(proc_macro2::Span::call_site(), error))?;
        let migration = MigrationBuilder::new(&self.core, plan, older_side, newer_side)
            .with_imports(self.imports)
            .generate();
        let tracked_file_tokens = self.folder.generate_file_dependencies();

        Ok(quote! {
            #tracked_file_tokens
            #migration
        })
    }

    fn verify_import_majors(
        older_versions: MinorVersionTable<'_, Definition>,
        newer_versions: MinorVersionTable<'_, Definition>,
    ) -> syn::Result<()> {
        let older_imports = older_versions.latest().definition.schema().imports();

        for import in newer_versions.latest().definition.schema().imports() {
            if let Some(older_import) = older_imports
                .iter()
                .find(|older_import| older_import.name == import.name)
                && older_import.version.major != import.version.major
            {
                return Err(syn::Error::new(
                    proc_macro2::Span::call_site(),
                    format!(
                        "the majors import `{}` {} and {}; a migration references the types of an imported schema in one module, so both majors must import the same major",
                        import.name, older_import.version, import.version
                    ),
                ));
            }
        }

        Ok(())
    }

    fn generate_declarations<'p>(types: &'p BinaryTypeMapper<'p>) -> TokenStream2 {
        let codec = BinaryCodec::new(types);

        RustDeclarationBuilder::new(types.rust(), types.validation())
            .with_codec(&codec)
            .generate_declarations()
    }
}
