use proc_macro2::Span;
use syn::parse::{Parse, ParseStream};
use syn::punctuated::Punctuated;
use syn::{Ident, Path, Token, braced};
use typedef_schema::Schema;

/// The modules declaring the types of imported schemas, as a macro names them: `{ greybel = greybel_project::manifest }`.
/// A schema's generated code references the types it imports there instead of declaring them again.
#[derive(Default)]
pub struct ImportModuleTable {
    modules: Vec<(String, Path)>,
}

/// `name = path`.
struct ImportModule {
    name: Ident,
    path: Path,
}

impl Parse for ImportModule {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let name = input.parse()?;

        input.parse::<Token![=]>()?;

        Ok(Self {
            name,
            path: input.parse()?,
        })
    }
}

impl Parse for ImportModuleTable {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let content;

        braced!(content in input);

        let entries = Punctuated::<ImportModule, Token![,]>::parse_terminated(&content)?;
        let mut modules: Vec<(String, Path)> = Vec::new();

        for ImportModule { name, path } in entries {
            let schema = name.to_string();

            if modules.iter().any(|(other, _)| *other == schema) {
                return Err(syn::Error::new(
                    name.span(),
                    format!("`{name}` is given twice"),
                ));
            }

            modules.push((schema, path));
        }

        Ok(Self { modules })
    }
}

impl ImportModuleTable {
    /// The module declaring the types of the imported schema `schema`, its name in `use schema M.m;`.
    #[must_use]
    pub fn find(&self, schema: &str) -> Option<&Path> {
        self.modules
            .iter()
            .find(|(name, _)| name == schema)
            .map(|(_, path)| path)
    }

    /// Checks that a module is named for each schema `schema` imports.
    ///
    /// # Errors
    ///
    /// Returns the first imported schema without a module.
    pub fn verify(&self, schema: &Schema, span: Span) -> syn::Result<()> {
        let origins = schema
            .types()
            .iter()
            .filter_map(|declaration| declaration.origin.as_ref())
            .chain(
                schema
                    .constants()
                    .iter()
                    .filter_map(|constant| constant.origin.as_ref()),
            );

        for origin in origins {
            if self.find(&origin.schema).is_none() {
                let name = &origin.schema;

                return Err(syn::Error::new(
                    span,
                    format!(
                        "the schema imports `{name}`; name the module declaring its types, such as `imports = {{ {name} = my_crate::{name} }}`"
                    ),
                ));
            }
        }

        Ok(())
    }
}
