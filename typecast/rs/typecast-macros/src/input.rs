use proc_macro2::{Span, TokenStream};
use quote::quote;
use syn::parse::{Parse, ParseStream};
use syn::{Ident, LitInt, Token};
use typecast_binary_layout::BinaryLayout;
use typecast_rs::{BinaryCodec, BinaryTypeMapper, JsonCodec};
use typedef_rs::{
    DefinitionFolder, ImportModuleTable, RustCodec, RustDeclarationBuilder, RustTypeMapper,
    RustValidation,
};
use typedef_schema::{AdditionTable, RequirementTable, Schema};

use crate::codecs::CodecSet;

const MAJOR: &str = "major";
const CODECS: &str = "codecs";
const IMPORTS: &str = "imports";

pub struct SchemaInput {
    pub folder: DefinitionFolder,
    pub major: u16,
    pub codecs: CodecSet,
    pub imports: ImportModuleTable,
}

impl Parse for SchemaInput {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let folder = input.parse()?;
        let mut major = None;
        let mut codecs = None;
        let mut imports = None;

        while input.parse::<Option<Token![,]>>()?.is_some() && !input.is_empty() {
            let key: Ident = input.parse()?;

            input.parse::<Token![=]>()?;

            if (key == MAJOR && major.is_some())
                || (key == CODECS && codecs.is_some())
                || (key == IMPORTS && imports.is_some())
            {
                return Err(syn::Error::new(key.span(), format!("duplicate `{key}`")));
            }

            if key == MAJOR {
                major = Some(input.parse::<LitInt>()?.base10_parse()?);
            } else if key == CODECS {
                codecs = Some(input.parse()?);
            } else if key == IMPORTS {
                imports = Some(input.parse()?);
            } else {
                return Err(syn::Error::new(
                    key.span(),
                    format!("expected `{MAJOR}`, `{CODECS}` or `{IMPORTS}`"),
                ));
            }
        }

        let create_missing_error = |example: &str| syn::Error::new(Span::call_site(), example);

        Ok(Self {
            folder,
            imports: imports.unwrap_or_default(),
            major: major
                .ok_or_else(|| create_missing_error("missing `major`, such as `major = 1`"))?,
            codecs: codecs.ok_or_else(|| {
                create_missing_error("missing `codecs`, such as `codecs = [json]`")
            })?,
        })
    }
}

impl SchemaInput {
    pub fn expand(&self) -> syn::Result<TokenStream> {
        let folder = self.folder.load::<Schema>()?;
        let version = folder.find_major(self.major)?.latest();

        self.imports
            .verify(&version.definition, Span::call_site())?;

        let file_dependencies = folder.generate_file_dependencies();
        let code = if self.codecs.binary {
            let layout = BinaryLayout::at_revision(
                &version.definition,
                &version.additions,
                version.encoding_revision,
            )
            .expect("the history's encoding revision is supported");
            let types = BinaryTypeMapper::new(&layout, None).with_imports(&self.imports);
            let binary = BinaryCodec::new(&types);

            self.generate(
                types.rust(),
                types.validation(),
                &version.additions,
                Some(&binary),
            )
        } else {
            let requirements = RequirementTable::new(&version.definition);
            let rust = RustTypeMapper::new(&version.definition, None).with_imports(&self.imports);
            let validation = RustValidation::new(&version.definition, &requirements);

            self.generate(&rust, &validation, &version.additions, None)
        };

        Ok(quote! {
            #file_dependencies
            #code
        })
    }

    fn generate<'a>(
        &self,
        rust: &'a RustTypeMapper<'a>,
        validation: &'a RustValidation<'a>,
        additions: &'a AdditionTable,
        binary: Option<&'a dyn RustCodec>,
    ) -> TokenStream {
        let json = self
            .codecs
            .json
            .then(|| JsonCodec::new(rust, validation, additions));
        let mut builder = RustDeclarationBuilder::new(rust, validation);

        for codec in binary
            .into_iter()
            .chain(json.as_ref().map(|json| json as &dyn RustCodec))
        {
            builder = builder.with_codec(codec);
        }

        let patterns = validation.generate_pattern_tables();
        let declarations = builder.generate_declarations();

        quote! {
            #patterns
            #declarations
        }
    }
}

#[cfg(test)]
#[path = "tests/input.rs"]
mod tests;
