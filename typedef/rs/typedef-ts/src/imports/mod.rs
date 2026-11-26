use oxc_ast::ast::Statement;
use typedef_schema::{Schema, TypeOrigin};

use crate::ast::{Import, Ts};

/// The modules declaring the types of imported schemas, by schema name: `greybel` → `./manifest.generated.js`. A
/// generated module imports the types and constants of each imported schema from its module instead of declaring them
/// again: by name, or as a namespace for a schema imported under an alias (`import * as l from …` for `l.Limits`).
#[derive(Default)]
pub struct TsImportTable {
    modules: Vec<(String, String)>,
}

impl TsImportTable {
    #[must_use]
    pub fn new(modules: impl IntoIterator<Item = (impl Into<String>, impl Into<String>)>) -> Self {
        Self {
            modules: modules
                .into_iter()
                .map(|(schema, source)| (schema.into(), source.into()))
                .collect(),
        }
    }

    /// The import statements of the types and constants `schema` imports.
    ///
    /// # Panics
    ///
    /// Panics when a schema `schema` imports has no module.
    #[must_use]
    pub fn generate_imports<'a>(&self, ts: &Ts<'a>, schema: &Schema) -> Vec<Statement<'a>> {
        let import_items =
            schema
                .types()
                .iter()
                .filter_map(|declaration| {
                    Some((declaration.name.as_str(), declaration.origin.as_ref()?))
                })
                .chain(schema.constants().iter().filter_map(|constant| {
                    Some((constant.name.as_str(), constant.origin.as_ref()?))
                }));
        let mut names: Vec<(&str, Vec<String>)> = Vec::new();
        let mut namespaces: Vec<(String, &str)> = Vec::new();

        for (name, origin) in import_items {
            let source = self.find_source(origin);

            match name.split_once('.') {
                Some((alias, _)) => {
                    if !namespaces.iter().any(|(other, _)| other == alias) {
                        namespaces.push((alias.to_owned(), source));
                    }
                }
                None => match names.iter_mut().find(|(other, _)| *other == source) {
                    Some((_, list)) => list.push(name.to_owned()),
                    None => names.push((source, vec![name.to_owned()])),
                },
            }
        }

        names
            .into_iter()
            .map(|(source, list)| {
                let imports = list
                    .into_iter()
                    .map(|name| Import {
                        name,
                        type_only: false,
                    })
                    .collect();

                ts.create_import(imports, source)
            })
            .chain(
                namespaces
                    .into_iter()
                    .map(|(alias, source)| ts.create_namespace_import(&alias, source)),
            )
            .collect()
    }

    fn find_source(&self, origin: &TypeOrigin) -> &str {
        let Some((_, source)) = self
            .modules
            .iter()
            .find(|(schema, _)| *schema == origin.schema)
        else {
            panic!(
                "the schema imports `{}`; pass the module declaring its types to TsImportTable",
                origin.schema
            );
        };

        source
    }
}
