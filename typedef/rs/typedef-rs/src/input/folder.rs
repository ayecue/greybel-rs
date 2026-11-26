use std::path::{Path, PathBuf};

use proc_macro2::{Span, TokenStream};
use quote::quote;
use syn::LitStr;
use syn::parse::{Parse, ParseStream};
use typedef_schema::{MinorVersionTable, SchemaLibrary, VersionHistory, VersionedDefinition};

const MANIFEST_DIR: &str = "CARGO_MANIFEST_DIR";

/// The folder of versioned definitions a macro names: relative to `CARGO_MANIFEST_DIR`, or to the environment variable
/// a leading `$NAME/` names. Imports resolve in the folder's parent folder, as `use greybel 1.0;` in
/// `$SCHEMAS/language-server` reads `$SCHEMAS/greybel`.
pub struct DefinitionFolder {
    path: LitStr,
}

/// The versions of a [`DefinitionFolder`] and the files they and their imports were read from.
pub struct FolderHistory<D: VersionedDefinition> {
    history: VersionHistory<D>,
    files: Vec<PathBuf>,
    span: Span,
}

impl Parse for DefinitionFolder {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        Ok(Self {
            path: input.parse()?,
        })
    }
}

impl DefinitionFolder {
    pub fn load<D: VersionedDefinition>(&self) -> syn::Result<FolderHistory<D>> {
        let folder = self.resolve()?;
        let error = |message: String| syn::Error::new(self.path.span(), message);
        let mut library = SchemaLibrary::new(folder.parent().map(Path::to_owned));
        let history = library
            .load::<D>(&folder)
            .map_err(|failure| error(failure.to_string()))?;
        let mut files = Vec::new();

        for source_folder in std::iter::once(folder.as_path()).chain(library.folders()) {
            files.extend(
                std::fs::read_dir(source_folder)
                    .map_err(|failure| error(format!("{}: {failure}", source_folder.display())))?
                    .filter_map(|entry| entry.ok().map(|entry| entry.path()))
                    .filter(|path| path.is_file()),
            );
        }

        files.sort();

        Ok(FolderHistory {
            history,
            files,
            span: self.path.span(),
        })
    }

    fn resolve(&self) -> syn::Result<PathBuf> {
        let path = self.path.value();
        let (variable, relative) = match path.strip_prefix('$') {
            Some(reference) => reference.split_once('/').unwrap_or((reference, "")),
            None => (MANIFEST_DIR, path.as_str()),
        };
        let base = std::env::var(variable).map_err(|_| {
            syn::Error::new(
                self.path.span(),
                format!("the environment variable `{variable}` is not set"),
            )
        })?;

        Ok(PathBuf::from(base).join(relative))
    }
}

impl<D: VersionedDefinition> FolderHistory<D> {
    pub fn history(&self) -> &VersionHistory<D> {
        &self.history
    }

    pub fn find_major(&self, major: u16) -> syn::Result<MinorVersionTable<'_, D>> {
        self.history.find_major(major).ok_or_else(|| {
            syn::Error::new(
                self.span,
                format!("the folder has no versions of {major}.x"),
            )
        })
    }

    /// `include_bytes!` of each file of the folder, so that Cargo builds the crate again when one changes.
    pub fn generate_file_dependencies(&self) -> TokenStream {
        let files = self.files.iter().map(|file| file.display().to_string());

        quote! { #(const _: &[u8] = ::std::include_bytes!(#files);)* }
    }
}
