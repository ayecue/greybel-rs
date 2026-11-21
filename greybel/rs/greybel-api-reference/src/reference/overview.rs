use crate::catalog::ApiCatalog;
use crate::protocol::{Entry, Overview};

impl Overview {
    /// The table of contents of `catalog`: member tags, documented types, and their member names.
    pub(crate) fn of(catalog: &ApiCatalog) -> Self {
        Self {
            tags: catalog
                .container()
                .available_tags()
                .into_iter()
                .map(str::to_owned)
                .collect(),
            contents: catalog
                .documented_types()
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
