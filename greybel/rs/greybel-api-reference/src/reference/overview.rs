use crate::catalog::ApiCatalog;
use crate::protocol::{Entry, Overview};

impl Overview {
    pub(crate) fn from_catalog(catalog: &ApiCatalog) -> Self {
        Self {
            tags: catalog
                .container()
                .available_tags()
                .into_iter()
                .map(str::to_owned)
                .collect(),
            contents: catalog
                .reference_types()
                .iter()
                .map(|signature| {
                    let mut members: Vec<String> =
                        signature.definitions().keys().cloned().collect();

                    members.sort();

                    Entry {
                        name: signature.type_name().to_owned(),
                        members,
                    }
                })
                .collect(),
        }
    }
}
