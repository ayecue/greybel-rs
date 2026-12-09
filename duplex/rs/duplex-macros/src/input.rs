use duplex_protocol::Role;
use syn::parse::{Parse, ParseStream};
use syn::punctuated::Punctuated;
use syn::{Ident, LitInt, LitStr, Path, Token};
use typedef_rs::{DefinitionFolder, ImportModuleTable};

const MAJOR: &str = "major";
const ROLE: &str = "role";
const TYPES: &str = "types";
const CORE: &str = "core";
const FROM: &str = "from";
const OLDER: &str = "older";
const NEWER: &str = "newer";
const IMPORTS: &str = "imports";
const ROOTS: &str = "roots";

#[derive(Default)]
struct Options {
    major: Option<u16>,
    role: Option<Role>,
    types: Option<Path>,
    core: Option<Path>,
    from_major: Option<u16>,
    older_module: Option<Path>,
    newer_module: Option<Path>,
    imports: Option<ImportModuleTable>,
    roots: Vec<LitStr>,
}

pub struct TypesInput {
    pub folder: DefinitionFolder,
    pub major: u16,
    pub core: Option<Path>,
    pub imports: ImportModuleTable,
}

pub struct ProtocolInput {
    pub folder: DefinitionFolder,
    pub major: u16,
    pub role: Role,
    pub types: Option<Path>,
    pub imports: ImportModuleTable,
}

impl Options {
    fn parse(input: ParseStream<'_>, keywords: &[&str]) -> syn::Result<Self> {
        let mut options = Self::default();

        while input.parse::<Option<Token![,]>>()?.is_some() && !input.is_empty() {
            let key: Ident = input.parse()?;

            input.parse::<Token![=]>()?;

            let name = key.to_string();

            if !keywords.contains(&name.as_str()) {
                return Err(syn::Error::new(
                    key.span(),
                    format!("expected one of {}", keywords.join(", ")),
                ));
            }

            match name.as_str() {
                MAJOR => {
                    let major: LitInt = input.parse()?;

                    options.major = Some(major.base10_parse()?);
                }
                ROLE => {
                    let ident: Ident = input.parse()?;

                    options.role =
                        Some(Role::from_keyword(&ident.to_string()).ok_or_else(|| {
                            syn::Error::new(ident.span(), "the role is `client` or `provider`")
                        })?);
                }
                TYPES => options.types = Some(input.parse()?),
                FROM => {
                    let from_major: LitInt = input.parse()?;

                    options.from_major = Some(from_major.base10_parse()?);
                }
                OLDER => options.older_module = Some(input.call(Path::parse_mod_style)?),
                NEWER => options.newer_module = Some(input.call(Path::parse_mod_style)?),
                IMPORTS => options.imports = Some(input.parse()?),
                ROOTS => {
                    let content;

                    syn::bracketed!(content in input);
                    options.roots = Punctuated::<LitStr, Token![,]>::parse_terminated(&content)?
                        .into_iter()
                        .collect();
                }
                _ => options.core = Some(input.call(Path::parse_mod_style)?),
            }
        }

        Ok(options)
    }

    fn major(&self) -> syn::Result<u16> {
        self.major.ok_or_else(|| {
            syn::Error::new(
                proc_macro2::Span::call_site(),
                "the major generated is given, as `major = 1`",
            )
        })
    }
}

pub struct MigrationInput {
    pub folder: DefinitionFolder,
    pub from_major: u16,
    pub older_module: Path,
    pub newer_module: Path,
    pub imports: ImportModuleTable,
}

impl Parse for MigrationInput {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let folder: DefinitionFolder = input.parse()?;
        let options = Options::parse(input, &[FROM, OLDER, NEWER, IMPORTS, ROOTS])?;
        let create_required_error = |option: &str| {
            syn::Error::new(proc_macro2::Span::call_site(), format!("{option} is given"))
        };

        Ok(Self {
            folder: folder.with_roots(options.roots),
            from_major: options
                .from_major
                .ok_or_else(|| create_required_error("the major migrated from, as `from = 1`,"))?,
            older_module: options.older_module.ok_or_else(|| {
                create_required_error("the module of that major, as `older = v1`,")
            })?,
            newer_module: options.newer_module.ok_or_else(|| {
                create_required_error("the module of the major after it, as `newer = v2`,")
            })?,
            imports: options.imports.unwrap_or_default(),
        })
    }
}

impl Parse for TypesInput {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let folder: DefinitionFolder = input.parse()?;
        let options = Options::parse(input, &[MAJOR, CORE, IMPORTS, ROOTS])?;

        Ok(Self {
            major: options.major()?,
            folder: folder.with_roots(options.roots),
            core: options.core,
            imports: options.imports.unwrap_or_default(),
        })
    }
}

impl Parse for ProtocolInput {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let folder: DefinitionFolder = input.parse()?;
        let options = Options::parse(input, &[MAJOR, ROLE, TYPES, IMPORTS, ROOTS])?;
        let major = options.major()?;
        let role = options.role.ok_or_else(|| {
            syn::Error::new(
                proc_macro2::Span::call_site(),
                "the role generated is given, as `role = client`",
            )
        })?;

        Ok(Self {
            folder: folder.with_roots(options.roots),
            major,
            role,
            types: options.types,
            imports: options.imports.unwrap_or_default(),
        })
    }
}

#[cfg(test)]
#[path = "tests/input.rs"]
mod tests;
