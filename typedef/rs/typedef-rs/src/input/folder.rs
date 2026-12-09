use std::path::{Path, PathBuf};

use path_slash::PathExt as _;
use proc_macro2::{Span, TokenStream};
use quote::quote;
use syn::LitStr;
use syn::parse::{Parse, ParseStream};
use typedef_schema::{
    HISTORY_FOLDER, MODEL_NAME, MajorData, MinorVersionTable, SchemaLibrary, VersionHistory,
    VersionedDefinition,
};

const MANIFEST_DIR: &str = "CARGO_MANIFEST_DIR";

/// The path is relative to `CARGO_MANIFEST_DIR` or to the environment variable of a leading `$NAME/`; imports
/// resolve in its parent folder, or in the `roots` given the same way.
pub struct DefinitionFolder {
    path: LitStr,
    roots: Vec<LitStr>,
}

pub struct FolderHistory<D: VersionedDefinition> {
    history: VersionHistory<D>,
    files: Vec<PathBuf>,
    span: Span,
}

impl Parse for DefinitionFolder {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        Ok(Self {
            path: input.parse()?,
            roots: Vec::new(),
        })
    }
}

impl DefinitionFolder {
    #[must_use]
    pub fn with_roots(mut self, roots: Vec<LitStr>) -> Self {
        self.roots = roots;

        self
    }

    pub fn load<D: VersionedDefinition>(&self) -> syn::Result<FolderHistory<D>> {
        let folder = Self::resolve(&self.path)?;
        let error = |message: String| syn::Error::new(self.path.span(), message);
        let roots = if self.roots.is_empty() {
            folder.parent().map(Path::to_owned).into_iter().collect()
        } else {
            self.roots
                .iter()
                .map(Self::resolve)
                .collect::<syn::Result<Vec<_>>>()?
        };
        let mut library = SchemaLibrary::new(roots);
        let history = library
            .load::<D>(&folder)
            .map_err(|failure| error(failure.to_string()))?;
        let mut files = Vec::new();

        for source_folder in std::iter::once(folder.as_path()).chain(library.folders()) {
            let extension = if source_folder == folder {
                D::EXTENSION
            } else {
                "schema"
            };

            files.push(source_folder.join(format!("{MODEL_NAME}.{extension}")));

            let history_folder = source_folder.join(HISTORY_FOLDER);

            if !history_folder.is_dir() {
                continue;
            }

            files.extend(
                std::fs::read_dir(&history_folder)
                    .map_err(|failure| error(format!("{}: {failure}", history_folder.display())))?
                    .filter_map(|entry| entry.ok().map(|entry| entry.path()))
                    .filter(|path| {
                        path.is_file()
                            && path.extension().and_then(|extension| extension.to_str())
                                == Some(MajorData::EXTENSION)
                    }),
            );
        }

        files.sort();

        Ok(FolderHistory {
            history,
            files,
            span: self.path.span(),
        })
    }

    fn resolve(literal: &LitStr) -> syn::Result<PathBuf> {
        let path = literal.value();
        let (variable, relative) = match path.strip_prefix('$') {
            Some(reference) => reference.split_once('/').unwrap_or((reference, "")),
            None => (MANIFEST_DIR, path.as_str()),
        };
        let base = std::env::var(variable).map_err(|_| {
            syn::Error::new(
                literal.span(),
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

    /// Makes Cargo rebuild the crate when a file changes.
    pub fn generate_file_dependencies(&self) -> TokenStream {
        let files = self.files.iter().map(|file| file.to_slash_lossy());

        quote! { #(const _: &[u8] = ::std::include_bytes!(#files);)* }
    }
}
