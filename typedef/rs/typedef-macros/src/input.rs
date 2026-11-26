use proc_macro2::{Span, TokenStream};
use quote::quote;
use syn::parse::{Parse, ParseStream};
use syn::{Ident, LitInt, Token};
use typedef_rs::{
    DefinitionFolder, ImportModuleTable, RustDeclarationBuilder, RustTypeMapper, RustValidation,
};
use typedef_schema::{RequirementTable, Schema};

const MAJOR: &str = "major";
const IMPORTS: &str = "imports";

pub struct SchemaInput {
    pub folder: DefinitionFolder,
    pub major: u16,
    pub imports: ImportModuleTable,
}

impl Parse for SchemaInput {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let folder = input.parse()?;
        let mut major = None;
        let mut imports = None;

        while input.parse::<Option<Token![,]>>()?.is_some() && !input.is_empty() {
            let key: Ident = input.parse()?;

            if key != MAJOR && key != IMPORTS {
                return Err(syn::Error::new(
                    key.span(),
                    format!("expected `{MAJOR}` or `{IMPORTS}`"),
                ));
            }

            if (key == MAJOR && major.is_some()) || (key == IMPORTS && imports.is_some()) {
                return Err(syn::Error::new(
                    key.span(),
                    format!("duplicate `{key}` option"),
                ));
            }

            input.parse::<Token![=]>()?;

            if key == MAJOR {
                major = Some(input.parse::<LitInt>()?.base10_parse()?);
            } else {
                imports = Some(input.parse()?);
            }
        }

        Ok(Self {
            folder,
            imports: imports.unwrap_or_default(),
            major: major.ok_or_else(|| {
                syn::Error::new(
                    Span::call_site(),
                    "the macro requires the major, such as `major = 1`",
                )
            })?,
        })
    }
}

impl SchemaInput {
    pub fn expand(&self) -> syn::Result<TokenStream> {
        let folder = self.folder.load::<Schema>()?;
        let schema = &folder.find_major(self.major)?.latest().definition;

        self.imports.verify(schema, Span::call_site())?;

        let requirements = RequirementTable::new(schema);
        let types = RustTypeMapper::new(schema, None).with_imports(&self.imports);
        let validation = RustValidation::new(schema, &requirements);
        let file_dependencies = folder.generate_file_dependencies();
        let patterns = validation.generate_pattern_tables();
        let declarations = RustDeclarationBuilder::new(&types, &validation).generate_declarations();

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
