use duplex_protocol::Role;
use syn::parse::{Parse, ParseStream};
use syn::{Ident, LitInt, Path, Token};
use typedef_rs::DefinitionFolder;

const MAJOR: &str = "major";
const ROLE: &str = "role";
const TYPES: &str = "types";
const CORE: &str = "core";
const FROM: &str = "from";
const OLDER: &str = "older";
const NEWER: &str = "newer";

#[derive(Default)]
struct Options {
    major: Option<u16>,
    role: Option<Role>,
    types: Option<Path>,
    core: Option<Path>,
    from: Option<u16>,
    older: Option<Path>,
    newer: Option<Path>,
}

pub struct TypesInput {
    pub folder: DefinitionFolder,
    pub major: u16,
    pub core: Option<Path>,
}

pub struct ProtocolInput {
    pub folder: DefinitionFolder,
    pub major: u16,
    pub role: Role,
    pub types: Option<Path>,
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
                    let from: LitInt = input.parse()?;

                    options.from = Some(from.base10_parse()?);
                }
                OLDER => options.older = Some(input.call(Path::parse_mod_style)?),
                NEWER => options.newer = Some(input.call(Path::parse_mod_style)?),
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
    pub from: u16,
    pub older: Path,
    pub newer: Path,
}

impl Parse for MigrationInput {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let folder: DefinitionFolder = input.parse()?;
        let options = Options::parse(input, &[FROM, OLDER, NEWER])?;
        let required_error = |what: &str| {
            syn::Error::new(proc_macro2::Span::call_site(), format!("{what} is given"))
        };

        Ok(Self {
            folder,
            from: options
                .from
                .ok_or_else(|| required_error("the major migrated from, as `from = 1`,"))?,
            older: options
                .older
                .ok_or_else(|| required_error("the module of that major, as `older = v1`,"))?,
            newer: options.newer.ok_or_else(|| {
                required_error("the module of the major after it, as `newer = v2`,")
            })?,
        })
    }
}

impl Parse for TypesInput {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let folder: DefinitionFolder = input.parse()?;
        let options = Options::parse(input, &[MAJOR, CORE])?;

        Ok(Self {
            folder,
            major: options.major()?,
            core: options.core,
        })
    }
}

impl Parse for ProtocolInput {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let folder: DefinitionFolder = input.parse()?;
        let options = Options::parse(input, &[MAJOR, ROLE, TYPES])?;
        let major = options.major()?;
        let role = options.role.ok_or_else(|| {
            syn::Error::new(
                proc_macro2::Span::call_site(),
                "the role generated is given, as `role = client`",
            )
        })?;

        Ok(Self {
            folder,
            major,
            role,
            types: options.types,
        })
    }
}

#[cfg(test)]
#[path = "tests/input.rs"]
mod tests;
