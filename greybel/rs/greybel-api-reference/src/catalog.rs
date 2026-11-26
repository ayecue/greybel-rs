use greybel_core::Dialect;
use meta_utils::{BaseType, Container, DEFAULT_LANGUAGE, Signature};

pub(crate) struct ApiCatalog {
    container: &'static Container,
    reference_types: Vec<&'static Signature>,
}

impl ApiCatalog {
    pub(crate) const DIALECT: Dialect = Dialect::GreyScript;

    pub(crate) fn new() -> Self {
        let container = greyscript_meta::container();
        let mut reference_types: Vec<&Signature> = container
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

        reference_types.sort_by_key(|signature| signature.type_name().to_lowercase());

        Self {
            container,
            reference_types,
        }
    }

    pub(crate) const fn container(&self) -> &'static Container {
        self.container
    }

    pub(crate) fn reference_types(&self) -> &[&'static Signature] {
        &self.reference_types
    }
}
