use greybel_core::Dialect;
use meta_utils::{BaseType, Container, DEFAULT_LANGUAGE, Signature};

/// Grey Hack's API metadata and its documented types.
pub(crate) struct ApiCatalog {
    container: &'static Container,
    documented_types: Vec<&'static Signature>,
}

impl ApiCatalog {
    /// Dialect of examples and code blocks.
    pub(crate) const DIALECT: Dialect = Dialect::GreyScript;

    pub(crate) fn new() -> Self {
        let container = greyscript_meta::container();
        let mut documented_types: Vec<&Signature> = container
            .signatures()
            .filter(|signature| {
                signature.type_name() != BaseType::Any.as_str()
                    && !signature.is_hidden()
                    && (!signature.definitions().is_empty()
                        || signature
                            .descriptions(DEFAULT_LANGUAGE)
                            .and_then(|table| table.type_description())
                            .is_some())
            })
            .collect();

        documented_types.sort_by_key(|signature| signature.type_name().to_lowercase());

        Self {
            container,
            documented_types,
        }
    }

    pub(crate) const fn container(&self) -> &'static Container {
        self.container
    }

    /// Types sorted by lowercase name, without `any`, hidden types, and types with neither members nor a
    /// description.
    pub(crate) fn documented_types(&self) -> &[&'static Signature] {
        &self.documented_types
    }
}
