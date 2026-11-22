use proc_macro2::{Span, TokenStream};
use quote::quote;
use syn::parse::{Parse, ParseStream};
use syn::{Ident, LitInt, Token};
use typedef_rs::{DefinitionFolder, RustDeclarationBuilder, RustTypeMapper, RustValidation};
use typedef_schema::{RequirementTable, Schema};

const MAJOR: &str = "major";

pub struct SchemaInput {
    pub folder: DefinitionFolder,
    pub major: u16,
}

impl Parse for SchemaInput {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let folder = input.parse()?;
        let mut major = None;

        while input.parse::<Option<Token![,]>>()?.is_some() && !input.is_empty() {
            let key: Ident = input.parse()?;

            if key != MAJOR {
                return Err(syn::Error::new(key.span(), format!("expected `{MAJOR}`")));
            }

            if major.is_some() {
                return Err(syn::Error::new(
                    key.span(),
                    format!("`{MAJOR}` is given twice"),
                ));
            }

            input.parse::<Token![=]>()?;
            major = Some(input.parse::<LitInt>()?.base10_parse()?);
        }

        Ok(Self {
            folder,
            major: major.ok_or_else(|| {
                syn::Error::new(
                    Span::call_site(),
                    "the macro needs the major, such as `major = 1`",
                )
            })?,
        })
    }
}

impl SchemaInput {
    pub fn expand(&self) -> syn::Result<TokenStream> {
        let folder = self.folder.load::<Schema>()?;
        let schema = &folder.find_major(self.major)?.latest().definition;
        let requirements = RequirementTable::of(schema);
        let rust = RustTypeMapper::new(schema, None);
        let validation = RustValidation::new(schema, &requirements);
        let file_dependencies = folder.generate_file_dependencies();
        let patterns = validation.generate_pattern_tables();
        let declarations = RustDeclarationBuilder::new(&rust, &validation).generate_declarations();

        Ok(quote! {
            #file_dependencies
            #patterns
            #declarations
        })
    }
}

#[cfg(test)]
#[path = "tests/input.rs"]
mod tests;
