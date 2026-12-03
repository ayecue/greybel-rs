use proc_macro2::{Span, TokenStream};
use quote::quote;
use syn::parse::{Parse, ParseStream};
use syn::{Ident, LitInt, Token};
use typecast_binary_layout::BinaryLayout;
use typecast_binary_layout_rs::{BinaryCodec, BinaryTypeMapper};
use typecast_binary_rs::Binary;
use typecast_json_rs::JsonCodec;
use typecast_termbase_layout::TermbaseLayout;
use typecast_termbase_rs::TermbaseCodec;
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
        let schema = &version.definition;
        let requirements = RequirementTable::new(schema);
        let rust = RustTypeMapper::new(schema, None).with_imports(&self.imports);
        let validation = RustValidation::new(schema, &requirements);
        let binary_layout = self.codecs.binary.then(|| {
            BinaryLayout::at_revision(schema, &version.additions, version.encoding_revision)
                .expect("the history's encoding revision is supported")
        });
        let binary_types = binary_layout
            .as_ref()
            .map(|layout| BinaryTypeMapper::new(&Binary, layout, None).with_imports(&self.imports));
        let binary = binary_types.as_ref().map(BinaryCodec::new);
        let termbase_layout = self
            .codecs
            .termbase
            .then(|| TermbaseLayout::new(schema, &version.additions))
            .transpose()
            .map_err(|error| syn::Error::new(Span::call_site(), error))?;
        let termbase = termbase_layout
            .as_ref()
            .map(|layout| TermbaseCodec::new(layout, &rust));
        let terminal_codecs = [
            binary.as_ref().map(|codec| codec as &dyn RustCodec),
            termbase.as_ref().map(|codec| codec as &dyn RustCodec),
        ];
        let code = self.generate(
            &rust,
            &validation,
            &version.additions,
            terminal_codecs.into_iter().flatten(),
        );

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
        terminal_codecs: impl Iterator<Item = &'a dyn RustCodec>,
    ) -> TokenStream {
        let json = self
            .codecs
            .json
            .then(|| JsonCodec::new(rust, validation, additions));
        let mut builder = RustDeclarationBuilder::new(rust, validation);

        for codec in terminal_codecs {
            builder = builder.with_codec(codec);
        }

        if let Some(json) = &json {
            builder = builder.with_codec(json);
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
