use typedef_schema::{Name, Schema};

use crate::syntax::code::CsCode;

/// The namespaces declaring the types of imported schemas, by schema name: `greybel` → `Greybel.Project`. A generated
/// file references the types of each imported schema there instead of declaring them again, through a `using`
/// directive, or a `using L = …;` directive for a schema imported under an alias (`l.Limits` as `L.Limits`).
#[derive(Default)]
pub struct CsNamespaceTable {
    namespaces: Vec<(String, String)>,
}

impl CsNamespaceTable {
    #[must_use]
    pub fn new(
        namespaces: impl IntoIterator<Item = (impl Into<String>, impl Into<String>)>,
    ) -> Self {
        Self {
            namespaces: namespaces
                .into_iter()
                .map(|(schema, namespace)| (schema.into(), namespace.into()))
                .collect(),
        }
    }

    /// The `using` directives of the namespaces of the schemas `schema` imports.
    ///
    /// # Panics
    ///
    /// Panics when a schema `schema` imports has no namespace.
    pub fn write_usings(&self, code: &mut CsCode, schema: &Schema) {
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
        let mut directives: Vec<String> = Vec::new();

        for (name, origin) in import_items {
            let Some((_, namespace)) = self
                .namespaces
                .iter()
                .find(|(other, _)| *other == origin.schema)
            else {
                panic!(
                    "the schema imports `{}`; pass the namespace declaring its types to CsNamespaceTable",
                    origin.schema
                );
            };
            let directive = match name.split_once('.') {
                Some((alias, _)) => {
                    format!("using {} = {namespace};", Name::of_snake(alias).to_pascal())
                }
                None => format!("using {namespace};"),
            };

            if !directives.contains(&directive) {
                directives.push(directive);
            }
        }

        for directive in directives {
            code.write_line(directive);
        }
    }
}
